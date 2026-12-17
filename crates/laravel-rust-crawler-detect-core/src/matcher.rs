use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

use regex::bytes::{Regex, RegexBuilder};
use regex_syntax::ast::{Ast, parse::Parser};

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
/// Each pattern must use Rust regex syntax and is wrapped in its own non-capturing
/// group so inline flags cannot bleed into later alternatives. The returned string is
/// the exact expression validated by the engine and omits PHP's backtracking guard.
///
/// ```
/// use laravel_rust_crawler_detect_core::compile_regex;
///
/// assert_eq!(
///     compile_regex(&["Googlebot", "bingbot"])?,
///     "(?:(?:Googlebot)|(?:bingbot))",
/// );
/// # Ok::<(), laravel_rust_crawler_detect_core::CrawlerDetectError>(())
/// ```
pub fn compile_regex(patterns: &[&str]) -> Result<String, CrawlerDetectError> {
    let limits = Limits::default();
    let (union, _) = compile_custom(patterns, limits)?;
    Ok(union)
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
            Some(patterns) => custom_exclusions(patterns, limits)?,
            None => build_exclusion_set(RAW_EXCLUSIONS, limits)?,
        };
        Ok(Self {
            before,
            after,
            exclusions,
        })
    }

    pub(crate) fn find(&self, user_agent: &str) -> Option<String> {
        // PHP trims before stripping exclusions, replaces each exclusion run and its
        // surrounding whitespace with one space, then rejects a blank result without
        // trimming again. The space keeps surrounding tokens apart and preserves anchors.
        let trimmed = trim_php(user_agent.as_bytes());
        let stripped = self.exclusions.as_ref().map_or_else(
            || Cow::Borrowed(trimmed),
            |re| re.replace_all(trimmed, b" ".as_slice()),
        );
        if trim_php(&stripped).is_empty() {
            return None;
        }
        let agent = &stripped[..];

        let before = self.before.as_ref().and_then(|re| re.find(agent));
        // The second built-in regex exists only when the built-in Yandex rule is active.
        let yandex = self.after.as_ref().and_then(|_| find_yandex(agent));
        let after = self.after.as_ref().and_then(|re| re.find(agent));
        [
            before.map(|m| (m.start(), m.as_bytes())),
            yandex,
            after.map(|m| (m.start(), m.as_bytes())),
        ]
        .into_iter()
        .flatten()
        .min_by_key(|&(start, _)| start)
        .map(|(_, matched)| String::from_utf8_lossy(matched).into_owned())
    }
}

fn is_php_trim_whitespace(byte: &u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | 0x0b)
}

fn trim_php(bytes: &[u8]) -> &[u8] {
    let Some(start) = bytes.iter().position(|byte| !is_php_trim_whitespace(byte)) else {
        return &[];
    };
    let end = bytes
        .iter()
        .rposition(|byte| !is_php_trim_whitespace(byte))
        .unwrap_or(start);
    &bytes[start..=end]
}

fn find_yandex(agent: &[u8]) -> Option<(usize, &[u8])> {
    let start = agent.windows(6).enumerate().find_map(|(start, token)| {
        (token.eq_ignore_ascii_case(b"yandex")
            && !agent
                .get(start + 6..start + 12)
                .is_some_and(|suffix| suffix.eq_ignore_ascii_case(b"search")))
        .then_some(start)
    })?;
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

pub(crate) fn isolated_union_len(current: usize, pattern_len: usize, has_existing: bool) -> usize {
    let base = if has_existing { current } else { 4 };
    let wrapper = if has_existing { 5 } else { 4 };
    base.saturating_add(wrapper).saturating_add(pattern_len)
}

fn custom_patterns(patterns: &[String], limits: Limits) -> Result<Option<Regex>, CrawlerDetectError> {
    if patterns.is_empty() {
        return Ok(None);
    }
    compile_custom(patterns, limits).map(|(_, regex)| Some(regex))
}

fn custom_exclusions(patterns: &[String], limits: Limits) -> Result<Option<Regex>, CrawlerDetectError> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let (union, _) = compile_custom(patterns, limits)?;
    build_exclusion_pattern(&union, limits).map(Some)
}

fn build_exclusion_set(patterns: &[&str], limits: Limits) -> Result<Option<Regex>, CrawlerDetectError> {
    let joined = join_patterns(patterns, limits)?;
    build_exclusion_pattern(&joined, limits).map(Some)
}

fn build_exclusion_pattern(joined: &str, limits: Limits) -> Result<Regex, CrawlerDetectError> {
    let pattern = format!("(?:\\s*{joined})+\\s*");
    if pattern.len() > limits.max_regex_size_bytes() {
        return Err(CrawlerDetectError::RegexLimitExceeded {
            message: format!("pattern source exceeds {} bytes", limits.max_regex_size_bytes()),
        });
    }
    build_pattern(&pattern, limits)
}

