# Security

Understand the trust boundaries, resource bounds, middleware fail-closed defaults, and non-goals of crawler detection on untrusted HTTP headers.

To report a vulnerability privately, see the [security policy](../SECURITY.md). The full threat analysis lives in [design/threat-model.md](../design/threat-model.md).

## Crawler detection is not authentication

`User-Agent`, `From`, `Sec-CH-UA`, and proxy headers are attacker-controlled text. Any client can claim to be `Googlebot` or disguise a scraper as a desktop browser.

- Never grant privileged access, bypass paywalls, or skip authentication based solely on `is_crawler()`.
- When verifying a specific search engine crawler (such as Googlebot or Bingbot), verify the client IP via forward-confirmed reverse DNS or the crawler operator's published IP ranges.

## Linear-time matching and bounded resource usage

All built-in and custom pattern evaluation runs on Rust's finite-automaton `regex` engine, which guarantees linear-time execution with zero backtracking:

- The built-in `Yandex(?!Search)` rule is evaluated by a dedicated linear ASCII byte scan instead of a backtracking regex engine.
- `Limits` caps input size (`16,384` bytes by default), inspected header count (`256` entries by default), and compiled regex NFA/DFA size (`2 MiB` per expression by default).
- Only the 11 canonical UA headers are stored; unrelated headers such as large `Cookie` values are skipped without allocating or triggering `InputTooLong` (while still counting toward `max_headers`).
- All library crates enforce `#![forbid(unsafe_code)]`, `clippy::unwrap_used = "deny"`, and `clippy::expect_used = "deny"`.

## Middleware fail-closed guidance

- `DetectCrawler` and `BlockCrawlers` both default to `InvalidInputPolicy::Reject(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE)` (HTTP `431`), so oversized or flooded headers cannot bypass bot blocking.
- Do **not** mount `DetectCrawler::new().on_invalid_input(InvalidInputPolicy::Allow)` in front of `BlockCrawlers`. `BlockCrawlers` reuses any `Detection` extension already attached by `DetectCrawler`, so `Allow` would let oversized headers pass through as non-crawlers.
- Use `try_is_crawler`, `detect`, or `detect_headers` (rather than infallible `is_crawler`) whenever your application enforces access or rate limits, so `CrawlerDetectError::InputTooLong` and `CrawlerDetectError::TooManyHeaders` are handled explicitly.

## Fuzzing

Three libFuzzer targets under `fuzz/` exercise untrusted user-agent strings, arbitrary header maps, and custom pattern lists with committed seed corpora.
