use std::sync::{Arc, LazyLock};

use laravel::http::{Middleware, Next, Request, Response, StatusCode};

use crate::{CrawlerDetect, Detection, crawler_detection, request::detect_with};

static DEFAULT_DETECTOR: LazyLock<Arc<CrawlerDetect>> = LazyLock::new(|| Arc::new(CrawlerDetect::new()));

#[derive(Clone, Copy)]
pub(crate) struct MiddlewareCache {
    detector_ptr: usize,
    allow_fallback: bool,
}

impl MiddlewareCache {
    fn attach(
        request: &mut Request,
        detector: &Arc<CrawlerDetect>,
        detection: Detection,
        allow_fallback: bool,
    ) {
        let extensions = request.extensions_mut();
        extensions.insert(detection);
        extensions.insert(Self {
            detector_ptr: Arc::as_ptr(detector) as usize,
            allow_fallback,
        });
    }
}

/// Determines the middleware response when crawler detection fails.
///
/// ```
/// use laravel::http::StatusCode;
/// use laravel_rust_crawler_detect::InvalidInputPolicy;
///
/// assert_eq!(
///     InvalidInputPolicy::default(),
///     InvalidInputPolicy::Reject(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE),
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidInputPolicy {
    /// Stop the request with the given HTTP status.
    Reject(StatusCode),
    /// Forward the request with an empty, non-crawler [`Detection`].
    Allow,
}

impl Default for InvalidInputPolicy {
    fn default() -> Self {
        Self::Reject(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE)
    }
}

impl InvalidInputPolicy {
    fn detect(self, request: &Request, detector: &CrawlerDetect) -> Result<(Detection, bool), StatusCode> {
        match detect_with(request, detector) {
            Ok(detection) => Ok((detection, false)),
            Err(_) => match self {
                Self::Reject(status) => Err(status),
                Self::Allow => Ok((Detection::default(), true)),
            },
        }
    }
}

/// Evaluates request headers and attaches the [`Detection`] as a request extension.
///
/// ```
/// use laravel::routing::Router;
/// use laravel_rust_crawler_detect::DetectCrawler;
///
/// fn routes(router: &mut Router) {
///     router.get("/", || async { "OK" }).middleware(DetectCrawler::new());
/// }
/// ```
#[derive(Clone, Debug)]
pub struct DetectCrawler {
    detector: Arc<CrawlerDetect>,
    invalid_input: InvalidInputPolicy,
}

impl Default for DetectCrawler {
    fn default() -> Self {
        Self::new()
    }
}

impl DetectCrawler {
    /// Creates middleware with default limits and HTTP 431 for invalid input.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::DetectCrawler;
    /// let middleware = DetectCrawler::new();
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self::with_detector(Arc::clone(&DEFAULT_DETECTOR))
    }

    /// Creates middleware using the supplied detector.
    ///
    /// ```
    /// # use std::sync::{Arc, LazyLock};
    /// # use laravel_rust_crawler_detect::{CrawlerDetect, DetectCrawler};
    /// let middleware = DetectCrawler::with_detector(Arc::new(CrawlerDetect::new()));
    /// ```
    #[must_use]
    pub fn with_detector(detector: Arc<CrawlerDetect>) -> Self {
        Self {
            detector,
            invalid_input: InvalidInputPolicy::default(),
        }
    }

    /// Selects the response to invalid input.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::{DetectCrawler, InvalidInputPolicy};
    /// let middleware = DetectCrawler::new().on_invalid_input(InvalidInputPolicy::Allow);
    /// ```
    #[must_use]
    pub const fn on_invalid_input(mut self, policy: InvalidInputPolicy) -> Self {
        self.invalid_input = policy;
        self
    }
}

impl Middleware for DetectCrawler {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        match self.invalid_input.detect(&request, &self.detector) {
            Ok((detection, allow_fallback)) => {
                MiddlewareCache::attach(&mut request, &self.detector, detection, allow_fallback);
                Ok(next.run(request).await)
            }
            Err(status) => Ok(Response::new(status)),
        }
    }
}

/// Rejects requests classified as crawlers and attaches a [`Detection`] to allowed requests.
///
/// Reuses a successful middleware result from the same detector instance. For other
/// results, it evaluates the request with its own detector and input policy.
///
/// ```
/// use laravel::routing::Router;
/// use laravel_rust_crawler_detect::BlockCrawlers;
///
/// fn routes(router: &mut Router) {
///     router.get("/", || async { "OK" }).middleware(BlockCrawlers::new());
/// }
/// ```
#[derive(Clone, Debug)]
pub struct BlockCrawlers {
    detector: Arc<CrawlerDetect>,
    status: StatusCode,
    body: Option<String>,
    invalid_input: InvalidInputPolicy,
}

impl Default for BlockCrawlers {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockCrawlers {
    /// Creates middleware with HTTP 403 for crawlers and HTTP 431 for invalid input.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::BlockCrawlers;
    /// let middleware = BlockCrawlers::new();
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self::with_detector(Arc::clone(&DEFAULT_DETECTOR))
    }

    /// Creates middleware using the supplied detector.
    ///
    /// ```
    /// # use std::sync::{Arc, LazyLock};
    /// # use laravel_rust_crawler_detect::{BlockCrawlers, CrawlerDetect};
    /// let middleware = BlockCrawlers::with_detector(Arc::new(CrawlerDetect::new()));
    /// ```
    #[must_use]
    pub fn with_detector(detector: Arc<CrawlerDetect>) -> Self {
        Self {
            detector,
            status: StatusCode::FORBIDDEN,
            body: None,
            invalid_input: InvalidInputPolicy::default(),
        }
    }

    /// Sets the HTTP status for blocked crawlers.
    ///
    /// ```
    /// # use laravel::http::StatusCode;
    /// # use laravel_rust_crawler_detect::BlockCrawlers;
    /// let middleware = BlockCrawlers::new().with_status(StatusCode::TOO_MANY_REQUESTS);
    /// ```
    #[must_use]
    pub const fn with_status(mut self, status: StatusCode) -> Self {
        self.status = status;
        self
    }

    /// Sets the plain-text response body for blocked crawlers.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::BlockCrawlers;
    /// let middleware = BlockCrawlers::new().with_body("Crawler traffic is blocked");
    /// ```
    #[must_use]
    pub fn with_body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// Selects the response to invalid input when the middleware evaluates the headers itself.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::{BlockCrawlers, InvalidInputPolicy};
    /// let middleware = BlockCrawlers::new().on_invalid_input(InvalidInputPolicy::Allow);
    /// ```
    #[must_use]
    pub const fn on_invalid_input(mut self, policy: InvalidInputPolicy) -> Self {
        self.invalid_input = policy;
        self
    }
}

impl Middleware for BlockCrawlers {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        let cached = request
            .extension::<MiddlewareCache>()
            .filter(|cache| {
                cache.detector_ptr == Arc::as_ptr(&self.detector) as usize && !cache.allow_fallback
            })
            .and_then(|_| crawler_detection(&request));
        let is_crawler = if let Some(detection) = cached {
            detection.is_crawler()
        } else {
            match self.invalid_input.detect(&request, &self.detector) {
                Ok((detection, allow_fallback)) => {
                    let is_crawler = detection.is_crawler();
                    MiddlewareCache::attach(&mut request, &self.detector, detection, allow_fallback);
                    is_crawler
                }
                Err(status) => return Ok(Response::new(status)),
            }
        };
        if is_crawler {
            return Ok(match &self.body {
                Some(body) => Response::new((self.status, body.clone())),
                None => Response::new(self.status),
            });
        }
        Ok(next.run(request).await)
    }
}
