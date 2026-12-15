use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

use crate::{CrawlerDetectError, Limits, UA_HTTP_HEADERS};

pub(crate) static DEFAULT_HEADERS: LazyLock<Vec<Cow<'static, str>>> =
    LazyLock::new(|| UA_HTTP_HEADERS.iter().copied().map(Cow::Borrowed).collect());

pub(crate) type Headers = HashMap<Cow<'static, str>, String>;

/// One or more values for a header, as accepted by PHP's `normaliseHeaderValue`.
///
/// Multiple values are joined with a comma and a space when used by the detector.
///
/// ```
/// use laravel_rust_crawler_detect_core::{CrawlerDetect, HeaderValues};
///
/// let values = HeaderValues::from(&["Browser", "Googlebot"][..]);
/// let detector = CrawlerDetect::with_headers([("User-Agent", values)]);
/// assert_eq!(detector.get_user_agent(), Some("Browser, Googlebot "));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderValues(Values);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Values {
    Single(String),
    Multiple(Vec<String>),
}

impl From<&str> for HeaderValues {
    fn from(value: &str) -> Self {
        value.to_owned().into()
    }
}

impl From<String> for HeaderValues {
    fn from(value: String) -> Self {
        Self(Values::Single(value))
    }
}

impl From<Vec<String>> for HeaderValues {
    fn from(values: Vec<String>) -> Self {
        Self(Values::Multiple(values))
    }
}

impl From<&[&str]> for HeaderValues {
    fn from(values: &[&str]) -> Self {
        values
            .iter()
            .map(|value| (*value).to_owned())
            .collect::<Vec<_>>()
            .into()
    }
}

impl From<&[String]> for HeaderValues {
    fn from(values: &[String]) -> Self {
        values.to_vec().into()
    }
}

impl From<Cow<'_, str>> for HeaderValues {
    fn from(value: Cow<'_, str>) -> Self {
        value.into_owned().into()
    }
}

impl HeaderValues {
    fn flattened_len(&self) -> usize {
        match &self.0 {
            Values::Single(value) => value.len(),
            Values::Multiple(values) => values
                .iter()
                .fold(values.len().saturating_sub(1).saturating_mul(2), |len, value| {
                    len.saturating_add(value.len())
                }),
        }
    }

    fn flatten(self) -> String {
        match self.0 {
            Values::Single(value) => value,
            Values::Multiple(values) => values.join(", "),
        }
    }
}

fn strip_sapi_prefix(name: &str) -> &str {
    if name
        .as_bytes()
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"HTTP_"))
    {
        &name[5..]
    } else {
        name
    }
}

fn normalise_byte(byte: u8) -> u8 {
    if byte == b'-' {
        b'_'
    } else {
        byte.to_ascii_uppercase()
    }
}

pub(crate) fn canonical_name(name: &str) -> String {
    format!(
        "HTTP_{}",
        strip_sapi_prefix(name).to_ascii_uppercase().replace('-', "_")
    )
}

pub(crate) fn collect_headers<K: AsRef<str>, V: Into<HeaderValues>>(
    headers: impl IntoIterator<Item = (K, V)>,
    allowed: &[Cow<'static, str>],
    limits: Limits,
) -> Result<Headers, CrawlerDetectError> {
    let mut stored = Headers::new();
    for (index, (name, value)) in headers.into_iter().enumerate() {
        if index >= limits.max_headers() {
            return Err(CrawlerDetectError::TooManyHeaders {
                count: index + 1,
                max: limits.max_headers(),
            });
        }
        let name = strip_sapi_prefix(name.as_ref()).as_bytes();
        let canonical = allowed.iter().find(|candidate| {
            let suffix = &candidate.as_bytes()[5..];
            name.len() == suffix.len()
                && name
                    .iter()
                    .copied()
                    .map(normalise_byte)
                    .eq(suffix.iter().copied())
        });
        if let Some(canonical) = canonical {
            let value = value.into();
            limits.check_input(value.flattened_len())?;
            stored.insert(canonical.clone(), value.flatten());
        }
    }
    Ok(stored)
}

pub(crate) fn combine_headers(
    stored: &Headers,
    allowed: &[Cow<'static, str>],
    limits: Limits,
) -> Result<Option<String>, CrawlerDetectError> {
    let values = || allowed.iter().filter_map(|name| stored.get(name));
    let len = values().fold(0usize, |len, value| {
        len.saturating_add(value.len()).saturating_add(1)
    });
    limits.check_input(len)?;
    if len == 0 {
        return Ok(None);
    }
    let mut agent = String::with_capacity(len);
    for value in values() {
        agent.push_str(value);
        agent.push(' ');
    }
    Ok(Some(agent))
}
