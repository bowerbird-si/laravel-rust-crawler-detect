# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.4.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.3
Update your dependencies in `Cargo.toml`:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-crawler-detect = "0.4"
```

If you use only `laravel-rust-crawler-detect-core`, update it to `"0.4"`. The core crate remains independent of Laravel.

## [0.3.0] - 2026-12-22

Requires `laravel-rust` 0.5 (was 0.4).

Follows `jaybizzle/crawler-detect` `dev-master` (commit
`0a5100bf`, unreleased after v1.4.3) and `jaybizzle/laravel-crawler-detect` v2.1.0.

### Changed

- **Breaking:** Follows `jaybizzle/crawler-detect` master commit `0a5100bf` (after v1.4.3) with
  1,741 upstream crawler patterns (was 1,489), 72 exclusions (was 53), and updated AI-agent,
  security-scanner, monitor, feed-reader, and false-positive rules. Detection output changes for
  added and removed patterns.
- **Breaking:** Exclusions are replaced with a single space together with surrounding whitespace
  instead of removed (upstream #666), so stripping cannot join neighbouring tokens into a match or
  move a token to an anchor at the start of the string. A blank result after PHP trim returns false.
- **Breaking:** `CrawlerDetect::set_http_headers` rebuilds a user agent derived from headers unless
  an explicit user agent was set through the constructor or `set_user_agent(Some(..))` (upstream
  #678). Calling `set_user_agent(None)` makes the user agent follow headers again.
- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- Parity cases for exclusion spacing, explicit user-agent preservation across header replacement,
  and new AI-agent, scanner, monitor, and false-positive patterns (122 fixture cases total).
- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Migration from 0.2

If you replaced headers and expected the old user agent to remain, either let the detector follow
the new headers or make the fixed agent explicit.

Before:

```rust
let mut detector = CrawlerDetect::with_headers([("User-Agent", "Googlebot/2.1")]);
detector.set_http_headers([("User-Agent", "Mozilla/5.0 Firefox/130.0")]);
assert_eq!(detector.get_user_agent(), Some("Googlebot/2.1 "));
```

After:

```rust
let mut detector = CrawlerDetect::with_headers([("User-Agent", "Googlebot/2.1")]);
detector.set_user_agent(Some("Googlebot/2.1"));
detector.set_http_headers([("User-Agent", "Mozilla/5.0 Firefox/130.0")]);
assert_eq!(detector.get_user_agent(), Some("Googlebot/2.1"));
```

Custom exclusions at the start of a user agent now leave a leading space, so anchored custom
crawler patterns such as `^indexer` no longer match a token that only appeared after the exclusion.

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-crawler-detect = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-crawler-detect = "0.3"
```

If you use only `laravel-rust-crawler-detect-core`, update it to `"0.3"`. The core crate remains independent of Laravel.

## [0.2.0] - 2026-12-17

Requires `laravel-rust` 0.4 (was 0.3).

### Changed

- **Breaking:** requires `laravel-rust` 0.4 (was 0.3).

### Migration from 0.1

Update both dependencies if you use the Laravel adapter.

Before:

```toml
[dependencies]
laravel-rust = "0.3"
laravel-rust-crawler-detect = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-crawler-detect = "0.2"
```

If you use only `laravel-rust-crawler-detect-core`, update it to `"0.2"`. The core crate remains independent of Laravel.

## [0.1.0] - 2026-12-15

Requires `laravel-rust` 0.3 and Rust 1.99+. Follows `jaybizzle/crawler-detect` v1.4.3 and
`jaybizzle/laravel-crawler-detect` v2.1.0.

### Added

- Framework-free `laravel-rust-crawler-detect-core` crate:
  - Stateful (`CrawlerDetect`) and stateless (`detect`, `detect_headers`) crawler detection with
    1,489 upstream crawler patterns, 53 exclusions, and 11 canonical HTTP headers generated from
    `jaybizzle/crawler-detect` v1.4.3 via `scripts/sync_upstream_data.py`.
  - Byte-exact PHP PCRE matching semantics via `regex::bytes::Regex` (ASCII case folding, ASCII
    digits, PHP 6-character trim, PHP `"0"` fallback) plus a linear ASCII scan for
    `Yandex(?!Search)` preserving leftmost-first precedence.
  - Configurable `Limits` (`max_input_bytes`, `max_headers`, `max_patterns`, `max_regex_size_bytes`,
    `max_dfa_size_bytes`), zero-copy `IntoHeaderValues` length checks, and typed `#[non_exhaustive]`
    errors (`CrawlerDetectError`).
- Laravel for Rust `0.3` adapter crate (`laravel-rust-crawler-detect`):
  - `CrawlerDetectConfig` (`CRAWLER_DETECT_*` environment variables) and
    `CrawlerDetectServiceProvider` with boot validation and container singleton registration.
  - `Crawler` facade, sealed `CrawlerRequestExt` trait, and request helpers (`is_crawler`,
    `is_crawler_agent`, `crawler_detection`, `detect_request`) with deterministic HTTP-over-SAPI
    header collision precedence.
  - `DetectCrawler` and `BlockCrawlers` middleware with fail-closed `InvalidInputPolicy`
    (HTTP 431 default) and independent request-header evaluation in `BlockCrawlers`.
- PHP 8.5.12 parity oracle (`conformance/`, 103 fixture cases), four libFuzzer targets (`fuzz/`),
  threat model (`design/threat-model.md`), and user documentation (`docs/`).
