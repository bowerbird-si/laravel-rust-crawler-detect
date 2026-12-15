#![no_main]
#![forbid(unsafe_code)]

use laravel_rust_crawler_detect_core::{CrawlerDetect, HeaderValues};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let headers = || {
        text.lines().filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            let values: Vec<&str> = value.split('|').collect();
            Some((name, HeaderValues::from(values.as_slice())))
        })
    };
    let detector = CrawlerDetect::new();
    let actual = detector.detect_headers(headers());
    match CrawlerDetect::try_with_headers(headers()) {
        Ok(mut stateful) => {
            let is_crawler = stateful.try_is_crawler(None);
            assert_eq!(
                is_crawler,
                actual
                    .as_ref()
                    .map(|result| result.is_crawler())
                    .map_err(Clone::clone)
            );
            if let Ok(result) = actual {
                assert_eq!(result.user_agent(), stateful.get_user_agent());
                assert_eq!(result.matches(), stateful.get_matches());
            }
        }
        Err(error) => assert_eq!(actual, Err(error)),
    }
});
