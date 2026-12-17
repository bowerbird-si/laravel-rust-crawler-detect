# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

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
