# Troubleshooting

Diagnose common configuration errors, header normalization surprises, oversized-input rejections, and intentional upstream exclusions.

## Requests fail with HTTP 431 from middleware

- **Symptom:** `DetectCrawler` or `BlockCrawlers` returns HTTP `431 Request Header Fields Too Large`.
- **Cause:** The request exceeded `max_input_bytes` (default `16,384` bytes across UA headers) or `max_headers` (default `256` total header values).
- **Fix:** Inspect why the client sends oversized UA headers or hundreds of headers. If your environment legitimately requires higher bounds, raise `CRAWLER_DETECT_MAX_INPUT_BYTES` or `CRAWLER_DETECT_MAX_HEADERS` and pass the container detector via `DetectCrawler::with_detector(Crawler::resolve(&app).await?)`. For analytics-only routes, use `DetectCrawler::new().on_invalid_input(InvalidInputPolicy::Allow)`.

## Application fails to boot with `ConfigError::InvalidLimit`

- **Symptom:** `CrawlerDetectServiceProvider::boot` aborts with HTTP `500` and `CRAWLER_DETECT_* must be a positive integer`.
- **Cause:** One of `CRAWLER_DETECT_MAX_INPUT_BYTES`, `CRAWLER_DETECT_MAX_HEADERS`, `CRAWLER_DETECT_MAX_PATTERNS`, `CRAWLER_DETECT_MAX_REGEX_SIZE_BYTES`, or `CRAWLER_DETECT_MAX_DFA_SIZE_BYTES` was set to `0`, a negative number, or a non-numeric string.
- **Fix:** Set a positive integer value or unset the environment variable to use the default.

## Custom pattern fails with `CrawlerDetectError::InvalidPattern`

- **Symptom:** `compile_regex` or `CrawlerDetect::builder().crawlers(...).build()` returns `InvalidPattern`.
- **Cause:** The custom pattern contains invalid regex syntax or PCRE-only features such as lookahead (`(?=...)`, `(?!...)`), lookbehind (`(?<=...)`, `(?<!...)`), or backreferences (`\1`).
- **Fix:** Rewrite the pattern using linear-time Rust `regex` syntax without lookaround. If you need a specific exclusion alongside a crawler match, put the false-positive token in `.exclusions(...)`.

## `Http-User-Agent` or `Http-From` header is ignored

- **Symptom:** Passing a header named `Http-User-Agent` or `Http-From` does not trigger crawler detection.
- **Cause:** By upstream design, only underscore-separated SAPI keys (`HTTP_USER_AGENT`, `HTTP_FROM`) have their `HTTP_` prefix stripped. Hyphenated `Http-*` headers are treated as custom non-UA headers so they cannot spoof `User-Agent` or `From`.
- **Fix:** Pass the standard HTTP header name (`User-Agent`, `From`, `Sec-CH-UA`) or the SAPI key (`HTTP_USER_AGENT`, `HTTP_FROM`).

## `Amazon CloudFront` or `YandexSearch` is not flagged as a crawler

- **Symptom:** `is_crawler("Amazon CloudFront")` or `is_crawler("... YandexSearch/24.1")` returns `false`.
- **Cause:** Both are intentional upstream rules in `jaybizzle/crawler-detect` master commit `0a5100bf` (after v1.4.3). `Amazon CloudFront` represents CDN origin fetches on behalf of real visitors, and `YandexSearch` is the consumer Yandex browser/app excluded by `Yandex(?!Search)`.
- **Fix:** No fix needed when following upstream parity. If your application specifically needs to classify them differently, supply custom patterns with `CrawlerDetect::builder()`.

## Non-UTF-8 bytes in `User-Agent` headers

- **Symptom:** Incoming HTTP requests contain invalid UTF-8 bytes in `User-Agent`.
- **Cause:** Legacy clients or probes sometimes transmit raw non-UTF-8 bytes in HTTP header values.
- **Fix:** The Laravel adapter converts header bytes with `String::from_utf8_lossy` without panicking, so ASCII crawler signatures embedded next to malformed bytes are still detected.
