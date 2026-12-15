# Getting started

Install `laravel-rust-crawler-detect`, register `CrawlerDetectServiceProvider`, and classify incoming HTTP requests or standalone user-agent strings in minutes.

## Prerequisites

- Rust 1.99 or newer (edition 2024)
- Laravel for Rust `0.3` (not needed if you only use `laravel-rust-crawler-detect-core`)

## Install

Add the crate from Git before the first crates.io release:

```shellscript
cargo add --git https://github.com/bowerbird-si/laravel-rust-crawler-detect laravel-rust-crawler-detect
```

Or in `Cargo.toml`:

```toml
[dependencies]
laravel-rust = { version = "0.3", default-features = false }
laravel-rust-crawler-detect = { git = "https://github.com/bowerbird-si/laravel-rust-crawler-detect" }
```

If you only need framework-free detection in a CLI, queue worker, or standalone service, depend on `laravel-rust-crawler-detect-core` instead:

```shellscript
cargo add --git https://github.com/bowerbird-si/laravel-rust-crawler-detect laravel-rust-crawler-detect-core
```

## Quick start

Register `CrawlerDetectServiceProvider` on your application and attach `DetectCrawler` middleware to routes that inspect crawler traffic. The example below compiles in CI as `crates/laravel-rust-crawler-detect/examples/quickstart.rs` and configures the app without starting an HTTP server:

```rust
use laravel::{Application, http::Request};
use laravel_rust_crawler_detect::{
    Crawler, CrawlerDetectServiceProvider, CrawlerRequestExt, DetectCrawler,
};

fn main() {
    assert!(Crawler::is_crawler("Googlebot/2.1"));

    let _app = Application::configure()
        .with_providers(|providers| {
            providers.add(CrawlerDetectServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.routes(|router| {
                router
                    .get("/", |request: Request| async move {
                        if request.is_crawler() {
                            "crawler"
                        } else {
                            "browser"
                        }
                    })
                    .middleware(DetectCrawler::new());
            });
        })
        .create();
}
```

## Inspecting the matched bot signature

Use `Crawler::detect` or `CrawlerDetect::detect` when you want both the boolean decision and the matched substring:

```rust
use laravel_rust_crawler_detect::{Crawler, CrawlerDetectError};

fn check_agent() -> Result<(), CrawlerDetectError> {
    let result = Crawler::detect(
        "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
    )?;
    assert!(result.is_crawler());
    assert_eq!(result.matches(), Some("Googlebot"));
    Ok(())
}
```

## Next

- Configure environment limits and custom patterns in [Configuration](configuration.md).
- Attach route middleware and request helpers in [Middleware and helpers](middleware.md).
- Read [Security](security.md) before using crawler detection in access-control decisions.
