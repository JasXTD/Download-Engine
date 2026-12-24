use super::*;
use scraper::{Html, Node, Selector};

const MAX_NODES: usize = 100_000;
const POLICY: &str = "default-src 'none'; img-src 'self' file: data:; style-src 'self' file: 'unsafe-inline'; font-src 'self' file: data:; media-src 'none'; script-src 'none'; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";
fn active_element(name: &str) -> bool {
    matches!(
        name,
        "script" | "iframe" | "object" | "embed" | "noscript" | "template"
            // SVG animation can restore an online href after URL rewriting.
            | "animate" | "animateColor" | "animateMotion" | "animateTransform" | "set" | "discard"
    )
}
/// Elements a browser never shows. It can read their contents as markup where this parser
/// sees text, or the other way around.
fn hidden_element(name: &str) -> bool {
    matches!(name, "annotation-xml" | "noembed" | "noframes")
}
pub(super) fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Returns the page to save, and whether it had content that only works online.
pub(super) fn rewrite(
    text: &str,
    url: &Url,
    mut resolve: impl FnMut(&Url, &str, Kind) -> String,
) -> Result<(String, bool)> {
    let mut document = crate::html_parser::parse(text, MAX_NODES)?;
    let mut written = HashSet::from([missing(Kind::Asset).to_owned()]);
    let interactive = clean(&mut document, url, |base, raw, kind| {
        // Addresses ignore this character, and a page read again has another in its place.
        let address = resolve(base, raw, kind).replace('\r', "");
        written.insert(address.clone());
        address
    })?;
    let page = document.html();
    check(&page, url, &written)?;
    Ok((page, interactive))
}

/// A browser reads the saved text again, and unusual markup can then become other elements.
/// Reading it here once more must find nothing left to remove, and only addresses this copy
/// wrote.
fn check(page: &str, url: &Url, written: &HashSet<String>) -> Result<()> {
    let mut document = crate::html_parser::parse(page, 2 * MAX_NODES)?;
    let read = document.html();
    clean(&mut document, url, |_, raw, _| {
        written.get(raw).cloned().unwrap_or_default()
    })?;
    ensure!(
        document.html() == read,
        "The page changes when a browser reads it again"
    );
    Ok(())
}

