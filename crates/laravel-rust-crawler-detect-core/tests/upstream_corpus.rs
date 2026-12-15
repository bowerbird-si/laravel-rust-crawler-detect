//! Optional verification of the full crawler and device corpus shipped by upstream.

use std::{env, fs, path::PathBuf};

use laravel_rust_crawler_detect_core::CrawlerDetect;

#[test]
#[ignore = "set CRAWLER_DETECT_UPSTREAM_CORPUS to the pinned upstream tests/data directory"]
fn upstream_corpus() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env::var("CRAWLER_DETECT_UPSTREAM_CORPUS")?);
    let detector = CrawlerDetect::new();
    let mut total_pass = 0;
    let mut total_mismatch = 0;

    for (group, header) in [("user_agent", "User-Agent"), ("sec_ch_ua", "Sec-CH-UA")] {
        for (file, expected) in [("crawlers.txt", true), ("devices.txt", false)] {
            let path = root.join(group).join(file);
            let input = fs::read_to_string(&path)?;
            let mut pass = 0;
            let mut mismatch = 0;
            for (index, line) in input.lines().enumerate().filter(|(_, line)| !line.is_empty()) {
                let result = detector.detect_headers([(header, line)]);
                if result
                    .as_ref()
                    .is_ok_and(|result| result.is_crawler() == expected)
                {
                    pass += 1;
                } else {
                    if mismatch < 10 {
                        eprintln!("{group}/{file}:{} expected {expected}, got {result:?}", index + 1);
                    }
                    mismatch += 1;
                }
            }
            println!("{group}/{file}: {pass} passed, {mismatch} mismatched");
            total_pass += pass;
            total_mismatch += mismatch;
        }
    }
    println!("total: {total_pass} passed, {total_mismatch} mismatched");
    assert_eq!(total_pass + total_mismatch, 172_585);
    assert_eq!(total_mismatch, 0);
    Ok(())
}
