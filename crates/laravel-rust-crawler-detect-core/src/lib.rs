//! Framework-free crawler detection for user-agent strings and HTTP headers.
//!
//! ```
//! use laravel_rust_crawler_detect_core::CrawlerDetect;
//!
//! let detection = CrawlerDetect::new().detect("Googlebot/2.1")?;
//! assert!(detection.is_crawler());
//! assert_eq!(detection.matches(), Some("Googlebot"));
//! # Ok::<(), laravel_rust_crawler_detect_core::CrawlerDetectError>(())
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod generated;
mod headers;
mod limits;
mod matcher;

use std::borrow::Cow;
use std::sync::Arc;

pub use generated::{RAW_CRAWLERS, RAW_EXCLUSIONS, UA_HTTP_HEADERS, UPSTREAM_COMMIT, UPSTREAM_VERSION};
pub use headers::{HeaderValues, IntoHeaderValues};
pub use limits::{
    DEFAULT_MAX_DFA_SIZE_BYTES, DEFAULT_MAX_HEADERS, DEFAULT_MAX_INPUT_BYTES, DEFAULT_MAX_PATTERNS,
    DEFAULT_MAX_REGEX_SIZE_BYTES, Limits,
};
pub use matcher::compile_regex;

use headers::{DEFAULT_HEADERS, Headers, canonical_name, collect_headers, combine_headers};
use matcher::{BUILTIN, CompiledMatcher, isolated_union_len};

/// Returns the upstream header list used by PHP's `CrawlerDetect::getUaHttpHeaders`.
///
/// ```
/// use laravel_rust_crawler_detect_core::default_ua_http_headers;
///
/// assert_eq!(default_ua_http_headers()[0], "HTTP_USER_AGENT");
/// ```
pub fn default_ua_http_headers() -> &'static [&'static str] {
    UA_HTTP_HEADERS
}

/// Failures from the Rust detector's fallible APIs.
///
/// ```
/// use laravel_rust_crawler_detect_core::{compile_regex, CrawlerDetectError};
///
/// assert!(matches!(compile_regex(&["(?=bot)"]), Err(CrawlerDetectError::InvalidPattern { .. })));
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CrawlerDetectError {
    /// An input exceeded the configured byte limit.
    #[error("input is {len} bytes, limit is {max} bytes")]
    InputTooLong {
        /// Measured byte length.
        len: usize,
        /// Configured byte limit.
        max: usize,
    },
    /// The iterator yielded more entries than the configured header limit.
    #[error("received at least {count} headers, limit is {max}")]
    TooManyHeaders {
        /// Number of entries encountered when the limit was exceeded.
        count: usize,
        /// Configured entry limit.
        max: usize,
    },
    /// A custom list contains more patterns than the configured limit.
    #[error("received {count} patterns, limit is {max}")]
    TooManyPatterns {
        /// Number of patterns supplied.
        count: usize,
        /// Configured limit for a custom list.
        max: usize,
    },
    /// A pattern could not be parsed as a Rust regex.
    #[error("invalid regex pattern {pattern:?}: {message}")]
    InvalidPattern {
        /// Pattern that failed to compile.
        pattern: String,
        /// Diagnostic from the regex engine.
        message: String,
    },
    /// A regex exceeded the configured size limit.
    #[error("regex size limit exceeded: {message}")]
    RegexLimitExceeded {
        /// Details about the limit that was exceeded.
        message: String,
    },
}

/// Result of a stateless evaluation, corresponding to PHP's `isCrawler` and `getMatches`.
/// The default represents a non-crawler result with no user agent or match.
#[non_exhaustive]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detection {
    user_agent: Option<String>,
    matched: Option<String>,
}

impl Detection {
    /// Returns the classification from PHP's `CrawlerDetect::isCrawler`.
    pub fn is_crawler(&self) -> bool {
        self.matched.is_some()
    }

    /// Returns the full match, as PHP's `CrawlerDetect::getMatches` does.
    pub fn matches(&self) -> Option<&str> {
        self.matched.as_deref()
    }

    /// Returns the input before exclusion removal and trimming.
    ///
    /// For headers, this is the result of PHP's `CrawlerDetect::setUserAgent(null)`.
    pub fn user_agent(&self) -> Option<&str> {
        self.user_agent.as_deref()
    }
}

