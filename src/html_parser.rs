//! Reads web pages without letting a small one use up the computer.
use anyhow::{Result, ensure};
use html5ever::{driver, tendril::TendrilSink};
use scraper::{Html, HtmlTreeSink};

/// Deeper than real pages. Every open formatting element costs time for each new one.
const MAX_DEPTH: usize = 1024;

/// HTML repeats every open formatting element in each new paragraph, so a page of two
/// megabytes can describe hundreds of millions of nodes. Looking while parsing stops it early.
pub(crate) fn parse(text: &str, max_nodes: usize) -> Result<Html> {
    let mut parser =
        driver::parse_document(HtmlTreeSink::new(Html::new_document()), Default::default());
    let (mut rest, mut seen) = (text, 0);
    while !rest.is_empty() {
        // A few bytes can copy every node so far. The step shrinks as the page grows, so one
        // step adds about as many nodes as the limit allows, and never many times more.
        let step = (4 * max_nodes / seen.max(1)).clamp(4, 4096);
        let (now, later) = rest.split_at(rest.floor_char_boundary(step));
        parser.process(now.into());
        rest = later;
        seen = check(&parser.tokenizer.sink.sink.0.borrow(), seen, max_nodes)?;
    }
    let document = parser.finish();
    check(&document, seen, max_nodes)?;
    Ok(document)
}

/// Checks the nodes added since the last look, and returns how many there are now.
fn check(document: &Html, seen: usize, max_nodes: usize) -> Result<usize> {
    let nodes = document.tree.nodes();
    let count = nodes.len();
    ensure!(count <= max_nodes, "Page contains too many HTML nodes");
    ensure!(
        nodes
            .rev()
            .take(count - seen)
            .all(|node| node.ancestors().take(MAX_DEPTH + 1).count() <= MAX_DEPTH),
        "HTML nesting exceeds the supported limit"
    );
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_page_that_multiplies_its_formatting_is_refused_early() {
        let distinct = |count| (0..count).map(|n| format!("<b a{n}>")).collect::<String>();
        // In full this would be 20 million nodes.
        let wide = format!("<p>{}{}", distinct(200), "<p>x".repeat(100_000));
        let error = parse(&wide, 50_000).unwrap_err().to_string();
        assert!(error.contains("too many"), "{error}");
        // Few nodes, but each new one is compared with every one before it.
        let error = parse(&distinct(100_000), 500_000).unwrap_err().to_string();
        assert!(error.contains("nesting"), "{error}");
    }

    #[test]
    fn a_page_read_in_steps_is_the_page_read_at_once() {
        let mut page = String::from("<title>é</title><p class=a>日本語 &amp; <i>text</p>");
        page.push_str(&"<li><a href='/ü?a=1&b=2'>ж</a><!-- 😀 -->".repeat(3000));
        assert_eq!(
            parse(&page, 40_000).unwrap().html(),
            Html::parse_document(&page).html()
        );
        assert!(parse(&page, 1000).is_err());
        assert_eq!(
            parse("", 10).unwrap().html(),
            Html::parse_document("").html()
        );
    }
}
