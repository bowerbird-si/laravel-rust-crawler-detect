# Migrating from PHP

Side-by-side equivalents and deliberate differences when moving from `jaybizzle/crawler-detect` v1.4.3 and `jaybizzle/laravel-crawler-detect` v2.1.0 to Rust.

## Core API mapping

| PHP (`jaybizzle/crawler-detect`) | Rust (`laravel-rust-crawler-detect-core`) |
| --- | --- |
| `new CrawlerDetect()` | `CrawlerDetect::new()` |
| `new CrawlerDetect($headers)` | `CrawlerDetect::try_with_headers(headers)` or `CrawlerDetect::with_headers(headers)` |
| `new CrawlerDetect(null, $ua)` | `CrawlerDetect::with_user_agent(ua)` |
| `$cd->isCrawler()` | `detector.is_crawler(None)` or `detector.try_is_crawler(None)` |
| `$cd->isCrawler($ua)` | `detector.is_crawler(Some(ua))` or `detector.detect(ua)` |
| `$cd->getMatches()` | `detector.get_matches()` or `detection.matches()` |
| `$cd->setHttpHeaders($headers)` | `detector.try_set_http_headers(headers)` or `detector.set_http_headers(headers)` |
| `$cd->getUaHttpHeaders()` | `detector.get_ua_http_headers()` or `default_ua_http_headers()` |
| `$cd->setUserAgent($ua)` | `detector.try_set_user_agent(Some(ua))` / `detector.set_user_agent(None)` |
| `$cd->getUserAgent()` | `detector.get_user_agent()` |
| `$cd->compileRegex($patterns)` | `compile_regex(&patterns)` |

## Laravel wrapper mapping

| PHP (`jaybizzle/laravel-crawler-detect`) | Rust (`laravel-rust-crawler-detect`) |
| --- | --- |
| `LaravelCrawlerDetectServiceProvider` | `CrawlerDetectServiceProvider::new()` |
| `Crawler::isCrawler($ua)` | `Crawler::is_crawler(ua)` or `Crawler::try_is_crawler(ua)` |
| `Crawler::isCrawler()` | `Crawler::is_crawler_request(&request)` or `request.is_crawler()` |
| `Crawler::getMatches()` | `Crawler::detect(ua)?.matches()` or `request.crawler_matches()` |
| `$request->isCrawler()` | `request.is_crawler()` (`CrawlerRequestExt`) |
| `$request->isCrawler($ua)` | `request.is_crawler_agent(ua)` |
| `$request->crawler()` | `request.crawler()?` (returns owned `CrawlerDetect`) |
| Container `CrawlerDetect::class` | `Crawler::resolve(&app).await?` |

## Before and after

PHP:

```php
use Crawler;
use Illuminate\Http\Request;

public function index(Request $request)
{
    if ($request->isCrawler()) {
        return $request->crawler()->getMatches();
    }

    return Crawler::isCrawler($customUa) ? 'bot' : 'human';
}
```

Rust:

```rust
use laravel::http::Request;
use laravel_rust_crawler_detect::{Crawler, CrawlerRequestExt};

pub async fn index(request: Request, custom_ua: &str) -> String {
    if request.is_crawler() {
        return request.crawler_matches().unwrap_or_default();
    }

    if Crawler::is_crawler(custom_ua) {
        "bot".to_owned()
    } else {
        "human".to_owned()
    }
}
```

## Deliberate differences from PHP

These rows are recorded as `diverged` in [`parity.toml`](../parity.toml):

1. **No `$_SERVER` superglobal fallback (`crawler_detect.headers.superglobal_fallback`):** PHP reads `$_SERVER` when `setHttpHeaders(null)` or an empty array is passed. Rust has no global request superglobal, so empty headers leave the detector with no headers. Pass request headers explicitly via `try_with_headers`, `detect_headers`, or `DetectCrawler`.
2. **Linear-time regex syntax (`crawler_detect.compile_regex`):** Rust's `regex` crate does not support PCRE lookaround (`(?=...)`, `(?!...)`, `(?<=...)`, `(?<!...)`) or backreferences. The built-in `Yandex(?!Search)` entry is implemented with an exact linear-time scan that preserves upstream precedence, so built-in detection matches PHP across all 172,585 upstream test user agents. For custom pattern lists, `compile_regex` omits PHP's `(?<![a-z0-9\-_])` backtracking guard and returns `CrawlerDetectError::InvalidPattern` on unsupported PCRE syntax.
3. **Explicit resource bounds (`crawler_detect.input_bounds`):** PHP relies on `pcre.backtrack_limit` and has no user-agent length cap. Rust enforces `Limits` (`16,384` bytes input cap, `256` max headers, `2 MiB` compiled regex size by default). Fallible methods return typed errors; infallible `is_crawler` returns `false` and clears `matches`.

## Request ownership note

In PHP, `$request->crawler()` caches a mutable `CrawlerDetect` instance inside the Symfony request attributes bag. In Rust, `request.crawler()` returns a fresh owned `CrawlerDetect` so callers cannot mutate shared state, while `DetectCrawler` and `BlockCrawlers` cache the immutable `Detection` result in request extensions.