/// Detector with optional stored headers and user agent, corresponding to PHP's `CrawlerDetect`.
///
/// ```
/// use laravel_rust_crawler_detect_core::CrawlerDetect;
///
/// let mut detector = CrawlerDetect::with_headers([("User-Agent", "Googlebot/2.1")]);
/// assert!(detector.is_crawler(None));
/// assert_eq!(detector.get_matches(), Some("Googlebot"));
/// ```
#[derive(Debug, Clone, Default)]
pub struct CrawlerDetect {
    limits: Limits,
    matcher: Option<Result<Arc<CompiledMatcher>, CrawlerDetectError>>,
    ua_http_headers: Option<Arc<[Cow<'static, str>]>>,
    headers: Headers,
    user_agent: Option<String>,
    user_agent_is_explicit: bool,
    matches: Option<String>,
}

impl CrawlerDetect {
    /// Creates a detector with upstream defaults, like PHP's `CrawlerDetect::__construct`.
    ///
    /// The built-in patterns are compiled on first evaluation and shared across detectors.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a detector from headers, like PHP's `CrawlerDetect::__construct($headers)`.
    ///
    /// A limit error yields a detector with empty headers and no stored user agent.
    pub fn with_headers<K: AsRef<str>, V: IntoHeaderValues>(
        headers: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        Self::try_with_headers(headers).unwrap_or_default()
    }

    /// Fallible counterpart of `with_headers`, modeled on PHP's `CrawlerDetect::__construct`.
    pub fn try_with_headers<K: AsRef<str>, V: IntoHeaderValues>(
        headers: impl IntoIterator<Item = (K, V)>,
    ) -> Result<Self, CrawlerDetectError> {
        let mut detector = Self::new();
        detector.try_set_http_headers(headers)?;
        detector.try_set_user_agent(None)?;
        Ok(detector)
    }

    /// Creates a detector with a stored user agent, like PHP's `CrawlerDetect::__construct`.
    ///
    /// An oversized value yields a detector with no stored user agent.
    pub fn with_user_agent(user_agent: impl AsRef<str>) -> Self {
        let mut detector = Self::new();
        let _ = detector.try_set_user_agent(Some(user_agent.as_ref()));
        detector
    }

    /// Creates a detector with the given limits and the built-in pattern and header lists.
    ///
    /// If compilation exceeds the supplied regex size limit, fallible detection
    /// methods return the compilation error. Use the builder to get that error at construction.
    pub fn with_limits(limits: Limits) -> Self {
        Self {
            limits,
            matcher: configured_matcher(limits, None, None),
            ..Self::new()
        }
    }

    /// Starts configuring the Rust equivalent of PHP's `CrawlerDetect`.
    pub fn builder() -> CrawlerDetectBuilder {
        CrawlerDetectBuilder::default()
    }

    /// Replaces headers, like PHP's `CrawlerDetect::setHttpHeaders`.
    ///
    /// A stored user agent built from the headers is rebuilt from the new headers.
    /// An explicit user agent passed to the constructor or `set_user_agent(Some(..))`
    /// is kept. A limit error preserves the previous headers and user agent.
    pub fn set_http_headers<K: AsRef<str>, V: IntoHeaderValues>(
        &mut self,
        headers: impl IntoIterator<Item = (K, V)>,
    ) {
        let _ = self.try_set_http_headers(headers);
    }

    /// Fallible counterpart of PHP's `CrawlerDetect::setHttpHeaders`.
    ///
    /// Headers and any rebuilt user agent replace the stored values after all
    /// entries pass the configured limits. For duplicate canonical names, the last
    /// entry wins. An explicit user agent is left unchanged.
    pub fn try_set_http_headers<K: AsRef<str>, V: IntoHeaderValues>(
        &mut self,
        headers: impl IntoIterator<Item = (K, V)>,
    ) -> Result<(), CrawlerDetectError> {
        let headers = collect_headers(headers, self.get_ua_http_headers(), self.limits)?;
        if self.user_agent_is_explicit {
            self.headers = headers;
            return Ok(());
        }
        let user_agent = combine_headers(&headers, self.get_ua_http_headers(), self.limits)?;
        self.headers = headers;
        self.user_agent = user_agent;
        Ok(())
    }

    /// Returns the canonical header list, like PHP's `CrawlerDetect::getUaHttpHeaders`.
    pub fn get_ua_http_headers(&self) -> &[Cow<'static, str>] {
        self.ua_http_headers.as_deref().unwrap_or(&DEFAULT_HEADERS)
    }

    /// Stores an explicit user agent or rebuilds it from the headers when passed `None`.
    ///
    /// Like PHP's `CrawlerDetect::setUserAgent`, this returns the stored value on success.
    /// Passing `None` also makes the stored user agent follow later `set_http_headers`
    /// calls again; passing `Some` marks it explicit. On a limit error, the previous
    /// value and explicit flag are preserved and this returns `None`.
    pub fn set_user_agent(&mut self, user_agent: Option<&str>) -> Option<&str> {
        self.try_set_user_agent(user_agent).ok().flatten()
    }

