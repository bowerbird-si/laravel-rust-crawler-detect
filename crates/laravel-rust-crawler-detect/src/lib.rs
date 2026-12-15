//! Rust port of [`jaybizzle/crawler-detect`](https://github.com/JayBizzle/Crawler-Detect) and
//! [`jaybizzle/laravel-crawler-detect`](https://github.com/JayBizzle/Laravel-Crawler-Detect) for
//! [Laravel for Rust](https://github.com/laravel/rust-framework): detect bots, crawlers and
//! spiders from `User-Agent` and related HTTP headers. Community package, not affiliated with
//! Laravel.
//!
//! ```
//! assert_eq!(laravel_rust_crawler_detect::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod config;
mod facade;
mod middleware;
mod provider;
mod request;

pub use config::{ConfigError, CrawlerDetectConfig};
pub use facade::Crawler;
pub use laravel_rust_crawler_detect_core::{
    CrawlerDetect, CrawlerDetectBuilder, CrawlerDetectError, DEFAULT_MAX_DFA_SIZE_BYTES, DEFAULT_MAX_HEADERS,
    DEFAULT_MAX_INPUT_BYTES, DEFAULT_MAX_PATTERNS, DEFAULT_MAX_REGEX_SIZE_BYTES, Detection, HeaderValues,
    IntoHeaderValues, Limits, RAW_CRAWLERS, RAW_EXCLUSIONS, UA_HTTP_HEADERS, UPSTREAM_COMMIT,
    UPSTREAM_VERSION, compile_regex, default_ua_http_headers,
};
pub use middleware::{BlockCrawlers, DetectCrawler, InvalidInputPolicy};
pub use provider::CrawlerDetectServiceProvider;
pub use request::{CrawlerRequestExt, crawler_detection, detect_request, is_crawler, is_crawler_agent};

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_crawler_detect::version().is_empty());
/// ```
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
