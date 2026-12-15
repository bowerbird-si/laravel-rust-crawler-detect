/// Default maximum user-agent or flattened header length in bytes.
pub const DEFAULT_MAX_INPUT_BYTES: usize = 16_384;
/// Default maximum number of header entries inspected per operation.
pub const DEFAULT_MAX_HEADERS: usize = 256;
/// Default maximum number of patterns in each custom list.
pub const DEFAULT_MAX_PATTERNS: usize = 2_048;
/// Default approximate regex compilation limit in bytes, per expression.
pub const DEFAULT_MAX_REGEX_SIZE_BYTES: usize = 2 * 1024 * 1024;
/// Default approximate lazy DFA cache limit in bytes, per expression.
pub const DEFAULT_MAX_DFA_SIZE_BYTES: usize = 2 * 1024 * 1024;

/// Resource limits for crawler detection. PHP's detector has no equivalent.
///
/// ```
/// use laravel_rust_crawler_detect_core::Limits;
///
/// let limits = Limits::default().with_max_headers(32);
/// assert_eq!(limits.max_headers(), 32);
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    max_input_bytes: usize,
    max_headers: usize,
    max_patterns: usize,
    max_regex_size_bytes: usize,
    max_dfa_size_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_bytes: DEFAULT_MAX_INPUT_BYTES,
            max_headers: DEFAULT_MAX_HEADERS,
            max_patterns: DEFAULT_MAX_PATTERNS,
            max_regex_size_bytes: DEFAULT_MAX_REGEX_SIZE_BYTES,
            max_dfa_size_bytes: DEFAULT_MAX_DFA_SIZE_BYTES,
        }
    }
}

impl Limits {
    /// Sets the byte limit for user agents and flattened header values.
    ///
    /// ```
    /// use laravel_rust_crawler_detect_core::Limits;
    /// let limits = Limits::default().with_max_input_bytes(4096);
    /// assert_eq!(limits.max_input_bytes(), 4096);
    /// ```
    pub fn with_max_input_bytes(mut self, bytes: usize) -> Self {
        self.max_input_bytes = bytes;
        self
    }

    /// Sets the entry limit for HTTP headers, including unrecognized names.
    ///
    /// ```
    /// use laravel_rust_crawler_detect_core::Limits;
    /// let limits = Limits::default().with_max_headers(32);
    /// assert_eq!(limits.max_headers(), 32);
    /// ```
    pub fn with_max_headers(mut self, count: usize) -> Self {
        self.max_headers = count;
        self
    }

    /// Sets the pattern count limit for each custom crawler or exclusion list.
    ///
    /// ```
    /// use laravel_rust_crawler_detect_core::Limits;
    /// let limits = Limits::default().with_max_patterns(128);
    /// assert_eq!(limits.max_patterns(), 128);
    /// ```
    pub fn with_max_patterns(mut self, count: usize) -> Self {
        self.max_patterns = count;
        self
    }

    /// Sets the source byte limit and approximate compiled size limit per expression.
    ///
    /// ```
    /// use laravel_rust_crawler_detect_core::Limits;
    /// let limits = Limits::default().with_max_regex_size_bytes(1_048_576);
    /// assert_eq!(limits.max_regex_size_bytes(), 1_048_576);
    /// ```
    pub fn with_max_regex_size_bytes(mut self, bytes: usize) -> Self {
        self.max_regex_size_bytes = bytes;
        self
    }

    /// Sets the approximate lazy DFA cache capacity for each regex.
    ///
    /// ```
    /// use laravel_rust_crawler_detect_core::Limits;
    /// let limits = Limits::default().with_max_dfa_size_bytes(1_048_576);
    /// assert_eq!(limits.max_dfa_size_bytes(), 1_048_576);
    /// ```
    pub fn with_max_dfa_size_bytes(mut self, bytes: usize) -> Self {
        self.max_dfa_size_bytes = bytes;
        self
    }

    /// Returns the input byte limit.
    pub fn max_input_bytes(&self) -> usize {
        self.max_input_bytes
    }

    /// Returns the header entry limit.
    pub fn max_headers(&self) -> usize {
        self.max_headers
    }

    /// Returns the pattern count limit for each custom list.
    pub fn max_patterns(&self) -> usize {
        self.max_patterns
    }

    /// Returns the regex source and approximate compiled size limit in bytes.
    pub fn max_regex_size_bytes(&self) -> usize {
        self.max_regex_size_bytes
    }

    /// Returns the approximate lazy DFA cache capacity in bytes.
    pub fn max_dfa_size_bytes(&self) -> usize {
        self.max_dfa_size_bytes
    }

    pub(crate) fn check_input(&self, len: usize) -> Result<(), crate::CrawlerDetectError> {
        if len > self.max_input_bytes {
            return Err(crate::CrawlerDetectError::InputTooLong {
                len,
                max: self.max_input_bytes,
            });
        }
        Ok(())
    }
}
