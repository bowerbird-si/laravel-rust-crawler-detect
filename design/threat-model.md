# Threat model

`laravel-rust-crawler-detect` classifies HTTP requests using `User-Agent` and related headers.
Treat the header names and values as untrusted. Use `CrawlerDetectBuilder` for trusted startup
configuration, including crawler and exclusion patterns. The built-in lists are generated from
pinned `jaybizzle/crawler-detect` dev-master (0a5100bf) data and checked by `scripts/sync_upstream_data.py`.

Classification is a heuristic. Clients can spoof crawler headers. Use verified identity for
authorization and crawler-specific privileges.

## Resource exhaustion

The Rust `regex` engine evaluates a single search in at most `O(m * n)` time, where `m` is the
compiled regex size and `n` is the input length in bytes. Built-in Yandex lookahead uses a
linear ASCII byte scan. The 72 built-in exclusions safely run on bounded input. Exclusion
replacement uses `replace_all`, which may run repeated searches. Custom exclusions with overlapping
wildcards can reach `O(m * n^2)` time within `max_input_bytes`. [Regex time complexity](https://docs.rs/regex/1/regex/bytes/struct.Regex.html#method.replace_all)

| Limit | Default | Applies to |
| --- | ---: | --- |
| `max_input_bytes` | 16,384 bytes | User agents, flattened header values, and the combined input |
| `max_headers` | 256 entries | All inspected entries, including unrelated headers |
| `max_patterns` | 2,048 entries | Each custom crawler or exclusion list |
| `max_regex_size_bytes` | 2 MiB | Pattern source and approximate compiled size per expression |
| `max_dfa_size_bytes` | 2 MiB | Approximate capacity of the lazy DFA cache per expression |

Use `try_with_headers` or `detect_headers` for untrusted per-request headers. Core checks borrowed
value lengths before allocating, including separators used to flatten repeated values. The
adapter checks header count and byte lengths before copying values. `try_is_crawler`, `detect`,
`detect_headers` and `try_set_http_headers` report oversize inputs through typed errors.
Infallible `is_crawler` clears the match and returns `false` on error.

## Header confusion

Header normalization recognizes a SAPI key by the original `HTTP_` prefix, before folding
hyphens to underscores. `Http-User-Agent` therefore becomes `HTTP_HTTP_USER_AGENT` and is
ignored. Unrelated names such as `REQUEST_URI` are skipped. The Laravel adapter visits SAPI
aliases first so canonical HTTP names take precedence if both are present.

## State isolation and middleware composition

The detector shares compiled regexes through `LazyLock` and `Arc`. Request helpers return
owned detectors or immutable results. `DetectCrawler` stores an immutable `Detection` in the
request extensions for downstream handlers. `BlockCrawlers` always evaluates the current request
headers with its own detector and input policy and updates the `Detection` extension, so
intervening header mutations, replaced extensions, an earlier `Allow` fallback, or a looser
detector cannot bypass blocking. Both middleware types reject invalid input with HTTP 431 by default.

## Malformed input

The Laravel adapter converts malformed UTF-8 header bytes to replacement characters and
accounts for the converted length in its input budget. Core matches the resulting bytes
to preserve PHP's default byte-oriented PCRE semantics. A regex can match part of a UTF-8
sequence, so the public match is converted lossily to UTF-8. Library crates forbid unsafe
code and deny `unwrap` and `expect` via Clippy. Fuzz targets cover header normalization, raw
Laravel requests, user-agent evaluation, and custom crawler and exclusion compilation.
