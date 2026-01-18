//! Tool function bindings for Rhai scripts.
//!
//! Provides web search, calculation, and other tool functions.

use crate::search::{duckduckgo_search, SearchResult};
use rhai::{Dynamic, Engine, Map};
use tokio::runtime::Handle;
use tracing::{debug, error};

/// Register tool functions with the Rhai engine.
///
/// Registered functions:
/// - `web_search(query)` - Search with 5 results
/// - `web_search(query, n)` - Search with n results
/// - `calculate(expr)` - Evaluate math expression
pub fn register_tool_functions(engine: &mut Engine) {
    // web_search(query) -> Array of #{ title, url, snippet }
    engine.register_fn("web_search", |query: &str| -> Dynamic {
        search_impl(query, 5)
    });

    // web_search(query, n) -> Array of #{ title, url, snippet }
    engine.register_fn("web_search", |query: &str, n: i64| -> Dynamic {
        search_impl(query, n as usize)
    });

    // calculate(expr) -> f64
    engine.register_fn("calculate", |expr: &str| -> Dynamic {
        calculate_impl(expr)
    });
}

/// Implementation of web search.
fn search_impl(query: &str, num_results: usize) -> Dynamic {
    debug!("Web search: '{}' (max {} results)", query, num_results);

    let query = query.to_string();
    let result = Handle::current().block_on(async move {
        duckduckgo_search(&query, num_results).await
    });

    match result {
        Ok(results) => {
            let arr: Vec<Dynamic> = results
                .into_iter()
                .map(search_result_to_dynamic)
                .collect();
            Dynamic::from_array(arr)
        }
        Err(e) => {
            error!("Web search failed: {}", e);
            Dynamic::from_array(Vec::<Dynamic>::new())
        }
    }
}

/// Convert SearchResult to Rhai Dynamic map.
fn search_result_to_dynamic(result: SearchResult) -> Dynamic {
    let mut map = Map::new();
    map.insert("title".into(), Dynamic::from(result.title));
    map.insert("url".into(), Dynamic::from(result.url));
    map.insert("snippet".into(), Dynamic::from(result.snippet));
    Dynamic::from_map(map)
}

/// Implementation of calculate.
fn calculate_impl(expr: &str) -> Dynamic {
    debug!("Calculate: {}", expr);

    // Create a temporary Rhai engine for evaluation
    let calc_engine = Engine::new();

    match calc_engine.eval::<Dynamic>(expr) {
        Ok(result) => result,
        Err(e) => {
            error!("Calculate failed: {}", e);
            Dynamic::from(f64::NAN)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_simple() {
        let result = calculate_impl("2 + 2");
        assert_eq!(result.as_int().unwrap(), 4);
    }

    #[test]
    fn test_calculate_float() {
        let result = calculate_impl("3.14 * 2.0");
        let value = result.as_float().unwrap();
        assert!((value - 6.28).abs() < 0.001);
    }

    #[test]
    fn test_calculate_expression() {
        let result = calculate_impl("(10 + 5) * 2 - 3");
        assert_eq!(result.as_int().unwrap(), 27);
    }
}
