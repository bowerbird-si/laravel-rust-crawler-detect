#![no_main]
#![forbid(unsafe_code)]

use laravel_rust_crawler_detect_core::{CrawlerDetect, Limits, compile_regex};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(&data[..data.len().min(1024)]);
    let mut sections = text.splitn(3, '\0');
    let crawlers: Vec<_> = sections.next().unwrap_or_default().lines().take(16).collect();
    let exclusions: Vec<_> = sections.next().unwrap_or_default().lines().take(16).collect();
    let agent = sections.next().unwrap_or("SampleBot/1.0");
    let _ = compile_regex(&crawlers);
    let _ = compile_regex(&exclusions);
    let limits = Limits::default().with_max_regex_size_bytes(96 * 1024);
    if let Ok(detector) = CrawlerDetect::builder()
        .limits(limits)
        .crawlers(crawlers)
        .exclusions(exclusions)
        .build()
    {
        let _ = detector.detect(agent);
    }
});
