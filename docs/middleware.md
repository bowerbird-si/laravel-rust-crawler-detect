# Middleware and helpers

Attach `DetectCrawler` or `BlockCrawlers` middleware to routes, read cached results from request extensions, and use request helpers or the `Crawler` facade in handlers.

## How headers are inspected

Both the middleware and request helpers inspect the 11 canonical headers defined by `jaybizzle/crawler-detect` in priority order:

1. `User-Agent` (`HTTP_USER_AGENT`)
2. `X-OperaMini-Phone-UA` (`HTTP_X_OPERAMINI_PHONE_UA`)
3. `X-Device-User-Agent` (`HTTP_X_DEVICE_USER_AGENT`)
4. `X-Original-User-Agent` (`HTTP_X_ORIGINAL_USER_AGENT`)
5. `X-Skyfire-Phone` (`HTTP_X_SKYFIRE_PHONE`)
6. `X-Bolt-Phone-UA` (`HTTP_X_BOLT_PHONE_UA`)
7. `Device-Stock-UA` (`HTTP_DEVICE_STOCK_UA`)
8. `X-UCBrowser-Device-UA` (`HTTP_X_UCBROWSER_DEVICE_UA`)
9. `From` (`HTTP_FROM`)
10. `X-Scanner` (`HTTP_X_SCANNER`)
11. `Sec-CH-UA` (`HTTP_SEC_CH_UA`)

Checking all 11 headers catches crawlers that send a normal browser `User-Agent` while identifying themselves in `From` or `Sec-CH-UA`. Repeated values for the same header are joined with `", "`. If an ordinary HTTP name and a SAPI alias both normalize to the same name, the ordinary name wins. All recognized header values still count toward the adapter input budget.

## `DetectCrawler` middleware

`DetectCrawler` runs detection once per request and stores an immutable `Detection` value in the request extensions. Downstream handlers borrow it without re-running regex matching:

```rust
use laravel::{http::Request, routing::Router};
use laravel_rust_crawler_detect::{CrawlerRequestExt, DetectCrawler};

pub fn routes(router: &mut Router) {
    router
        .get("/articles", |request: Request| async move {
            match request.crawler_detection() {
                Some(detection) if detection.is_crawler() => {
                    format!("crawler: {}", detection.matches().unwrap_or("unknown"))
                }
                _ => "browser".to_owned(),
            }
        })
        .middleware(DetectCrawler::new());
}
```

## `BlockCrawlers` middleware

`BlockCrawlers` rejects detected crawlers with HTTP `403 Forbidden` by default. You can customize the status code and plain-text body:

```rust
use laravel::{http::StatusCode, routing::Router};
use laravel_rust_crawler_detect::BlockCrawlers;

pub fn routes(router: &mut Router) {
    router
        .post("/search", || async { "results" })
        .middleware(
            BlockCrawlers::new()
                .with_status(StatusCode::TOO_MANY_REQUESTS)
                .with_body("Automated crawlers are rate limited"),
        );
}
```

`BlockCrawlers` reuses a successful middleware result from the same detector instance. The two default middleware constructors share a detector. To share a custom detector, pass clones of the same `Arc<CrawlerDetect>` to both. A different detector or an `Allow` fallback causes `BlockCrawlers` to evaluate the request with its own limits and input policy.

## Handling oversized or flooded headers

Both middleware types default to `InvalidInputPolicy::Reject(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE)` (HTTP `431`) when a request exceeds `max_input_bytes` or `max_headers`.

For analytics-only routes that must never reject traffic, switch `DetectCrawler` to `InvalidInputPolicy::Allow`:

```rust
use laravel_rust_crawler_detect::{DetectCrawler, InvalidInputPolicy};

let middleware = DetectCrawler::new().on_invalid_input(InvalidInputPolicy::Allow);
```

`Allow` attaches an empty `Detection` when evaluation fails. A later `BlockCrawlers` still applies its own policy and rejects oversized headers with HTTP 431 by default.

## Request helpers and `Crawler` facade

- `request.is_crawler()` / `is_crawler(&request)`: returns the middleware's cached decision when present, or evaluates request headers on demand.
- `request.is_crawler_agent(ua)`: checks an explicit user-agent string without modifying the request's cached result. An empty string or `"0"` uses the request classification.
- `request.crawler_matches()`: returns the matched signature (`Option<String>`).
- `request.crawler()`: builds an owned `CrawlerDetect` initialized from the request headers.
- `Crawler::is_crawler(ua)`, `Crawler::try_is_crawler(ua)`, `Crawler::detect(ua)`, `Crawler::detect_request(&request)`, and `Crawler::resolve(&app)`: facade helpers matching PHP's `Crawler` alias.
