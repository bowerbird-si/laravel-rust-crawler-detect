# Configuration

Configure byte length caps, header count limits, regex compilation budgets, and custom crawler or exclusion pattern lists through environment variables or Rust builders.

## Environment variables

`CrawlerDetectServiceProvider` discovers `CrawlerDetectConfig` from five optional positive integer environment variables.

| Environment variable | Default | Meaning |
| --- | ---: | --- |
| `CRAWLER_DETECT_MAX_INPUT_BYTES` | `16384` | Maximum byte length of a single user-agent string or combined UA header value |
| `CRAWLER_DETECT_MAX_HEADERS` | `256` | Maximum number of header entries inspected per request |
| `CRAWLER_DETECT_MAX_PATTERNS` | `2048` | Maximum patterns per custom crawler or exclusion list |
| `CRAWLER_DETECT_MAX_REGEX_SIZE_BYTES` | `2097152` | Source byte limit and approximate compiled size limit per regex expression (2 MiB) |
| `CRAWLER_DETECT_MAX_DFA_SIZE_BYTES` | `2097152` | Approximate lazy DFA cache budget in bytes per regex expression (2 MiB) |

Unset and empty values use the defaults. Zero, negative, and non-numeric values fail application boot with `ConfigError::InvalidLimit`. The DFA limit controls the lazy cache. A small budget can cause the engine to fall back to another matching strategy without a compilation error.

## Passing configured limits to middleware

The static `Crawler` facade and `DetectCrawler::new()` use `Limits::default()`. To apply limits loaded from `CrawlerDetectConfig`, resolve the container singleton and pass it to the middleware:

```rust
use laravel::container::Container;
use laravel_rust_crawler_detect::{BlockCrawlers, Crawler, DetectCrawler};

async fn build_middleware(app: &Container) -> laravel::Result<(DetectCrawler, BlockCrawlers)> {
    let detector = Crawler::resolve(app).await?;
    Ok((
        DetectCrawler::with_detector(detector.clone()),
        BlockCrawlers::with_detector(detector),
    ))
}
```

## Programmatic limits and custom patterns

Use `Limits` and `CrawlerDetect::builder()` for trusted startup configuration, including custom patterns and header allowlists. Pass untrusted request headers to `try_with_headers` or `detect_headers`. The builder checks pattern count and source size at `build()`.

```rust
use laravel_rust_crawler_detect_core::{CrawlerDetect, CrawlerDetectError, Limits};

fn custom_detector() -> Result<CrawlerDetect, CrawlerDetectError> {
    let limits = Limits::default()
        .with_max_input_bytes(4_096)
        .with_max_headers(64);

    CrawlerDetect::builder()
        .limits(limits)
        .crawlers(["^internal-indexer", r"monitor/\d+"])
        .exclusions(["health-check-noise"])
        .ua_http_headers(["User-Agent", "X-Client-Agent"])
        .build()
}
```

Custom patterns use Rust byte-regex syntax with ASCII case folding and ASCII `\d` by default. A dot consumes one byte in this mode. Exclusions replace each match and its surrounding whitespace with one space, like PHP's `isCrawler`, so a leading exclusion leaves a space before the next token. Replacement uses repeated regex searches, which may take quadratic time in the bounded input length for patterns with overlapping wildcards. [Security guide](security.md#regex-costs-and-resource-limits) PCRE lookaround (`(?=...)`, `(?!...)`, `(?<=...)`, `(?<!...)`) and backreferences are rejected with `CrawlerDetectError::InvalidPattern`.

## Error reference

| Error | Variant | Trigger |
| --- | --- | --- |
| `ConfigError` | `InvalidLimit(&'static str)` | An environment variable or configured limit is zero or not a valid positive integer |
| `CrawlerDetectError` | `InputTooLong { len, max }` | User-agent string or combined UA headers exceed `max_input_bytes` |
| `CrawlerDetectError` | `TooManyHeaders { count, max }` | Header map contains more entries than `max_headers` |
| `CrawlerDetectError` | `TooManyPatterns { count, max }` | A custom list contains more than `max_patterns` entries |
| `CrawlerDetectError` | `InvalidPattern { pattern, message }` | A custom pattern uses invalid syntax or unsupported PCRE lookaround/backreferences |
| `CrawlerDetectError` | `RegexLimitExceeded { message }` | The source or approximate compiled size exceeds `max_regex_size_bytes` |
