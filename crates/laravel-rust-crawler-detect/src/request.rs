use laravel::http::Request;

use crate::{Crawler, CrawlerDetect, CrawlerDetectError, Detection, HeaderValues};

fn request_headers<'a>(
    request: &'a Request,
    detector: &CrawlerDetect,
) -> Result<Vec<(&'a str, HeaderValues)>, CrawlerDetectError> {
    let headers = request.headers();
    let limits = detector.limits();
    let count = headers.len();
    let max = limits.max_headers();
    if count > max {
        return Err(CrawlerDetectError::TooManyHeaders { count, max });
    }

    let max = limits.max_input_bytes();
    let mut len = 0usize;
    let mut extracted = Vec::new();
    let mut names: Vec<_> = headers.keys().map(|name| name.as_str()).collect();
    names.sort_unstable_by_key(|name| (!name.starts_with("http_"), *name));
    for name in names {
        // HeaderMap lowercases names. Strip a SAPI prefix before normalizing hyphens, as in core.
        let suffix = name.strip_prefix("http_").unwrap_or(name);
        let accepted = detector.get_ua_http_headers().iter().any(|allowed| {
            let allowed = &allowed.as_bytes()[5..];
            suffix.len() == allowed.len()
                && suffix
                    .bytes()
                    .map(|byte| match byte {
                        b'-' => b'_',
                        byte => byte.to_ascii_uppercase(),
                    })
                    .eq(allowed.iter().copied())
        });
        if !accepted {
            continue;
        }

        let mut values = Vec::new();
        // Core adds a space after each header and joins repeated values with ", ".
        len = len.saturating_add(1);
        for value in headers.get_all(name) {
            if !values.is_empty() {
                len = len.saturating_add(2);
            }
            let bytes = value.as_bytes();
            let raw_len = len.saturating_add(bytes.len());
            if raw_len > max {
                return Err(CrawlerDetectError::InputTooLong { len: raw_len, max });
            }
            let value = String::from_utf8_lossy(bytes);
            len = len.saturating_add(value.len());
            if len > max {
                return Err(CrawlerDetectError::InputTooLong { len, max });
            }
            values.push(value.into_owned());
        }
        extracted.push((name, values.into()));
    }
    Ok(extracted)
}

pub(crate) fn detect_with(
    request: &Request,
    detector: &CrawlerDetect,
) -> Result<Detection, CrawlerDetectError> {
    detector.detect_headers(request_headers(request, detector)?)
}

/// Classifies a request like PHP's `Request::isCrawler()`, preferring an attached result.
/// Detection errors yield `false`.
///
/// ```
/// # use laravel::http::Request;
/// use laravel_rust_crawler_detect::is_crawler;
///
/// fn classify(request: &Request) -> bool {
///     is_crawler(request)
/// }
/// ```
pub fn is_crawler(request: &Request) -> bool {
    if let Some(detection) = crawler_detection(request) {
        return detection.is_crawler();
    }
    detect_request(request).is_ok_and(|detection| detection.is_crawler())
}

/// Classifies an explicit user agent like PHP's `Crawler::isCrawler($userAgent)`.
///
/// ```
/// use laravel_rust_crawler_detect::is_crawler_agent;
/// assert!(is_crawler_agent("Googlebot/2.1"));
/// ```
pub fn is_crawler_agent(user_agent: &str) -> bool {
    Crawler::is_crawler(user_agent)
}

/// Borrows the detection attached by [`DetectCrawler`](crate::DetectCrawler) or
/// [`BlockCrawlers`](crate::BlockCrawlers).
///
/// ```
/// # use laravel::http::Request;
/// use laravel_rust_crawler_detect::crawler_detection;
///
/// fn matched(request: &Request) -> Option<&str> {
///     crawler_detection(request)?.matches()
/// }
/// ```
pub fn crawler_detection(request: &Request) -> Option<&Detection> {
    request.extension::<Detection>()
}