/// Removes active content and replaces every address in the document.
fn clean(
    document: &mut Html,
    url: &Url,
    mut resolve: impl FnMut(&Url, &str, Kind) -> String,
) -> Result<bool> {
    let base = document
        .select(&Selector::parse("base[href]").unwrap())
        .next()
        .and_then(|e| url.join(e.value().attr("href")?).ok())
        .unwrap_or_else(|| url.clone());
    let mut interactive = false;
    // Collect IDs before editing to avoid retaining node borrows across mutation.
    let mut ids = Vec::new();
    for node in document.tree.root().descendants() {
        // Ancestor checks below and the serializer must not process arbitrarily
        // deep markup, even when a page fits the byte and node-count limits.
        ensure!(
            node.ancestors().take(257).count() <= 256,
            "HTML nesting exceeds the supported limit"
        );
        ids.push(node.id());
    }
    for id in ids {
        let node = document.tree.get(id).unwrap();
        // This belongs to something removed earlier.
        if !node.ancestors().any(|n| n.value().is_document()) {
            continue;
        }
        // A comment shows nothing, and a browser may end it sooner than this parser does.
        if node.value().is_comment() {
            document.tree.get_mut(id).unwrap().detach();
            continue;
        }
        let Some(element) = node.value().as_element() else {
            continue;
        };
        let tag = element.name().to_string();
        if active_element(&tag) {
            interactive = true;
            document.tree.get_mut(id).unwrap().detach();
            continue;
        }
        if tag == "base"
            || hidden_element(&tag)
            || (tag == "meta"
                && (element.attr("http-equiv").is_some()
                    || element.attr("charset").is_some()
                    || element
                        .attr("name")
                        .is_some_and(|name| name.eq_ignore_ascii_case("referrer"))))
        {
            document.tree.get_mut(id).unwrap().detach();
            continue;
        }
        if tag == "link"
            && !element
                .attr("rel")
                .unwrap_or("")
                .split_ascii_whitespace()
                .any(|r| r.eq_ignore_ascii_case("stylesheet") || r.eq_ignore_ascii_case("icon"))
        {
            document.tree.get_mut(id).unwrap().detach();
            continue;
        }
        let stylesheet = tag == "link"
            && element
                .attr("rel")
                .unwrap_or("")
                .split_ascii_whitespace()
                .any(|r| r.eq_ignore_ascii_case("stylesheet"));
        if tag == "style" {
            // A browser joins the text on both sides of a comment or another element.
            let text: String = node
                .children()
                .filter_map(|n| n.value().as_text().map(|text| &**text))
                .collect();
            let text = css::rewrite(&text, |raw, kind| resolve(&base, raw, kind))?;
            // Only this text is saved without escaping, so nothing in it may start a tag.
            ensure!(!css::has_markup(&text), "The page's styles contain markup");
            let children: Vec<_> = node.children().map(|n| n.id()).collect();
            for child in children {
                document.tree.get_mut(child).unwrap().detach();
            }
            let text = Node::Text(scraper::node::Text { text: text.into() });
            document.tree.get_mut(id).unwrap().append(text);
        }
        let mut node = document.tree.get_mut(id).unwrap();
        let Node::Element(element) = node.value() else {
            unreachable!()
        };
        if tag == "form" {
            element.name.local = "div".into();
            interactive = true;
        }
        // Their text would be saved without escaping. This element looks the same.
        if matches!(tag.as_str(), "xmp" | "plaintext") {
            element.name.local = "pre".into();
        }
        element.attrs.retain(|(name, _)| {
            let name = name.local.as_ref();
            let remove = name.starts_with("on")
                || matches!(
                    name,
                    "integrity"
                        | "crossorigin"
                        | "nonce"
                        | "ping"
                        | "action"
                        | "formaction"
                        | "srcdoc"
                        | "manifest"
                        | "autoplay"
                        | "attributionsrc"
                        | "xml:base"
                        | "base"
                );
            if name.starts_with("on") || matches!(name, "action" | "formaction" | "srcdoc") {
                interactive = true;
            }
            !remove
        });
        for (name, value) in &mut element.attrs {
            let attribute = name.local.as_ref();
            let rewritten = match attribute {
                "href" if matches!(tag.as_str(), "a" | "area") => {
                    Some(resolve(&base, value, Kind::Page))
                }
                "href" if tag == "link" => Some(resolve(
                    &base,
                    value,
                    if stylesheet { Kind::Css } else { Kind::Asset },
                )),
                "href" if matches!(tag.as_str(), "image" | "use") => {
                    Some(if value.starts_with('#') {
                        value.to_string()
                    } else {
                        resolve(&base, value, Kind::Asset)
                    })
                }
                // Other elements, such as an SVG filter image, can only refer to this page.
                // A file: address would be fetched, even from another computer.
                "href" if !value.starts_with('#') => Some("data:,".into()),
                "src" if matches!(tag.as_str(), "img" | "input") => {
                    Some(resolve(&base, value, Kind::Asset))
                }
                "src" => {
                    interactive = true;
                    Some("data:,".into())
                }
                "poster" | "background" => Some(resolve(&base, value, Kind::Asset)),
                "srcset" | "imagesrcset" => {
                    Some(srcset(value, |raw| resolve(&base, raw, Kind::Asset)))
                }
                "style" => Some(css::rewrite(value, |raw, kind| resolve(&base, raw, kind))?),
                // SVG presentation attributes can contain paint-server URLs.
                "fill" | "stroke" | "filter" | "clip-path" | "mask" | "cursor" | "marker-start"
                | "marker-mid" | "marker-end" => Some(css::rewrite(value, |raw, kind| {
                    if raw.starts_with('#') {
                        raw.into()
                    } else {
                        resolve(&base, raw, kind)
                    }
                })?),
                _ => None,
            };
            if let Some(rewritten) = rewritten {
                *value = rewritten.into();
            }
        }
    }
    // First in <head>: prevents original markup from fetching or executing online
    // dependencies when opened with file://. The HTML serializer handles escaping.
    let head = document
        .select(&Selector::parse("head").unwrap())
        .next()
        .context("HTML has no head")?
        .id();
    let fragment = Html::parse_fragment(&format!(
        "<meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"{}\"><meta name=\"referrer\" content=\"no-referrer\">",
        escape(POLICY)
    ));
    let metas: Vec<_> = fragment
        .select(&Selector::parse("meta").unwrap())
        .map(|e| Node::Element(e.value().clone()))
        .collect();
    for meta in metas.into_iter().rev() {
        document.tree.get_mut(head).unwrap().prepend(meta);
    }
    Ok(interactive)
}

