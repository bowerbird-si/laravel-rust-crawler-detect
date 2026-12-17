# Migrating from PHP

Side-by-side equivalents and deliberate differences when moving from `jaybizzle/crawler-detect` master commit `0a5100bf` (after v1.4.3) and `jaybizzle/laravel-crawler-detect` v2.1.0 to Rust.

## Core API mapping

| PHP (`jaybizzle/crawler-detect`) | Rust (`laravel-rust-crawler-detect-core`) |
| --- | --- |
| `new CrawlerDetect()` | `CrawlerDetect::new()` |
| `new CrawlerDetect($headers)` | `CrawlerDetect::try_with_headers(headers)` or `CrawlerDetect::with_headers(headers)` |
| `new CrawlerDetect(null, $ua)` | `CrawlerDetect::with_user_agent(ua)` |
| `$cd->isCrawler()` | `detector.is_crawler(None)` or `detector.try_is_crawler(None)` |
| `$cd->isCrawler($ua)` | `detector.is_crawler(Some(ua))` (preserves PHP's `""`/`"0"` fallback to stored agent) or `detector.detect(ua)` (evaluates `ua` directly) |
| `$cd->getMatches()` | `detector.get_matches()` or `detection.matches()` |
| `$cd->setHttpHeaders($headers)` | `detector.try_set_http_headers(headers)` or `detector.set_http_headers(headers)` (rebuilds a header-derived user agent unless explicit) |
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

### PHP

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

### Rust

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

The parity matrix records six differences. [Parity matrix](../parity.toml)

1. **Header fallback (`crawler_detect.headers.superglobal_fallback`).** PHP reads `$_SERVER` when `setHttpHeaders(null)` or an empty array is passed. Pass request headers explicitly in Rust via `try_with_headers`, `detect_headers`, or `DetectCrawler`.
2. **Pattern syntax (`crawler_detect.compile_regex`).** `compile_regex` omits PHP's PCRE backtracking guard. Use Rust byte-regex syntax for custom patterns. Lookaround and backreferences return `InvalidPattern`. A dedicated byte scan preserves the built-in `Yandex(?!Search)` rule's precedence.
3. **Resource limits (`crawler_detect.input_bounds`).** PHP relies on `pcre.backtrack_limit`. Rust bounds input bytes, header count, custom pattern count, and regex size. Fallible methods return typed errors. Infallible `is_crawler` returns `false` and clears matches on error. [Configuration](configuration.md)
4. **Provider registration (`laravel.service_provider`).** PHP uses Composer auto-discovery and the string alias `LaravelCrawlerDetect`. In Rust, register `providers.add(CrawlerDetectServiceProvider::new())`. The typed singleton is built from `CrawlerDetectConfig` and starts without request state.
5. **Facade state (`laravel.facade`).** PHP's facade forwards calls such as `setUserAgent`, `setHttpHeaders`, `getUserAgent` and `getMatches` to its mutable singleton. In Rust, use `Crawler::detect(ua)` to read a result directly and `Crawler::resolve(&app)` to access the configured singleton.
6. **Request ownership (`laravel.request_helpers`).** PHP's `$request->crawler()` caches a mutable detector in request attributes. Rust's `request.crawler()` returns a fresh owned detector. Middleware caches immutable `Detection` results in request extensions, and `request.is_crawler_agent(ua)` leaves the request match state intact.

The Rust adapter adds `DetectCrawler` and `BlockCrawlers` for attaching classifications and enforcing a blocking policy. [Middleware guide](middleware.md)