/// Evaluates the request headers with default limits, like PHP's `Request::isCrawler()`
/// and `Request::crawler()->getMatches()`.
///
/// ```
/// # use laravel::http::Request;
/// use laravel_rust_crawler_detect::{CrawlerDetectError, detect_request};
///
/// fn classify(request: &Request) -> Result<bool, CrawlerDetectError> {
///     Ok(detect_request(request)?.is_crawler())
/// }
/// ```
pub fn detect_request(request: &Request) -> Result<Detection, CrawlerDetectError> {
    detect_with(request, &CrawlerDetect::new())
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for laravel::http::Request {}
}

/// Crawler detection methods corresponding to PHP's `Request::crawler()` and `Request::isCrawler()`.
///
/// ```
/// use laravel::http::Request;
/// use laravel_rust_crawler_detect::CrawlerRequestExt;
///
/// async fn handler(request: Request) -> String {
///     request.crawler_matches().unwrap_or_default()
/// }
/// ```
pub trait CrawlerRequestExt: sealed::Sealed {
    /// Returns an owned detector initialized with request headers and default limits,
    /// corresponding to PHP's `Request::crawler()`.
    ///
    /// ```
    /// # use laravel::http::Request;
    /// # use laravel_rust_crawler_detect::{CrawlerDetectError, CrawlerRequestExt};
    /// fn classify(request: &Request) -> Result<bool, CrawlerDetectError> {
    ///     request.crawler()?.try_is_crawler(None)
    /// }
    /// ```
    fn crawler(&self) -> Result<CrawlerDetect, CrawlerDetectError>;

    /// Classifies the request like PHP's `Request::isCrawler()`, using middleware's result if present.
    ///
    /// ```
    /// # use laravel::http::Request;
    /// # use laravel_rust_crawler_detect::CrawlerRequestExt;
    /// fn classify(request: &Request) -> bool {
    ///     request.is_crawler()
    /// }
    /// ```
    fn is_crawler(&self) -> bool;

    /// Evaluates an explicit user agent without changing request state, like PHP's
    /// `Request::isCrawler($userAgent)`. An empty override or `"0"` selects the request's classification.
    ///
    /// ```
    /// # use laravel::http::Request;
    /// # use laravel_rust_crawler_detect::CrawlerRequestExt;
    /// fn classify_override(request: &Request) -> bool {
    ///     request.is_crawler_agent("Googlebot/2.1")
    /// }
    /// ```
    fn is_crawler_agent(&self, user_agent: &str) -> bool;

    /// Gets the match for the request, corresponding to PHP's `Request::crawler()->getMatches()`.
    ///
    /// ```
    /// # use laravel::http::Request;
    /// # use laravel_rust_crawler_detect::CrawlerRequestExt;
    /// fn matched(request: &Request) -> Option<String> {
    ///     request.crawler_matches()
    /// }
    /// ```
    fn crawler_matches(&self) -> Option<String>;

    /// Borrows the classification attached by the middleware.
    ///
    /// ```
    /// # use laravel::http::Request;
    /// # use laravel_rust_crawler_detect::CrawlerRequestExt;
    /// fn matched(request: &Request) -> Option<&str> {
    ///     request.crawler_detection()?.matches()
    /// }
    /// ```
    fn crawler_detection(&self) -> Option<&Detection>;
}

impl CrawlerRequestExt for Request {
    fn crawler(&self) -> Result<CrawlerDetect, CrawlerDetectError> {
        let mut detector = CrawlerDetect::new();
        detector.try_set_http_headers(request_headers(self, &detector)?)?;
        detector.try_set_user_agent(None)?;
        Ok(detector)
    }

    fn is_crawler(&self) -> bool {
        is_crawler(self)
    }

    fn is_crawler_agent(&self, user_agent: &str) -> bool {
        if user_agent.is_empty() || user_agent == "0" {
            return self.is_crawler();
        }
        is_crawler_agent(user_agent)
    }

    fn crawler_matches(&self) -> Option<String> {
        if let Some(detection) = self.crawler_detection() {
            return detection.matches().map(str::to_owned);
        }
        detect_request(self).ok()?.matches().map(str::to_owned)
    }

    fn crawler_detection(&self) -> Option<&Detection> {
        crawler_detection(self)
    }
}
