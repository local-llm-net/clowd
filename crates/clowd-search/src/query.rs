//! Query parsing and construction.

use serde::{Deserialize, Serialize};

/// A parsed search query.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchQuery {
    /// The raw query string.
    pub raw: String,
    /// Extracted keywords.
    pub keywords: Vec<String>,
    /// Source filter.
    pub source_filter: Option<String>,
    /// Date range filter.
    pub date_filter: Option<DateFilter>,
}

/// Date range filter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateFilter {
    pub start: Option<chrono::DateTime<chrono::Utc>>,
    pub end: Option<chrono::DateTime<chrono::Utc>>,
}

impl SearchQuery {
    /// Parse a query string into a structured query.
    pub fn parse(query: &str) -> Self {
        let mut keywords = Vec::new();
        let mut source_filter = None;

        // Simple parsing: split by whitespace and look for special prefixes
        for word in query.split_whitespace() {
            if let Some(source) = word.strip_prefix("source:") {
                source_filter = Some(source.to_string());
            } else {
                keywords.push(word.to_string());
            }
        }

        Self {
            raw: query.to_string(),
            keywords,
            source_filter,
            date_filter: None,
        }
    }

    /// Convert to a Tantivy query string.
    pub fn to_tantivy_query(&self) -> String {
        let mut parts = Vec::new();

        // Add keywords
        for keyword in &self.keywords {
            parts.push(keyword.clone());
        }

        // Add source filter
        if let Some(ref source) = self.source_filter {
            parts.push(format!("source:{}", source));
        }

        parts.join(" ")
    }

    /// Check if the query is empty.
    pub fn is_empty(&self) -> bool {
        self.keywords.is_empty() && self.source_filter.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_query() {
        let query = SearchQuery::parse("hello world");
        assert_eq!(query.keywords, vec!["hello", "world"]);
        assert!(query.source_filter.is_none());
    }

    #[test]
    fn test_parse_with_source() {
        let query = SearchQuery::parse("hello source:docs");
        assert_eq!(query.keywords, vec!["hello"]);
        assert_eq!(query.source_filter, Some("docs".to_string()));
    }
}
