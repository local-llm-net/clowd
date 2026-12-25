//! Extract text and links without passing HTML, scripts or forms to the UI.
use scraper::{Html, Selector};

pub fn extract(html: &str) -> (String, Vec<(String, String)>) {
    let doc = Html::parse_document(html);
    let blocks = Selector::parse("h1,h2,h3,p,li,pre,blockquote,td").unwrap();
    let mut text = String::new();
    for node in doc.select(&blocks) {
        for word in node.text().flat_map(str::split_whitespace) {
            text.push_str(word);
            text.push(' ');
        }
        text.push('\n');
        if text.len() >= 100_000 {
            break;
        }
    }
    let links = doc
        .select(&Selector::parse("a[href]").unwrap())
        .filter_map(|a| {
            let href = a.attr("href")?;
            let label: String = a.text().flat_map(str::chars).take(120).collect();
            (!label.trim().is_empty() && href.len() <= 2048 && !href.starts_with('#'))
                .then(|| (label.trim().to_owned(), href.to_owned()))
        })
        .take(100)
        .collect();
    (text.chars().take(100_000).collect(), links)
}

#[cfg(test)]
mod tests {
    #[test]
    fn extracts_plain_text_and_named_links() {
        let (text, links) = super::extract(
            r##"<script>ignore()</script><p>Fish &amp; chips</p><a href="/next">More</a><a href="#top">Top</a>"##,
        );
        assert_eq!(text.trim(), "Fish & chips");
        assert_eq!(links, vec![("More".into(), "/next".into())]);
    }
}
