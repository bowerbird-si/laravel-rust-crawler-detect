//! Rust port of jaybizzle/crawler-detect: detect bots, crawlers and spiders from User-Agent and related HTTP headers.
//!
//! Upstream: <https://github.com/JayBizzle/Crawler-Detect>
//!
//! ```
//! assert_eq!(laravel_rust_crawler_detect::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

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