fn compile_custom(
    patterns: &[impl AsRef<str>],
    limits: Limits,
) -> Result<(String, Regex), CrawlerDetectError> {
    if patterns.len() > limits.max_patterns() {
        return Err(CrawlerDetectError::TooManyPatterns {
            count: patterns.len(),
            max: limits.max_patterns(),
        });
    }

    let max = limits.max_regex_size_bytes();
    let mut length = 4usize;
    for (index, pattern) in patterns.iter().enumerate() {
        length = isolated_union_len(length, pattern.as_ref().len(), index > 0);
        if length > max {
            return Err(CrawlerDetectError::RegexLimitExceeded {
                message: format!("pattern source exceeds {max} bytes"),
            });
        }
    }
    if length > max {
        return Err(CrawlerDetectError::RegexLimitExceeded {
            message: format!("pattern source exceeds {max} bytes"),
        });
    }

    let mut union = String::with_capacity(length);
    let mut spans = Vec::with_capacity(patterns.len());
    union.push_str("(?:");
    for pattern in patterns {
        if !spans.is_empty() {
            union.push('|');
        }
        let start = union.len();
        union.push_str("(?:");
        union.push_str(pattern.as_ref());
        union.push(')');
        spans.push((start, union.len()));
    }
    union.push(')');

    // Even wrapped patterns can close one another's groups, e.g. `a)` and `(b`.
    // Verify that the parser saw each alternative at exactly its generated boundary.
    match Parser::new().parse(&union) {
        Ok(ast) if has_isolated_branches(&ast, union.len(), &spans) => {}
        Ok(_) => {
            return Err(custom_syntax_error(
                patterns,
                &union,
                "pattern crosses an alternative boundary",
            ));
        }
        Err(error) => return Err(custom_syntax_error(patterns, &union, error.to_string())),
    }

    let regex = build_pattern(&union, limits).map_err(|error| match error {
        CrawlerDetectError::InvalidPattern { message, .. } => custom_syntax_error(patterns, &union, message),
        other => other,
    })?;
    Ok((union, regex))
}

fn has_isolated_branches(ast: &Ast, len: usize, spans: &[(usize, usize)]) -> bool {
    let Ast::Group(group) = ast else {
        return false;
    };
    if group.span.start.offset != 0 || group.span.end.offset != len {
        return false;
    }
    let branches = match group.ast.as_ref() {
        Ast::Alternation(alternation) => alternation.asts.as_slice(),
        Ast::Empty(_) if spans.is_empty() => return true,
        branch => std::slice::from_ref(branch),
    };
    branches.len() == spans.len()
        && branches.iter().zip(spans).all(|(branch, &(start, end))| {
            matches!(branch, Ast::Group(group) if group.span.start.offset == start && group.span.end.offset == end)
        })
}

fn custom_syntax_error(
    patterns: &[impl AsRef<str>],
    union: &str,
    message: impl Into<String>,
) -> CrawlerDetectError {
    let mut parser = regex_syntax::ParserBuilder::new();
    parser.case_insensitive(true).unicode(false).utf8(false);
    for pattern in patterns {
        let pattern = pattern.as_ref();
        if let Err(error) = parser.build().parse(pattern) {
            return CrawlerDetectError::InvalidPattern {
                pattern: pattern.to_owned(),
                message: error.to_string(),
            };
        }
    }
    CrawlerDetectError::InvalidPattern {
        pattern: union.to_owned(),
        message: message.into(),
    }
}

fn build_set(patterns: &[&str], limits: Limits) -> Result<Option<Regex>, CrawlerDetectError> {
    let joined = join_patterns(patterns, limits)?;
    build_pattern(&joined, limits).map(Some)
}

fn build_pattern(pattern: &str, limits: Limits) -> Result<Regex, CrawlerDetectError> {
    RegexBuilder::new(pattern)
        .case_insensitive(true)
        .unicode(false)
        .size_limit(limits.max_regex_size_bytes())
        .dfa_size_limit(limits.max_dfa_size_bytes())
        .build()
        .map_err(|error| match error {
            regex::Error::CompiledTooBig(_) => CrawlerDetectError::RegexLimitExceeded {
                message: error.to_string(),
            },
            _ => CrawlerDetectError::InvalidPattern {
                pattern: pattern.to_owned(),
                message: error.to_string(),
            },
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yandex_scan_preserves_match_bytes() {
        assert_eq!(
            find_yandex("🦀YandexSearch🐈YaNDeX".as_bytes()),
            Some((20, b"YaNDeX".as_slice()))
        );
        assert_eq!(find_yandex(b"YandexSEArcH"), None);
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
