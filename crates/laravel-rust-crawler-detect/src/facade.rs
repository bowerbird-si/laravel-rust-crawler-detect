use std::sync::Arc;

use laravel::{container::Container, http::Request};

use crate::{
    CrawlerDetect, CrawlerDetectError, CrawlerRequestExt, Detection, default_ua_http_headers, request,
};

/// Facade corresponding to PHP's `Jaybizzle\LaravelCrawlerDetect\Facades\LaravelCrawlerDetect`
/// (`Crawler` alias). Static detection uses default limits. Resolve the container binding for
/// application-configured limits.
///
/// ```
/// use laravel_rust_crawler_detect::Crawler;
/// assert!(Crawler::is_crawler("Googlebot/2.1"));
/// ```
pub struct Crawler;

impl Crawler {
    /// Classifies an explicit user agent, like PHP's `Crawler::isCrawler($userAgent)`.
    /// Detection errors yield `false`.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::Crawler;
    /// assert!(Crawler::is_crawler("Googlebot/2.1"));
    /// ```
    pub fn is_crawler(user_agent: &str) -> bool {
        Self::try_is_crawler(user_agent).unwrap_or(false)
    }

    /// Fallible counterpart of PHP's `Crawler::isCrawler($userAgent)`.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::Crawler;
    /// assert!(Crawler::try_is_crawler("Googlebot/2.1")?);
    /// # Ok::<(), laravel_rust_crawler_detect::CrawlerDetectError>(())
    /// ```
    pub fn try_is_crawler(user_agent: &str) -> Result<bool, CrawlerDetectError> {
        CrawlerDetect::new().try_is_crawler(Some(user_agent))
    }

    /// Returns the classification and match for an explicit user agent, corresponding to PHP's
    /// `Crawler::isCrawler($userAgent)` and `Crawler::getMatches()`.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::Crawler;
    /// assert_eq!(Crawler::detect("Googlebot/2.1")?.matches(), Some("Googlebot"));
    /// # Ok::<(), laravel_rust_crawler_detect::CrawlerDetectError>(())
    /// ```
    pub fn detect(user_agent: &str) -> Result<Detection, CrawlerDetectError> {
        CrawlerDetect::new().detect(user_agent)
    }

    /// Evaluates request headers with default limits, like PHP's `Crawler::isCrawler()`.
    ///
    /// ```
    /// # use laravel::{axum::body::Body, http::Request};
    /// # use laravel_rust_crawler_detect::Crawler;
    /// let request = Request::from_http(laravel::axum::http::Request::new(Body::empty()));
    /// assert!(!Crawler::detect_request(&request)?.is_crawler());
    /// # Ok::<(), laravel_rust_crawler_detect::CrawlerDetectError>(())
    /// ```
    pub fn detect_request(request: &Request) -> Result<Detection, CrawlerDetectError> {
        request::detect_request(request)
    }

    /// Classifies a request like PHP's `Request::isCrawler()`, using middleware's result if present.
    ///
    /// ```
    /// # use laravel::{axum::body::Body, http::Request};
    /// # use laravel_rust_crawler_detect::Crawler;
    /// let request = Request::from_http(laravel::axum::http::Request::new(Body::empty()));
    /// assert!(!Crawler::is_crawler_request(&request));
    /// ```
    pub fn is_crawler_request(request: &Request) -> bool {
        request::is_crawler(request)
    }

    /// Creates an owned detector initialized with request headers, like PHP's `Request::crawler()`.
    ///
    /// ```
    /// # use laravel::{axum::body::Body, http::Request};
    /// # use laravel_rust_crawler_detect::Crawler;
    /// let request = Request::from_http(laravel::axum::http::Request::new(Body::empty()));
    /// assert_eq!(Crawler::from_request(&request)?.get_user_agent(), None);
    /// # Ok::<(), laravel_rust_crawler_detect::CrawlerDetectError>(())
    /// ```
    pub fn from_request(request: &Request) -> Result<CrawlerDetect, CrawlerDetectError> {
        request.crawler()
    }

    /// Lists the default upstream header names, like PHP's `Crawler::getUaHttpHeaders()`.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::Crawler;
    /// assert!(Crawler::ua_http_headers().contains(&"HTTP_USER_AGENT"));
    /// ```
    pub fn ua_http_headers() -> &'static [&'static str] {
        default_ua_http_headers()
    }

    /// Resolves the detector singleton bound by PHP's `LaravelCrawlerDetectServiceProvider`
    /// equivalent.
    ///
    /// ```
    /// use laravel::container::Container;
    /// use laravel_rust_crawler_detect::Crawler;
    ///
    /// async fn classify(app: &Container) -> laravel::Result<bool> {
    ///     let detector = Crawler::resolve(app).await?;
    ///     Ok(detector.detect("Googlebot/2.1").is_ok_and(|result| result.is_crawler()))
    /// }
    /// ```
    pub async fn resolve(app: &Container) -> laravel::Result<Arc<CrawlerDetect>> {
        app.resolve::<CrawlerDetect>().await
    }
}
