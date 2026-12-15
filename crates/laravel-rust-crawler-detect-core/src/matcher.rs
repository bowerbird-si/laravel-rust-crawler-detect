use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

use regex::{Regex, RegexBuilder};

use crate::generated::YANDEX_NOT_SEARCH_INDEX;
use crate::{CrawlerDetectError, Limits, RAW_CRAWLERS, RAW_EXCLUSIONS};

pub(crate) static BUILTIN: LazyLock<Arc<CompiledMatcher>> = LazyLock::new(|| {
    Arc::new(
        CompiledMatcher::new(Limits::default(), None, None)
            .unwrap_or_else(|error| panic!("generated crawler patterns failed to compile: {error}")),
    )
});

/// Validates and joins regex alternatives, like PHP's `CrawlerDetect::compileRegex`.
///
/// Each pattern must use Rust regex syntax. The returned string preserves the given
/// order and omits the PHP backtracking engine's token-prefix assertion.
///
/// ```
/// use laravel_rust_crawler_detect_core::compile_regex;
///
/// assert_eq!(compile_regex(&["Googlebot", "bingbot"])?, "(?:Googlebot|bingbot)");
/// # Ok::<(), laravel_rust_crawler_detect_core::CrawlerDetectError>(())
/// ```
pub fn compile_regex(patterns: &[&str]) -> Result<String, CrawlerDetectError> {
    let limits = Limits::default();
    let joined = join_patterns(patterns, limits)?;
    for &pattern in patterns {
        build_pattern(pattern, limits)?;
    }
    build_pattern(&joined, limits)?;
    Ok(joined)
}

#[derive(Debug)]
pub(crate) struct CompiledMatcher {
    before: Option<Regex>,
    after: Option<Regex>,
    exclusions: Option<Regex>,
}

impl CompiledMatcher {
    pub(crate) fn new(
        limits: Limits,
        crawlers: Option<&[String]>,
        exclusions: Option<&[String]>,
    ) -> Result<Self, CrawlerDetectError> {
        let (before, after) = match crawlers {
            Some(patterns) => (custom_patterns(patterns, limits)?, None),
            None => (
                build_set(&RAW_CRAWLERS[..YANDEX_NOT_SEARCH_INDEX], limits)?,
                build_set(&RAW_CRAWLERS[YANDEX_NOT_SEARCH_INDEX + 1..], limits)?,
            ),
        };
        let exclusions = match exclusions {
            Some(patterns) => custom_patterns(patterns, limits)?,
            None => build_set(RAW_EXCLUSIONS, limits)?,
        };
        Ok(Self {
            before,
            after,
            exclusions,
        })
    }

    pub(crate) fn find(&self, user_agent: &str) -> Option<String> {
        let stripped = self
            .exclusions
            .as_ref()
            .map_or_else(|| Cow::Borrowed(user_agent), |re| re.replace_all(user_agent, ""));
        let agent = stripped.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b']);
        if agent.is_empty() {
            return None;
        }

        let before = self.before.as_ref().and_then(|re| re.find(agent));
        // The second built-in regex exists only when the built-in Yandex rule is active.
        let yandex = self.after.as_ref().and_then(|_| find_yandex(agent));
        let after = self.after.as_ref().and_then(|re| re.find(agent));
        [
            before.map(|m| (m.start(), m.as_str())),
            yandex,
            after.map(|m| (m.start(), m.as_str())),
        ]
        .into_iter()
        .flatten()
        .min_by_key(|&(start, _)| start)
        .map(|(_, matched)| matched.to_owned())
    }
}

fn find_yandex(agent: &str) -> Option<(usize, &str)> {
    let bytes = agent.as_bytes();
    let start = bytes.windows(6).enumerate().find_map(|(start, token)| {
        (token.eq_ignore_ascii_case(b"yandex")
            && !bytes
                .get(start + 6..start + 12)
                .is_some_and(|suffix| suffix.eq_ignore_ascii_case(b"search")))
        .then_some(start)
    })?;
    // The six matched bytes are all ASCII, so both offsets are UTF-8 boundaries.
    Some((start, &agent[start..start + 6]))
}

fn join_patterns(patterns: &[&str], limits: Limits) -> Result<String, CrawlerDetectError> {
    let length = patterns.iter().fold(4usize, |length, pattern| {
        length.saturating_add(pattern.len()).saturating_add(1)
    });
    let length = length.saturating_sub(usize::from(!patterns.is_empty()));
    if length > limits.max_regex_size_bytes() {
        return Err(CrawlerDetectError::RegexLimitExceeded {
            message: format!(
                "pattern source is {length} bytes, limit is {} bytes",
                limits.max_regex_size_bytes()
            ),
        });
    }
    Ok(format!("(?:{})", patterns.join("|")))
}

