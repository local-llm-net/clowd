//! DuckDuckGo web search implementation.
//!
//! Uses HTML scraping of the DuckDuckGo HTML interface to avoid API requirements.

use crate::error::{Result, ScriptError};
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use tracing::{debug, warn};

const DUCKDUCKGO_HTML_URL: &str = "https://html.duckduckgo.com/html/";
const USER_AGENT: &str = "clowd/0.1";

/// A single search result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    /// Title of the search result.
    pub title: String,
    /// URL of the search result.
    pub url: String,
    /// Snippet/description of the search result.
    pub snippet: String,
}

/// Perform a DuckDuckGo web search.
///
/// # Arguments
/// * `query` - The search query
/// * `num_results` - Maximum number of results to return (capped at 10)
///
/// # Returns
/// A vector of search results
pub async fn duckduckgo_search(query: &str, num_results: usize) -> Result<Vec<SearchResult>> {
    let num_results = num_results.min(10); // Cap at 10 results

    debug!("Searching DuckDuckGo for: {} (max {} results)", query, num_results);

    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .build()
        .map_err(|e| ScriptError::Search(format!("Failed to create HTTP client: {}", e)))?;

    // POST to DuckDuckGo HTML endpoint
    let response = client
        .post(DUCKDUCKGO_HTML_URL)
        .form(&[("q", query), ("b", "")])
        .send()
        .await
        .map_err(|e| ScriptError::Search(format!("Search request failed: {}", e)))?;

    if !response.status().is_success() {
        return Err(ScriptError::Search(format!(
            "Search returned status: {}",
            response.status()
        )));
    }

    let html = response
        .text()
        .await
        .map_err(|e| ScriptError::Search(format!("Failed to read response: {}", e)))?;

    parse_duckduckgo_html(&html, num_results)
}

/// Parse DuckDuckGo HTML response to extract search results.
fn parse_duckduckgo_html(html: &str, num_results: usize) -> Result<Vec<SearchResult>> {
    let document = Html::parse_document(html);

    // DuckDuckGo HTML structure:
    // <div class="result">
    //   <h2 class="result__title"><a href="...">Title</a></h2>
    //   <a class="result__snippet">Snippet text...</a>
    // </div>

    let result_selector = Selector::parse(".result").unwrap();
    let title_selector = Selector::parse(".result__title a, .result__a").unwrap();
    let snippet_selector = Selector::parse(".result__snippet").unwrap();

    let mut results = Vec::new();

    for result_elem in document.select(&result_selector) {
        if results.len() >= num_results {
            break;
        }

        // Extract title and URL
        let title_link = match result_elem.select(&title_selector).next() {
            Some(elem) => elem,
            None => continue,
        };

        let title = title_link.text().collect::<String>().trim().to_string();

        // Get URL from href attribute
        let url = match title_link.value().attr("href") {
            Some(href) => {
                // DuckDuckGo often uses redirect URLs, try to extract the actual URL
                if href.contains("uddg=") {
                    // Extract URL from redirect parameter
                    extract_redirect_url(href).unwrap_or_else(|| href.to_string())
                } else {
                    href.to_string()
                }
            }
            None => continue,
        };

        // Skip if URL is empty or is a DuckDuckGo internal link
        if url.is_empty() || url.starts_with("/") {
            continue;
        }

        // Extract snippet
        let snippet = result_elem
            .select(&snippet_selector)
            .next()
            .map(|elem| elem.text().collect::<String>().trim().to_string())
            .unwrap_or_default();

        // Skip results without meaningful content
        if title.is_empty() {
            continue;
        }

        results.push(SearchResult {
            title,
            url,
            snippet,
        });
    }

    debug!("Found {} search results", results.len());

    if results.is_empty() {
        warn!("No search results found for query");
    }

    Ok(results)
}

/// Extract the actual URL from a DuckDuckGo redirect URL.
fn extract_redirect_url(redirect_url: &str) -> Option<String> {
    // DuckDuckGo redirect format: //duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com&...
    if let Some(start) = redirect_url.find("uddg=") {
        let url_part = &redirect_url[start + 5..];
        let end = url_part.find('&').unwrap_or(url_part.len());
        let encoded_url = &url_part[..end];

        // URL decode
        urlencoding::decode(encoded_url)
            .ok()
            .map(|s| s.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_redirect_url() {
        let redirect = "//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fpage&rut=abc";
        let url = extract_redirect_url(redirect);
        assert_eq!(url, Some("https://example.com/page".to_string()));
    }

    #[test]
    fn test_parse_empty_html() {
        let html = "<html><body></body></html>";
        let results = parse_duckduckgo_html(html, 5).unwrap();
        assert!(results.is_empty());
    }
}
