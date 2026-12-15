#![no_main]
#![forbid(unsafe_code)]

use laravel_rust_crawler_detect_core::{CrawlerDetect, Limits, compile_regex};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(&data[..data.len().min(1024)]);
    let (patterns, agent) = text.split_once('\0').unwrap_or((&text, "SampleBot/1.0"));
    let patterns: Vec<&str> = patterns.lines().take(16).collect();
    let _ = compile_regex(&patterns);
    let limits = Limits::default().with_max_regex_size_bytes(96 * 1024);
    if let Ok(detector) = CrawlerDetect::builder()
        .limits(limits)
        .crawlers(patterns.iter().copied())
        .exclusions(["noise"])
        .build()
    {
        let _ = detector.detect(agent);
    }
});
