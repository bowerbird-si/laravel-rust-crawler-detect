# laravel-rust-crawler-detect-core

Rust port of [`jaybizzle/crawler-detect`](https://github.com/JayBizzle/Crawler-Detect)
for classifying user agents and HTTP headers without a framework.

```rust
use laravel_rust_crawler_detect_core::CrawlerDetect;

let result = CrawlerDetect::new().detect("Googlebot/2.1");
assert!(result.is_ok_and(|detection| detection.matches() == Some("Googlebot")));
```

MIT. Community package, not affiliated with Laravel.
