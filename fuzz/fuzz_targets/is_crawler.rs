#![no_main]
#![forbid(unsafe_code)]

use laravel_rust_crawler_detect_core::CrawlerDetect;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let agent = String::from_utf8_lossy(data);
    let mut detector = CrawlerDetect::new();
    let stateful = detector.try_is_crawler(Some(&agent));
    assert_eq!(
        stateful,
        detector.detect(&agent).map(|result| result.is_crawler())
    );
    let matched = detector.get_matches().map(str::to_owned);
    assert_eq!(detector.is_crawler(Some(&agent)), stateful.unwrap_or(false));
    assert_eq!(detector.get_matches(), matched.as_deref());
});