    /// Fallible counterpart of PHP's `CrawlerDetect::setUserAgent`.
    pub fn try_set_user_agent(
        &mut self,
        user_agent: Option<&str>,
    ) -> Result<Option<&str>, CrawlerDetectError> {
        let (stored, explicit) = match user_agent {
            Some(agent) => {
                self.limits.check_input(agent.len())?;
                (Some(agent.to_owned()), true)
            }
            None => (
                combine_headers(&self.headers, self.get_ua_http_headers(), self.limits)?,
                false,
            ),
        };
        self.user_agent = stored;
        self.user_agent_is_explicit = explicit;
        Ok(self.get_user_agent())
    }

    /// Returns the stored user agent, like PHP's `CrawlerDetect::getUserAgent`.
    pub fn get_user_agent(&self) -> Option<&str> {
        self.user_agent.as_deref()
    }

    /// Evaluates a user agent and records its match, like PHP's `CrawlerDetect::isCrawler`.
    ///
    /// An empty argument, `"0"`, or `None` selects the stored user agent. Errors yield `false`.
    pub fn is_crawler(&mut self, user_agent: Option<&str>) -> bool {
        self.try_is_crawler(user_agent).unwrap_or(false)
    }

    /// Fallible counterpart of PHP's `CrawlerDetect::isCrawler`.
    ///
    /// Every call clears the previous match. The supplied user agent is used for this call only.
    pub fn try_is_crawler(&mut self, user_agent: Option<&str>) -> Result<bool, CrawlerDetectError> {
        self.matches = None;
        let agent = user_agent
            .filter(|agent| !agent.is_empty() && *agent != "0")
            .or_else(|| self.get_user_agent().filter(|agent| *agent != "0"))
            .unwrap_or_default();
        self.matches = self.find(agent)?;
        Ok(self.matches.is_some())
    }

    /// Returns the last stateful match, like PHP's `CrawlerDetect::getMatches`.
    pub fn get_matches(&self) -> Option<&str> {
        self.matches.as_deref()
    }

    /// Evaluates an explicit user agent with PHP's `CrawlerDetect::isCrawler` rules.
    ///
    /// This method leaves the stored user agent and match unchanged.
    pub fn detect(&self, user_agent: &str) -> Result<Detection, CrawlerDetectError> {
        let matched = self.find(user_agent)?;
        Ok(Detection {
            user_agent: Some(user_agent.to_owned()),
            matched,
        })
    }

    /// Evaluates supplied headers with PHP's `CrawlerDetect` header and detection rules.
    ///
    /// This method leaves the stored headers, user agent and match unchanged.
    pub fn detect_headers<K: AsRef<str>, V: IntoHeaderValues>(
        &self,
        headers: impl IntoIterator<Item = (K, V)>,
    ) -> Result<Detection, CrawlerDetectError> {
        let allowed = self.get_ua_http_headers();
        let stored = collect_headers(headers, allowed, self.limits)?;
        let user_agent = combine_headers(&stored, allowed, self.limits)?;
        let matched = self.find(user_agent.as_deref().unwrap_or_default())?;
        Ok(Detection { user_agent, matched })
    }

    /// Returns the limits used by the detector.
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    fn find(&self, agent: &str) -> Result<Option<String>, CrawlerDetectError> {
        self.limits.check_input(agent.len())?;
        let matcher = match &self.matcher {
            Some(configured) => configured.as_deref().map_err(Clone::clone)?,
            None => &BUILTIN,
        };
        Ok(matcher.find(agent))
    }
}

fn configured_matcher(
    limits: Limits,
    crawlers: Option<&[String]>,
    exclusions: Option<&[String]>,
) -> Option<Result<Arc<CompiledMatcher>, CrawlerDetectError>> {
    let defaults = Limits::default();
    let custom = crawlers.is_some()
        || exclusions.is_some()
        || limits.max_regex_size_bytes() != defaults.max_regex_size_bytes()
        || limits.max_dfa_size_bytes() != defaults.max_dfa_size_bytes();
    custom.then(|| CompiledMatcher::new(limits, crawlers, exclusions).map(Arc::new))
}

/// Configures the Rust equivalent of PHP's `CrawlerDetect` with trusted startup
/// or application configuration.
///
/// Pass untrusted request headers to [`CrawlerDetect::try_with_headers`] or
/// [`CrawlerDetect::detect_headers`]. Supply pattern lists from trusted configuration.
///
/// ```
/// use laravel_rust_crawler_detect_core::CrawlerDetect;
///
/// let detector = CrawlerDetect::builder().crawlers(["^indexer"]).build()?;
/// assert!(detector.detect("Indexer/1.0")?.is_crawler());
/// # Ok::<(), laravel_rust_crawler_detect_core::CrawlerDetectError>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct CrawlerDetectBuilder {
    limits: Limits,
    crawlers: Option<Result<Vec<String>, CrawlerDetectError>>,
    exclusions: Option<Result<Vec<String>, CrawlerDetectError>>,
    ua_http_headers: Option<Vec<Cow<'static, str>>>,
    headers: Vec<(String, HeaderValues)>,
    user_agent: Option<String>,
}

