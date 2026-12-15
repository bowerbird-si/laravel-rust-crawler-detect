use laravel::config::{Env, Section};
use thiserror::Error;

use crate::{CrawlerDetect, CrawlerDetectError, Limits};

const MAX_INPUT_BYTES: &str = "CRAWLER_DETECT_MAX_INPUT_BYTES";
const MAX_HEADERS: &str = "CRAWLER_DETECT_MAX_HEADERS";
const MAX_PATTERNS: &str = "CRAWLER_DETECT_MAX_PATTERNS";
const MAX_REGEX_SIZE_BYTES: &str = "CRAWLER_DETECT_MAX_REGEX_SIZE_BYTES";
const MAX_DFA_SIZE_BYTES: &str = "CRAWLER_DETECT_MAX_DFA_SIZE_BYTES";

/// Invalid configuration for Rust's crawler detection limits.
///
/// ```
/// use laravel_rust_crawler_detect::{ConfigError, CrawlerDetectConfig};
///
/// let result = CrawlerDetectConfig::default().with_limits(
///     laravel_rust_crawler_detect::Limits::default().with_max_headers(0),
/// ).validate();
/// assert!(matches!(result, Err(ConfigError::InvalidLimit("CRAWLER_DETECT_MAX_HEADERS"))));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// The named environment setting must be a positive integer.
    #[error("{0} must be a positive integer")]
    InvalidLimit(&'static str),
}

/// Configures the resource limits for [`CrawlerDetectServiceProvider`](crate::CrawlerDetectServiceProvider).
/// PHP's `LaravelCrawlerDetectServiceProvider` uses the upstream detector's defaults.
///
/// ```
/// use laravel_rust_crawler_detect::{CrawlerDetectConfig, Limits};
///
/// let config = CrawlerDetectConfig::default().with_limits(Limits::default().with_max_headers(32));
/// assert_eq!(config.limits().max_headers(), 32);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Section)]
#[non_exhaustive]
pub struct CrawlerDetectConfig {
    #[env(with = read_limits)]
    limits: Limits,
}

fn read_limits(env: &Env) -> Option<Limits> {
    let defaults = Limits::default();
    Some(
        defaults
            .with_max_input_bytes(read_limit(env, MAX_INPUT_BYTES, defaults.max_input_bytes()))
            .with_max_headers(read_limit(env, MAX_HEADERS, defaults.max_headers()))
            .with_max_patterns(read_limit(env, MAX_PATTERNS, defaults.max_patterns()))
            .with_max_regex_size_bytes(read_limit(
                env,
                MAX_REGEX_SIZE_BYTES,
                defaults.max_regex_size_bytes(),
            ))
            .with_max_dfa_size_bytes(read_limit(env, MAX_DFA_SIZE_BYTES, defaults.max_dfa_size_bytes())),
    )
}

fn read_limit(env: &Env, key: &str, default: usize) -> usize {
    // Keep an invalid setting distinguishable from an absent one so validate can report it.
    env.get::<String>(key)
        .filter(|value| !value.is_empty())
        .map_or(default, |value| value.parse().unwrap_or(0))
}

impl CrawlerDetectConfig {
    /// Use the supplied detector limits in place of the defaults or environment settings.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::{CrawlerDetectConfig, Limits};
    /// let config = CrawlerDetectConfig::default().with_limits(Limits::default().with_max_headers(32));
    /// assert_eq!(config.limits().max_headers(), 32);
    /// ```
    #[must_use]
    pub const fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// Rejects zero or malformed limits.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::CrawlerDetectConfig;
    /// assert!(CrawlerDetectConfig::default().validate().is_ok());
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] for the first invalid setting.
    pub fn validate(&self) -> Result<(), ConfigError> {
        for (key, value) in [
            (MAX_INPUT_BYTES, self.limits.max_input_bytes()),
            (MAX_HEADERS, self.limits.max_headers()),
            (MAX_PATTERNS, self.limits.max_patterns()),
            (MAX_REGEX_SIZE_BYTES, self.limits.max_regex_size_bytes()),
            (MAX_DFA_SIZE_BYTES, self.limits.max_dfa_size_bytes()),
        ] {
            if value == 0 {
                return Err(ConfigError::InvalidLimit(key));
            }
        }
        Ok(())
    }

    /// Returns the configured limits.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::{CrawlerDetectConfig, Limits};
    /// assert_eq!(CrawlerDetectConfig::default().limits(), Limits::default());
    /// ```
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// Builds the Rust equivalent of PHP's `CrawlerDetect` using these limits.
    /// Call [`Self::validate`] to check the configuration before building.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::CrawlerDetectConfig;
    /// let detector = CrawlerDetectConfig::default().build_detector()?;
    /// assert!(detector.detect("Googlebot")?.is_crawler());
    /// # Ok::<(), laravel_rust_crawler_detect::CrawlerDetectError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns a [`CrawlerDetectError`] if detector construction fails.
    pub fn build_detector(&self) -> Result<CrawlerDetect, CrawlerDetectError> {
        CrawlerDetect::builder().limits(self.limits).build()
    }
}
