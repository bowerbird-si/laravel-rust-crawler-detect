# Security

Understand the trust boundaries, resource bounds, and middleware rejection defaults for crawler detection on untrusted HTTP headers.

The security policy explains how to report a vulnerability privately. [Security policy](../SECURITY.md)

## Crawler detection is a heuristic

Clients control the contents of `User-Agent`, `From`, `Sec-CH-UA`, and proxy headers. Any client can claim to be Googlebot or disguise a scraper as a browser. Use authentication and authorization for privileged access. To verify a search crawler's identity, check the client IP against the operator's published ranges or use forward-confirmed reverse DNS.

## Regex costs and resource limits

The crawler matcher uses Rust byte regexes with a linear ASCII scan for the built-in Yandex rule. A single regex search takes at most `O(m * n)` time for a compiled expression of size `m` and an input of `n` bytes. Exclusion replacement uses repeated searches via `replace_all`. The 72 built-in exclusions run on bounded input. Custom exclusions with overlapping wildcards can take `O(m * n^2)` time within that same limit. [Regex time complexity](https://docs.rs/regex/1/regex/bytes/struct.Regex.html#method.replace_all)

`Limits` caps the user agent at 16,384 bytes and the header count at 256 entries by default. Regex source and approximate compiled size are capped at 2 MiB per expression. Each custom list can contain up to 2,048 patterns. The separate DFA limit controls the approximate capacity of the lazy cache.

Use `CrawlerDetect::builder()` for trusted startup configuration. Pass untrusted request headers to `try_with_headers` or `detect_headers`. Unrelated headers count toward the entry limit and are skipped without copying their values. Use the fallible APIs to handle oversized input explicitly.

## Middleware input policy

`DetectCrawler` and `BlockCrawlers` return HTTP 431 for oversized or flooded headers by default. `BlockCrawlers` always evaluates the current request headers with its own detector and input policy rather than trusting an earlier extension, so intervening header mutations, replaced extensions, an upstream `Allow` fallback, or a looser detector cannot bypass blocking. [Middleware guide](middleware.md)

## Fuzzing

Four libFuzzer targets cover user-agent strings, generic header lists, custom pattern compilation, and real Laravel requests with raw HTTP header values. The seeds include repeated headers, malformed UTF-8 bytes, canonical-name collisions, and exact and exceeded length limits. [Threat model](../design/threat-model.md)
