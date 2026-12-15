# Cookbook

End-to-end recipes for skipping analytics on crawler traffic, blocking bots on expensive endpoints, running framework-free detection, and verifying upstream signature updates.

## Skip analytics recording for crawlers

**Goal:** Run crawler detection once in middleware so handlers and telemetry code skip recording page views for search engines and monitors without rejecting oversized requests.

**Setup:** Register `CrawlerDetectServiceProvider` and attach `DetectCrawler` with `InvalidInputPolicy::Allow` on your public content routes.

```rust
use laravel::{Application, http::Request};
use laravel_rust_crawler_detect::{
    CrawlerDetectServiceProvider, CrawlerRequestExt, DetectCrawler, InvalidInputPolicy,
};

pub fn build_app() -> Application {
    Application::configure()
        .with_providers(|providers| {
            providers.add(CrawlerDetectServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.routes(|router| {
                router
                    .get("/posts", |request: Request| async move {
                        if let Some(detection) = request.crawler_detection() {
                            if detection.is_crawler() {
                                return format!(
                                    "rendered for crawler ({})",
                                    detection.matches().unwrap_or("bot")
                                );
                            }
                        }
                        "rendered and recorded page view".to_owned()
                    })
                    .middleware(DetectCrawler::new().on_invalid_input(InvalidInputPolicy::Allow));
            });
        })
        .create()
}
```

**How it works and pitfalls:** `DetectCrawler` evaluates the request headers once and attaches `Detection` to request extensions. Because `InvalidInputPolicy::Allow` converts oversized headers into a non-crawler `Detection`, never attach it upstream of `BlockCrawlers`.

## Block crawlers on an expensive search route

**Goal:** Reject bots with HTTP `403` and reject oversized or flooded headers fail-closed with HTTP `431` before an expensive query runs.

**Setup:** Apply `BlockCrawlers` directly to the route (using the container singleton if you configured custom `CRAWLER_DETECT_*` environment limits).

```rust
use laravel::{http::StatusCode, routing::Router};
use laravel_rust_crawler_detect::BlockCrawlers;

pub fn register_search_routes(router: &mut Router) {
    router
        .get("/expensive-search", || async { "search results" })
        .middleware(
            BlockCrawlers::new()
                .with_status(StatusCode::FORBIDDEN)
                .with_body("Crawlers are not permitted on this endpoint"),
        );
}
```

**How it works and pitfalls:** `BlockCrawlers` inspects `User-Agent`, `From`, `Sec-CH-UA`, and mobile-proxy headers, so bots sending a browser `User-Agent` with `From: googlebot(at)example.test` or `Sec-CH-UA: "HeadlessChrome"` are still caught. Remember that HTTP headers are client-supplied; pair blocking with rate limiting for adversarial scrapers.

## Classify traffic without Laravel

**Goal:** Detect crawlers inside a standalone log analyzer, proxy, or CLI using `laravel-rust-crawler-detect-core` with no web framework dependency.

**Setup:** Depend on `laravel-rust-crawler-detect-core`. Reuse a single `CrawlerDetect` instance across threads (`Send + Sync`) and call `detect` or `detect_headers`.

```rust
use laravel_rust_crawler_detect_core::{CrawlerDetect, CrawlerDetectError};

pub fn classify_request(
    detector: &CrawlerDetect,
    headers: &[(&str, &str)],
) -> Result<Option<String>, CrawlerDetectError> {
    let detection = detector.detect_headers(headers.iter().copied())?;
    Ok(detection.matches().map(str::to_owned))
}
```

**How it works and pitfalls:** `CrawlerDetect::new()` shares a process-wide lazily compiled matcher, and `detect_headers` is immutable and thread-safe. Calling `detect_headers` instead of `detect(user_agent)` ensures `From` and `Sec-CH-UA` headers are evaluated too.

## Verify or refresh upstream signature lists

**Goal:** Confirm that the compiled Rust data tables match the pinned `jaybizzle/crawler-detect` JSON lists without hand-editing patterns.

**Setup:** Install the Composer oracle dependencies in `conformance/php` (or point `--source` at a local checkout of `jaybizzle/crawler-detect`).

```shellscript
python3 scripts/sync_upstream_data.py --check
```

**How it works and pitfalls:** `scripts/sync_upstream_data.py` reads `raw/Crawlers.json`, `raw/Exclusions.json`, and `raw/Headers.json`, checks that no unexpected PCRE-only lookarounds were introduced, and verifies the SHA-256 provenance header in `crates/laravel-rust-crawler-detect-core/src/generated.rs`.