/// Follows the steps of a browser, which doesn't count nested brackets, and writes only
/// candidates it can't read in another way.
fn srcset(value: &str, mut resolve: impl FnMut(&str) -> String) -> String {
    let mut remaining = value;
    let mut parts = Vec::new();
    while !remaining.is_empty() {
        remaining = remaining.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
        if remaining.is_empty() {
            break;
        }
        let end = remaining
            .find(|c: char| c.is_ascii_whitespace())
            .unwrap_or(remaining.len());
        let url = &remaining[..end];
        remaining = &remaining[end..];
        let mut descriptor = "";
        if !url.ends_with(',') {
            let mut bracket = false;
            let end = remaining
                .find(|c: char| {
                    bracket = c == '(' || bracket && c != ')';
                    c == ',' && !bracket
                })
                .unwrap_or(remaining.len());
            descriptor = remaining[..end].trim();
            remaining = &remaining[end..];
        }
        // No size or density has brackets, so a browser skips this candidate too.
        if descriptor.contains(['(', ')']) {
            continue;
        }
        let address = resolve(url.trim_end_matches(','));
        // Such as "data:,". The comma would end the candidate before its descriptor.
        if address.ends_with(',') {
            continue;
        }
        parts.push(if descriptor.is_empty() {
            address
        } else {
            format!("{address} {descriptor}")
        });
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Saves a page whose own files are all available, and nothing from elsewhere.
    fn saved(page: &str) -> Result<String> {
        let url = Url::parse("https://example.com/page").unwrap();
        rewrite(page, &url, |base, raw, _| {
            let host = base.join(raw).unwrap();
            let own = host.host_str() == Some("example.com");
            if own { "saved.png" } else { "data:," }.into()
        })
        .map(|(page, _)| page)
    }

    #[test]
    fn addresses_a_browser_reads_differently_are_still_replaced() {
        for page in [
            // Brackets don't nest here, so the second address is a new candidate.
            r#"<img srcset="/a.png ((), //attacker.invalid/x.png 1x">"#,
            r#"<img srcset="/a.png (, //attacker.invalid/a.png 1x), /b.png 1x">"#,
            r#"<style>@media all,@namespace{.a{background:url(//attacker.invalid/x.png)}}</style>"#,
            // The text on both sides of a comment is one stylesheet.
            r#"<svg><style>.a{background:u<!---->rl(//attacker.invalid/x.png)}</style></svg>"#,
            r#"<svg><style>.a{background:u<g/>rl(//attacker.invalid/x.png)}</style></svg>"#,
            // A browser reads this comment's text as a style, and then an image.
            r#"<math><annotation-xml encoding="text/html"><style><!--</style><img src=//attacker.invalid/x.png>--></style></annotation-xml></math>"#,
            r#"<svg xml:base="//attacker.invalid/"><image href="/a.png"/></svg>"#,
            r#"<img src="/a.png" attributionsrc="//attacker.invalid/x">"#,
        ] {
            let output = saved(page).unwrap();
            assert!(!output.contains("attacker.invalid"), "{page}\n{output}");
        }
    }

    #[test]
    fn text_that_can_turn_into_markup_never_does() {
        for page in [
            r#"<math><mtext><table><mglyph><style><img src=//attacker.invalid/x.png></style></mglyph></table></mtext></math>"#,
            r#"<select><style><input type=image src=//attacker.invalid/x.png></style></select>"#,
            r#"<style>/* <img src=//attacker.invalid/x.png> */ .a{content:"<img src=//attacker.invalid/x.png>"}</style>"#,
            r#"<style><!-- .a{color:red} --></style>"#,
            r#"<xmp><img src=//attacker.invalid/x.png></xmp>"#,
            r#"<noembed><img src=//attacker.invalid/x.png></noembed><noframes><img src=//attacker.invalid/x.png></noframes>"#,
            r#"<p>Text</p><plaintext><img src=//attacker.invalid/x.png>"#,
        ] {
            let output = saved(page).unwrap();
            // Outside a stylesheet every "<" is written as "&lt;", so what is left must be a tag
            // this page is meant to have.
            let tags = output.matches("<img").count() + output.matches("<input").count();
            assert_eq!(tags, 0, "{page}\n{output}");
            assert!(!output.contains("<!--"), "{output}");
        }
        // Text shown as it was written is still shown.
        let output = saved("<xmp><b>bold</b></xmp>").unwrap();
        assert!(
            output.contains("<pre>&lt;b&gt;bold&lt;/b&gt;</pre>"),
            "{output}"
        );
    }

    #[test]
    fn a_page_is_refused_if_reading_it_again_finds_something_new() {
        let url = Url::parse("https://example.com/page").unwrap();
        let written = HashSet::from(["saved.png".to_string()]);
        let page = |body: &str| {
            let (page, _) = rewrite(body, &url, |_, raw, _| raw.into()).unwrap();
            check(&page, &url, &written)
        };
        page("<p>Text</p><img src=saved.png><style>a{color:red}</style>").unwrap();
        for body in [
            "<img src=other.png>",
            "<a href=other.html>Link</a>",
            "<style>a{background:url(other.png)}</style>",
        ] {
            assert!(page(body).is_err(), "{body}");
        }
        for markup in [
            "<script></script>",
            "<!-- note -->",
            "<p onclick=x>Text</p>",
        ] {
            assert!(check(markup, &url, &written).is_err(), "{markup}");
        }
    }

    #[test]
    fn ordinary_untidy_pages_are_not_refused() {
        for page in [
            // Forms and links that a browser moves or splits when it reads the page again.
            "<table><form action=/send><tr><td>Cell</td></tr></form></table>",
            "<a href=/a><table><tr><td><a href=/b>Inner</a></td></tr></table></a>",
            "<!DOCTYPE html PUBLIC '-//W3C//DTD HTML 3.2 Final//EN'><p><table><tr><td>Old</table>",
            "<pre>\n\n\ncode</pre><textarea>\n\ntext</textarea>",
            "<img src='data:image/png;base64,AA&#13;&#10;BB'><a href='/next&#13;'>Next</a>",
            "<select><option>One<optgroup label=x><option>Two</select>",
            "<style>/* <head> */ @property --x{syntax:\"<length>\"} @media (width<=600px){a{}}</style>",
            "<svg><style><![CDATA[a > b{}]]></style><title>Icon</title><use href=#x /></svg>",
            "<meta name=referrer content=origin><frameset><frame src=/a></frameset>",
        ] {
            saved(page).unwrap_or_else(|error| panic!("{page}\n{error:#}"));
        }
    }

    #[test]
    fn a_picture_list_keeps_only_candidates_a_browser_would_use() {
        let mut found = Vec::new();
        let output = srcset(
            " ,/a.png 1x, /b.png  400w ,/c.png (x) 2x,/d.png,, /e.png",
            |raw| {
                found.push(raw.to_string());
                match raw {
                    "/b.png" => "data:,".into(),
                    raw => format!("saved{raw}"),
                }
            },
        );
        assert_eq!(found, ["/a.png", "/b.png", "/d.png", "/e.png"]);
        // "data:," would end its candidate early and make "400w" an address.
        assert_eq!(output, "saved/a.png 1x, saved/d.png, saved/e.png");
    }

    #[test]
    fn inline_svg_cannot_restore_online_links_through_animation() {
        let url = Url::parse("https://example.com/page").unwrap();
        let input = r##"<svg><a href="/next"><set attributeName="href" to="https://outside.example/"/><text>Next</text></a><animate href="#image" attributeName="href" values="https://outside.example/a;https://outside.example/b"/><animateMotion/><animateTransform/><discard/><path marker-start="url(marker.svg#m)" marker-end="url(#local)"/></svg>"##;
        let (output, interactive) = rewrite(input, &url, |_, raw, _| {
            if raw.starts_with('#') {
                raw.into()
            } else {
                "saved.svg#m".into()
            }
        })
        .unwrap();
        assert!(interactive);
        assert!(
            !output.contains("outside.example")
                && !output.contains("<set")
                && !output.contains("<animate")
                && !output.contains("<discard"),
            "{output}"
        );
        assert!(output.contains("saved.svg#m") && output.contains("#local"));
        assert!(!output.contains("marker.svg"));
    }

    #[test]
    fn deeply_nested_pages_are_rejected_before_ancestor_checks_and_serialization() {
        let url = Url::parse("https://example.com/page").unwrap();
        let text = format!("{}content{}", "<div>".repeat(300), "</div>".repeat(300));
        let error = rewrite(&text, &url, |_, _, _| "saved".into()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "HTML nesting exceeds the supported limit"
        );
    }

    #[test]
    fn oversized_documents_are_rejected_before_rewriting() {
        let url = Url::parse("https://example.com/page").unwrap();
        let text = "<i></i>".repeat(100_001);

        let error = rewrite(&text, &url, |_, _, _| "saved".into()).unwrap_err();

        assert_eq!(error.to_string(), "Page contains too many HTML nodes");
    }

    #[test]
    fn base_srcset_styles_and_active_content_are_handled_by_html_parser() {
        let url = Url::parse("https://example.com/folder/page").unwrap();
        let text = r#"<!doctype html><base href="/assets/"><script src="bad.js"></script><meta http-equiv="refresh" content="0;url=https://bad.example"><link rel=stylesheet href="style.css" integrity="old"><style>.x{background:url(a.png)}</style><a href="../next?q=1&amp;x=2#part" onclick="fetch('bad')">Next</a><img srcset="data:image/png;base64,abc 1x, big.png 2x"><form action=/send><button>Send</button></form>"#;
        let mut found = Vec::new();
        let (out, active) = rewrite(text, &url, |base, raw, kind| {
            found.push((base.join(raw).unwrap().to_string(), kind));
            "saved".into()
        })
        .unwrap();
        assert!(active);
        assert!(
            !out.contains("bad.js")
                && !out.contains("onclick")
                && !out.contains("<base")
                && !out.contains("refresh")
                && !out.contains("integrity=")
        );
        assert!(out.contains("script-src 'none'") && out.contains("<div><button>Send"));
        assert!(found.contains(&("https://example.com/next?q=1&x=2#part".into(), Kind::Page)));
        assert!(found.contains(&("https://example.com/assets/big.png".into(), Kind::Asset)));
        assert!(found.contains(&("data:image/png;base64,abc".into(), Kind::Asset)));
    }
}
