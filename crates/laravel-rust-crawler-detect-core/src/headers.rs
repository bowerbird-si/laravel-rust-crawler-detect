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

mod sealed {
    pub trait Sealed {}
}

/// A scalar or list of header values, as accepted by PHP's `normaliseHeaderValue`.
///
/// The detector measures the value before allocating or joining it.
///
/// ```
/// use laravel_rust_crawler_detect_core::IntoHeaderValues;
///
/// assert_eq!(["é", "bot"].as_slice().flattened_len(), 7);
/// ```
pub trait IntoHeaderValues: sealed::Sealed + Into<HeaderValues> {
    /// Returns the byte length after joining the values with `", "`.
    fn flattened_len(&self) -> usize;

    /// Returns the scalar or joins the values with `", "`.
    fn into_flattened(self) -> String;
}

fn joined_len<T: AsRef<str>>(values: &[T]) -> usize {
    let separators = values.len().saturating_sub(1).saturating_mul(2);
    values
        .iter()
        .fold(separators, |len, value| len.saturating_add(value.as_ref().len()))
}

macro_rules! scalar_values {
    ($($ty:ty => $flatten:expr),+ $(,)?) => {$(
        impl sealed::Sealed for $ty {}

        impl IntoHeaderValues for $ty {
            fn flattened_len(&self) -> usize {
                self.len()
            }

            fn into_flattened(self) -> String {
                ($flatten)(self)
            }
        }
    )+};
}

scalar_values! {
    &str => str::to_owned,
    String => std::convert::identity,
    &String => String::clone,
    Cow<'_, str> => Cow::into_owned,
}

macro_rules! list_values {
    ($($ty:ty),+ $(,)?) => {$(
        impl sealed::Sealed for $ty {}

        impl IntoHeaderValues for $ty {
            fn flattened_len(&self) -> usize {
                joined_len(self.as_ref())
            }

            fn into_flattened(self) -> String {
                self.join(", ")
            }
        }
    )+};
}

list_values!(&[&str], &[String], Vec<String>);

impl From<&String> for HeaderValues {
    fn from(value: &String) -> Self {
        value.as_str().into()
    }
}

impl From<&HeaderValues> for HeaderValues {
    fn from(value: &HeaderValues) -> Self {
        value.clone()
    }
}

impl sealed::Sealed for HeaderValues {}
impl sealed::Sealed for &HeaderValues {}

impl IntoHeaderValues for HeaderValues {
    fn flattened_len(&self) -> usize {
        (&self).flattened_len()
    }

    fn into_flattened(self) -> String {
        match self.0 {
            Values::Single(value) => value,
            Values::Multiple(values) => values.into_flattened(),
        }
    }
}

impl IntoHeaderValues for &HeaderValues {
    fn flattened_len(&self) -> usize {
        match &self.0 {
            Values::Single(value) => value.len(),
            Values::Multiple(values) => values.flattened_len(),
        }
    }

    fn into_flattened(self) -> String {
        match &self.0 {
            Values::Single(value) => value.clone(),
            Values::Multiple(values) => values.as_slice().into_flattened(),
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

pub(crate) fn collect_headers<K: AsRef<str>, V: IntoHeaderValues>(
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
            limits.check_input(value.flattened_len())?;
            stored.insert(canonical.clone(), value.into_flattened());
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
