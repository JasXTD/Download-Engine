//! Use the existing CSS tokenizer so comments, escapes, strings and nested rules
//! are distinguished from actual URLs. Preserve all non-URL bytes verbatim.
use super::*;
use cssparser::{Delimiter, Parser, ParserInput, Token};

pub(super) fn rewrite(text: &str, mut resolve: impl FnMut(&str, Kind) -> String) -> Result<String> {
    let mut input = ParserInput::new(text);
    let mut parser = Parser::new(&mut input);
    let mut edits = Vec::new();
    walk(text, &mut parser, &mut resolve, &mut edits, 0, false)
        .map_err(|_| anyhow::anyhow!("Stylesheet nesting exceeds the supported limit"))?;
    let mut result = String::with_capacity(text.len());
    let mut last = 0;
    for (start, end, value) in edits {
        result.push_str(&text[last..start]);
        result.push_str(&value);
        last = end;
    }
    result.push_str(&text[last..]);
    Ok(result)
}
/// Whether an HTML parser would take the text after a "<" for a tag or a comment.
fn opens_tag(rest: &str) -> bool {
    rest.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'))
}
pub(super) fn has_markup(text: &str) -> bool {
    text.split('<').skip(1).any(opens_tag)
}
fn quoted(value: &str) -> String {
    let mut value_out = String::new();
    cssparser::serialize_string(value, &mut value_out).expect("String writes cannot fail");
    // A <style> element ends at the first "</style", also inside a string.
    value_out.replace('<', "\\3c ")
}
/// Functions in which a string is the address of a picture.
fn takes_addresses(name: &str) -> bool {
    ["image-set", "-webkit-image-set", "image", "src"]
        .iter()
        .any(|known| name.eq_ignore_ascii_case(known))
}
/// Functions there that can't turn into an address. A browser replaces others, such as
/// var() and attr(), with text from somewhere else after this copy is written.
fn keeps_its_meaning(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    takes_addresses(&name)
        || name.ends_with("-gradient")
        || matches!(
            name.as_str(),
            "type" | "calc" | "cross-fade" | "-webkit-cross-fade"
        )
}
fn walk<'i>(
    text: &str,
    parser: &mut Parser<'i, '_>,
    resolve: &mut impl FnMut(&str, Kind) -> String,
    edits: &mut Vec<(usize, usize, String)>,
    depth: usize,
    addresses: bool,
) -> std::result::Result<(), cssparser::ParseError<'i, ()>> {
    if depth > 64 {
        return Err(parser.new_custom_error(()));
    }
    let mut import = false;
    // Whether the next token can start a rule of the stylesheet itself.
    let mut rule_start = depth == 0;
    loop {
        let start = parser.position().byte_index();
        let Ok(token) = parser.next_including_whitespace_and_comments().cloned() else {
            break;
        };
        let end = parser.position().byte_index();
        let starts_rule = rule_start;
        rule_start = match token {
            Token::WhiteSpace(_) | Token::Comment(_) | Token::CDO | Token::CDC => rule_start,
            Token::Semicolon | Token::CurlyBracketBlock => depth == 0,
            _ => false,
        };
        match token {
            Token::AtKeyword(name) if starts_rule && name.eq_ignore_ascii_case("namespace") => {
                // Namespace URIs are literal identifiers, not resources. Changing
                // one breaks namespace-qualified selectors (CSS Namespaces 3.1).
                // Anywhere else the name means nothing, and a browser reads what follows.
                parser.parse_until_after(
                    Delimiter::Semicolon | Delimiter::CurlyBracketBlock,
                    |rule| {
                        while rule.next_including_whitespace_and_comments().is_ok() {}
                        Ok(())
                    },
                )?;
                import = false;
                rule_start = true;
            }
            Token::AtKeyword(name) if name.eq_ignore_ascii_case("import") => import = true,
            Token::Semicolon => import = false,
            Token::UnquotedUrl(url) => {
                let kind = if import { Kind::Css } else { Kind::Asset };
                edits.push((start, end, format!("url({})", quoted(&resolve(&url, kind)))));
                import = false;
            }
            Token::QuotedString(url) if import || addresses => {
                let kind = if import { Kind::Css } else { Kind::Asset };
                edits.push((start, end, quoted(&resolve(&url, kind))));
                import = false;
            }
            Token::Function(name) if name.eq_ignore_ascii_case("url") => {
                let url = parser
                    .parse_nested_block(|nested| {
                        let url = nested.expect_string()?.to_string();
                        // Modifiers may follow. They mean nothing for a saved copy.
                        while nested.next().is_ok() {}
                        Ok(url)
                    })
                    .map_err(|_: cssparser::ParseError<'i, ()>| parser.new_custom_error(()))?;
                let kind = if import { Kind::Css } else { Kind::Asset };
                edits.push((
                    start,
                    parser.position().byte_index(),
                    format!("url({})", quoted(&resolve(&url, kind))),
                ));
                import = false;
            }
            Token::Function(name) if addresses && !keeps_its_meaning(&name) => {
                parser.parse_nested_block(|nested| {
                    while nested.next().is_ok() {}
                    Ok(())
                })?;
                let missing = format!("url({})", quoted(missing(Kind::Asset)));
                edits.push((start, parser.position().byte_index(), missing));
            }
            Token::Function(name) => {
                let addresses = takes_addresses(&name);
                parser.parse_nested_block(|nested| {
                    walk(text, nested, resolve, edits, depth + 1, addresses)
                })?;
            }
            Token::ParenthesisBlock | Token::SquareBracketBlock | Token::CurlyBracketBlock => {
                parser.parse_nested_block(|nested| {
                    walk(text, nested, resolve, edits, depth + 1, false)
                })?;
                import = false;
            }
            // Styles inside a page must not turn into markup if a browser ever reads them
            // outside their element. These edits keep what the styles mean.
            token => {
                let raw = &text[start..end];
                if !has_markup(raw) && !(raw.ends_with('<') && opens_tag(&text[end..])) {
                    continue;
                }
                let plain = match token {
                    Token::Delim(_) => "< ".into(),
                    Token::Comment(note) => format!("/*{}*/", note.replace('<', " ")),
                    Token::QuotedString(value) => quoted(&value),
                    // Both stay as broken as they were.
                    Token::BadUrl(_) => "url(()".into(),
                    Token::BadString(_) => "\"".into(),
                    Token::CDO => " ".into(),
                    // Only an escape can put this character in any other token.
                    _ => raw.replace("\\<", "\\3c "),
                };
                edits.push((start, end, plain));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_url_cannot_end_the_style_element_and_may_have_modifiers() {
        let input = r#".a{background:url("data:,\3c/style\3e\3cmeta http-equiv=refresh")} .b{src:url("a.woff2" format("woff2"))}"#;
        let mut found = Vec::new();
        let output = rewrite(input, |url, _| {
            found.push(url.to_string());
            url.into()
        })
        .unwrap();
        assert_eq!(found, ["data:,</style><meta http-equiv=refresh", "a.woff2"]);
        assert!(!output.contains('<'), "{output}");
        assert!(output.contains(r#"url("data:,\3c /style>\3c meta http-equiv=refresh")"#));
        assert!(output.ends_with(r#".b{src:url("a.woff2")}"#), "{output}");
    }
    #[test]
    fn only_a_real_namespace_rule_keeps_its_address() {
        for css in [
            "@media all,@namespace{.a{background:url(//attacker.invalid/x)}}",
            "@media all{@namespace url(//attacker.invalid/x);}",
            ".a{color:red;@namespace url(//attacker.invalid/x)}",
            "a @namespace{background:url(//attacker.invalid/x)}",
        ] {
            let output = rewrite(css, |_, _| "saved".into()).unwrap();
            assert!(!output.contains("attacker.invalid"), "{css}\n{output}");
        }
        for css in [
            "/* first */ @namespace url(http://www.w3.org/2000/svg);",
            ".a{color:red} @namespace url(http://www.w3.org/2000/svg);",
        ] {
            assert_eq!(rewrite(css, |_, _| "saved".into()).unwrap(), css);
        }
    }

    #[test]
    fn a_picture_address_cannot_come_from_a_variable() {
        // The browser fills these in later, when the text is no longer checked.
        for css in [
            r#".a{--x:"//attacker.invalid/x";background:image-set(var(--x) 1x)}"#,
            r#".a{background:-webkit-image-set( attr(data-x) 1x, url(a.png) 2x)}"#,
            r#".a{background:image-set(if(else: env(--x)) 1x)}"#,
        ] {
            let output = rewrite(css, |_, _| "saved".into()).unwrap();
            for name in ["var(", "attr(", "env("] {
                assert!(!output.contains(name), "{css}\n{output}");
            }
        }
        // Everything else inside keeps its meaning.
        let css = r#".a{background:image-set(linear-gradient(red,blue) calc(1x * var(--n)), "a.png" type("image/png") 2x)}"#;
        let output = rewrite(css, |raw, _| format!("saved-{raw}")).unwrap();
        assert!(
            output.contains("linear-gradient(red,blue) calc(1x * var(--n))"),
            "{output}"
        );
        assert!(
            output.contains(r#""saved-a.png" type("image/png") 2x"#),
            "{output}"
        );
    }

    #[test]
    fn styles_never_look_like_markup_and_keep_their_meaning() {
        for (css, expected) in [
            (r#"a{content:"<b>"}"#, r#"a{content:"\3c b>"}"#),
            ("/* <b> 1 < 2 */a{}", "/*  b> 1   2 */a{}"),
            ("<!-- a{} -->", "  a{} -->"),
            ("@media (400px<width){}", "@media (400px< width){}"),
            (r"a\<b{}", r"a\3c b{}"),
            ("a{b:url(x y<z)}", "a{b:url(()}"),
            // Nothing to change.
            ("@media (width<=600px){a{}}", "@media (width<=600px){a{}}"),
            ("@media (width<600px){a{}}", "@media (width<600px){a{}}"),
            (
                r#"/* 1 < 2 */a{content:"<"}"#,
                r#"/* 1 < 2 */a{content:"<"}"#,
            ),
        ] {
            let output = rewrite(css, |raw, _| raw.into()).unwrap();
            assert_eq!(output, expected);
            assert!(!has_markup(&output), "{output}");
            // Reading it again changes nothing.
            assert_eq!(rewrite(&output, |raw, _| raw.into()).unwrap(), output);
        }
    }

    #[test]
    fn namespace_identifiers_are_preserved_without_scheduling_downloads() {
        let input = r##"@namespace url(http://www.w3.org/1999/xhtml); @namespace svg url("http://www.w3.org/2000/svg"); svg|rect{fill:url(#paint)}"##;
        let mut found = Vec::new();
        let output = rewrite(input, |url, _| {
            found.push(url.to_string());
            "local-paint".into()
        })
        .unwrap();
        assert_eq!(found, ["#paint"]);
        assert!(output.starts_with(r#"@namespace url(http://www.w3.org/1999/xhtml); @namespace svg url("http://www.w3.org/2000/svg");"#));
        assert!(output.ends_with("svg|rect{fill:url(\"local-paint\")}"));
    }

    #[test]
    fn css_tokens_rewrite_imports_escapes_nested_urls_and_image_sets_only() {
        let css = r#"/* url(fake.png) */ @import "theme.css" screen; @media (min-width: 1px) { .x { background: URL('im\61 ge.png'); content: "url(fake2.png)"; mask: image-set("hi.png" 2x, url(lo.png) 1x); } }"#;
        let mut found = Vec::new();
        let output = rewrite(css, |url, kind| {
            found.push((url.to_string(), kind));
            format!("saved-{url}")
        })
        .unwrap();
        assert_eq!(
            found,
            [
                ("theme.css".into(), Kind::Css),
                ("image.png".into(), Kind::Asset),
                ("hi.png".into(), Kind::Asset),
                ("lo.png".into(), Kind::Asset)
            ]
        );
        assert!(output.contains("/* url(fake.png) */"));
        assert!(output.contains("content: \"url(fake2.png)\""));
        assert!(output.contains("url(\"saved-image.png\")"));
    }
}