fn custom_patterns(patterns: &[String], limits: Limits) -> Result<Option<Regex>, CrawlerDetectError> {
    let patterns: Vec<&str> = patterns.iter().map(String::as_str).collect();
    if patterns.is_empty() {
        return Ok(None);
    }
    let joined = join_patterns(&patterns, limits)?;
    for pattern in patterns {
        build_pattern(pattern, limits)?;
    }
    build_pattern(&joined, limits).map(Some)
}

fn build_set(patterns: &[&str], limits: Limits) -> Result<Option<Regex>, CrawlerDetectError> {
    let joined = join_patterns(patterns, limits)?;
    build_pattern(&joined, limits).map(Some)
}

fn build_pattern(pattern: &str, limits: Limits) -> Result<Regex, CrawlerDetectError> {
    pattern_error(
        pattern,
        RegexBuilder::new(&unicode_dots(pattern))
            .case_insensitive(true)
            .unicode(false)
            .size_limit(limits.max_regex_size_bytes())
            .dfa_size_limit(limits.max_dfa_size_bytes())
            .build(),
    )
}

fn pattern_error(pattern: &str, result: Result<Regex, regex::Error>) -> Result<Regex, CrawlerDetectError> {
    result.map_err(|error| match error {
        regex::Error::CompiledTooBig(_) => CrawlerDetectError::RegexLimitExceeded {
            message: error.to_string(),
        },
        _ => CrawlerDetectError::InvalidPattern {
            pattern: pattern.to_owned(),
            message: error.to_string(),
        },
    })
}

// Disable Unicode folding and shorthand classes, but keep dot scalar-wide.
// Escapes and character classes (including nested sets) retain their meaning.
fn unicode_dots(pattern: &str) -> String {
    let mut expanded = String::with_capacity(pattern.len());
    let mut chars = pattern.chars().peekable();
    let mut class_depth: usize = 0;
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => {
                expanded.push(ch);
                if let Some(escaped) = chars.next() {
                    expanded.push(escaped);
                }
            }
            '[' => {
                class_depth += 1;
                expanded.push(ch);
                // A closing bracket can be a literal at the start of a set.
                if chars.next_if_eq(&'^').is_some() {
                    expanded.push('^');
                }
                if chars.next_if_eq(&']').is_some() {
                    expanded.push(']');
                }
            }
            ']' => {
                class_depth = class_depth.saturating_sub(1);
                expanded.push(ch);
            }
            '.' if class_depth == 0 => expanded.push_str("(?u:.)"),
            _ => expanded.push(ch),
        }
    }
    expanded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yandex_scan_preserves_utf8_boundaries() {
        assert_eq!(find_yandex("🦀YandexSearch🐈YaNDeX"), Some((20, "YaNDeX")));
        assert_eq!(find_yandex("YandexSEArcH"), None);
    }

    #[test]
    fn dots_preserve_literal_escapes_and_character_classes() {
        assert_eq!(unicode_dots(r"\.\[.[.]"), r"\.\[(?u:.)[.]");
        assert_eq!(unicode_dots("[]a.]."), "[]a.](?u:.)");
    }

    #[test]
    #[ignore = "compile the built-in expressions at progressively tighter size limits"]
    fn measure_builtin_regex_size_limits() {
        for (name, patterns) in [
            ("crawlers before Yandex", &RAW_CRAWLERS[..YANDEX_NOT_SEARCH_INDEX]),
            (
                "crawlers after Yandex",
                &RAW_CRAWLERS[YANDEX_NOT_SEARCH_INDEX + 1..],
            ),
            ("exclusions", RAW_EXCLUSIONS),
        ] {
            let limits = Limits::default();
            let (mut low, mut high) = (0, limits.max_regex_size_bytes());
            assert!(build_set(patterns, limits).is_ok(), "{name}: default limits");
            while low + 1 < high {
                let mid = low + (high - low) / 2;
                if build_set(patterns, limits.with_max_regex_size_bytes(mid)).is_ok() {
                    high = mid;
                } else {
                    low = mid;
                }
            }
            println!("{name}: minimum accepted regex size limit {high} bytes");
        }
    }
}
