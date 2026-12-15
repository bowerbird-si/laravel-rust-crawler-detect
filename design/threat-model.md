# Threat model

`laravel-rust-crawler-detect` classifies incoming HTTP requests as crawlers or browsers using
`User-Agent` and related HTTP headers (`From`, `Sec-CH-UA`, and proxy/device headers). All of these
headers are attacker-controlled, untrusted input.

## Assets and security goals

1. **Availability (CPU and memory):** Evaluating untrusted `User-Agent` and header inputs must
   complete in bounded linear time and bounded memory, with no catastrophic regex backtracking,
   no panics on arbitrary byte/UTF-8 sequences, and no unbounded allocation.
2. **Header isolation and spoofing boundaries:** Only canonical user-agent headers (and `HTTP_*`
   SAPI equivalents) may influence classification. Non-header server variables (`REQUEST_URI`,
   `QUERY_STRING`) and hyphenated headers prefixed with `Http-` (`Http-User-Agent`, `Http-From`)
   must never be mistaken for SAPI keys.
3. **Explicit failure semantics for oversized inputs:** Callers using crawler detection for
   enforcement (such as rate limiting or blocking) must be able to observe oversized inputs rather
   than silently allowing bypasses.

## Trust boundaries

- **Untrusted input:** Raw `User-Agent` strings, `From`, `Sec-CH-UA`, mobile-proxy `X-*` headers,
  arbitrary HTTP header maps, and custom regex pattern lists supplied at runtime.
- **Trusted data:** The compiled built-in crawler, exclusion, and header lists generated at build
  review time from `jaybizzle/crawler-detect` v1.4.3 via `scripts/sync_upstream_data.py`.
- **Non-goal (header authenticity):** User-Agent and `From` headers are trivially spoofable by any
  HTTP client. Crawler detection is a heuristic signal, never an authentication or authorization
  mechanism. Applications must never grant privileges or bypass access controls solely because a
  request claims to be a known crawler (for example Googlebot); verify crawler identity via reverse
  DNS or published IP ranges when needed.

## Threats and mitigations

### T1: Regular expression denial of service (ReDoS)

- **Threat:** Crafted `User-Agent` values (such as thousands of repeated token characters before a
  non-matching suffix) trigger quadratic or exponential backtracking in PCRE-style engines.
- **Mitigation:**
  - `laravel-rust-crawler-detect-core` uses Rust's `regex` crate (finite-automaton / PikeVM), which
    guarantees `O(n * m)` linear-time matching with zero backtracking.
  - The single upstream lookahead pattern (`Yandex(?!Search)`) is evaluated by a dedicated linear
    ASCII byte scan rather than introducing a backtracking regex engine.
  - Compiled regex sizes are bounded with explicit `size_limit` and `dfa_size_limit` caps in
    `RegexBuilder`, both for the built-in singleton and for caller-supplied custom pattern sets.

### T2: Memory and CPU exhaustion via oversized headers or header flooding

- **Threat:** An attacker sends multi-megabyte `User-Agent` values or thousands of irrelevant HTTP
  headers to exhaust CPU or heap memory during header normalization, exclusion stripping, or
  regex matching.
- **Mitigation:**
  - `Limits` enforces explicit defaults:
    - `max_input_bytes`: `16_384` bytes (16 KiB) for evaluated user-agent strings and combined header
      strings (large enough for real browsers and upstream's 8,003-byte catch-all test).
    - `max_headers`: `256` total header entries inspected by `set_http_headers` /
      `try_set_http_headers`.
    - `max_regex_size_bytes`: bounded compiled NFA/DFA size for custom pattern lists.
  - Only the 11 known user-agent headers are retained in memory; unrelated `HTTP_*` headers are
    discarded without allocation.
  - Fallible APIs (`try_is_crawler`, `try_set_http_headers`, `try_detect`) return typed
    `CrawlerDetectError::InputTooLong` and `CrawlerDetectError::TooManyHeaders` errors.
  - The PHP-compatible infallible `is_crawler` method rejects oversized inputs without running the
    regex, clearing `matches` and returning `false`. Middleware (`DetectCrawler` / `BlockCrawlers`)
    uses the fallible path so oversized headers can fail closed (for example HTTP `431` or `400`).

### T3: Header confusion and non-header variable injection

- **Threat:** Passing a CGI/SAPI-style map containing `REQUEST_URI=/?utm_source=bingbot` or an
  HTTP header named `Http-User-Agent: Googlebot` causes false crawler classification or spoofing.
- **Mitigation:**
  - Header normalization strips `HTTP_` only before folding hyphens (`-`) to underscores (`_`),
    matching upstream `normaliseHeaderName()`. `Http-User-Agent` normalizes to `HTTP_USER_AGENT`
    with an underscore only after stripping fails, becoming `HTTP_HTTP_USER_AGENT` and ignored.
  - Non-header SAPI variables without an `HTTP_` prefix that are not in the 11-entry UA header
    allowlist are ignored.

### T4: Cross-request state leakage

- **Threat:** Mutating a shared singleton `CrawlerDetect` instance across concurrent requests leaks
  one request's `User-Agent` or `getMatches()` result into another request.
- **Mitigation:**
  - Compiled regexes are immutable and shared via `std::sync::LazyLock` / `Arc`.
  - Per-request Laravel integration (`DetectCrawler` middleware, `CrawlerRequestExt`, and
    `Crawler::from_request`) evaluates each request independently and attaches an immutable
    `CrawlerDetection` value to the request's extensions, never sharing mutable match state across
    requests.

### T5: Unsafe code or panics on malformed UTF-8 / control characters

- **Threat:** Malformed header bytes, embedded NULs, multi-byte UTF-8 boundaries, or invalid custom
  patterns trigger panics or memory corruption.
- **Mitigation:**
  - `#![forbid(unsafe_code)]`, `clippy::unwrap_used = "deny"`, and `clippy::expect_used = "deny"`
    across all library crates.
  - Non-UTF-8 `http::HeaderValue` bytes in the Laravel adapter are handled explicitly without
    panicking (ignoring or converting invalid bytes safely / returning a typed error in strict
    mode).
  - Fuzz targets under `fuzz/` exercise `is_crawler`, `try_is_crawler`, header normalization, and
    custom pattern compilation against arbitrary byte inputs.