fn collect_patterns(
    patterns: impl IntoIterator<Item = impl Into<String>>,
    limits: Limits,
) -> Result<Vec<String>, CrawlerDetectError> {
    let max_patterns = limits.max_patterns();
    let max_bytes = limits.max_regex_size_bytes();
    let mut collected = Vec::new();
    let mut union_bytes = 4usize;
    for pattern in patterns {
        let count = collected.len() + 1;
        if count > max_patterns {
            return Err(CrawlerDetectError::TooManyPatterns {
                count,
                max: max_patterns,
            });
        }
        let pattern = pattern.into();
        union_bytes = isolated_union_len(union_bytes, pattern.len(), !collected.is_empty());
        if union_bytes > max_bytes {
            return Err(CrawlerDetectError::RegexLimitExceeded {
                message: format!("pattern source exceeds {max_bytes} bytes"),
            });
        }
        collected.push(pattern);
    }
    Ok(collected)
}

impl CrawlerDetectBuilder {
    /// Sets the limits applied to regex compilation and input.
    ///
    /// Call this before [`Self::crawlers`] or [`Self::exclusions`] so pattern ingestion
    /// enforces the custom bounds immediately.
    pub fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// Replaces the patterns from PHP's crawler fixture using trusted startup configuration.
    ///
    /// Stops consuming the iterator as soon as the configured pattern count or source
    /// byte budget is exceeded and reports that error from [`Self::build`].
    ///
    /// Patterns use Rust regex syntax with ASCII case folding and shorthand
    /// character classes by default. A scoped `(?u:...)` enables Unicode mode.
    pub fn crawlers(mut self, patterns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.crawlers = Some(collect_patterns(patterns, self.limits));
        self
    }

    /// Replaces PHP's exclusions with patterns from trusted startup configuration.
    ///
    /// Uses the crawler pattern syntax. Stops consuming the iterator as soon as the
    /// configured pattern count or source byte budget is exceeded and reports that error
    /// from [`Self::build`].
    pub fn exclusions(mut self, patterns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.exclusions = Some(collect_patterns(patterns, self.limits));
        self
    }

    /// Replaces PHP's default user-agent header list, in evaluation order.
    ///
    /// Accepts both ordinary and SAPI-style header names and stores them in canonical form.
    pub fn ua_http_headers(mut self, names: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        self.ua_http_headers = Some(
            names
                .into_iter()
                .map(|name| Cow::Owned(canonical_name(name.as_ref())))
                .collect(),
        );
        self
    }

    /// Supplies initial headers, like PHP's `CrawlerDetect::__construct`.
    ///
    /// The builder takes ownership of trusted entries here. [`Self::build`] enforces
    /// the configured limits before flattening and combining values.
    pub fn headers<K: AsRef<str>, V: IntoHeaderValues>(
        mut self,
        headers: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        self.headers = headers
            .into_iter()
            .map(|(name, value)| (name.as_ref().to_owned(), value.into()))
            .collect();
        self
    }

    /// Supplies an explicit initial user agent, like PHP's `CrawlerDetect::__construct`.
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }

    /// Constructs the detector and reports invalid patterns or exceeded limits.
    ///
    /// An explicit user agent from [`Self::user_agent`] is stored before the headers,
    /// so each header value is limited on its own. Without one, the user agent is
    /// built from the headers and must fit the input limit together.
    pub fn build(self) -> Result<CrawlerDetect, CrawlerDetectError> {
        let crawlers = self.crawlers.transpose()?;
        let exclusions = self.exclusions.transpose()?;
        let matcher =
            configured_matcher(self.limits, crawlers.as_deref(), exclusions.as_deref()).transpose()?;
        let mut detector = CrawlerDetect {
            limits: self.limits,
            matcher: matcher.map(Ok),
            ua_http_headers: self.ua_http_headers.map(Arc::from),
            ..CrawlerDetect::new()
        };
        match self.user_agent.as_deref() {
            Some(user_agent) => {
                detector.try_set_user_agent(Some(user_agent))?;
                detector.try_set_http_headers(self.headers)?;
            }
            None => {
                detector.try_set_http_headers(self.headers)?;
                detector.try_set_user_agent(None)?;
            }
        }
        Ok(detector)
    }
}
