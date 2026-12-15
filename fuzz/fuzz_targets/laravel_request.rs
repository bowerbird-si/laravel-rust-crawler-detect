#![no_main]
#![forbid(unsafe_code)]

use laravel::{
    axum::{body::Body, http},
    http::Request,
};
use laravel_rust_crawler_detect::{CrawlerRequestExt, DEFAULT_MAX_INPUT_BYTES, detect_request};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut request = http::Request::new(Body::empty());
    let headers = request.headers_mut();
    let data = match data {
        [b'=', offset, rest @ ..] => {
            // Reserve one byte for the separator appended by the detector.
            let len = DEFAULT_MAX_INPUT_BYTES - 1 + usize::from(offset & 1);
            let value = http::HeaderValue::from_bytes(&vec![b'x'; len]).expect("valid ASCII");
            headers.append(http::header::USER_AGENT, value);
            rest
        }
        _ => data,
    };
    for line in data.split(|byte| *byte == b'\n') {
        let Some(colon) = line.iter().position(|byte| *byte == b':') else {
            continue;
        };
        let (name, value) = line.split_at(colon);
        if let (Ok(name), Ok(value)) = (
            http::HeaderName::from_bytes(name),
            http::HeaderValue::from_bytes(&value[1..]),
        ) {
            headers.append(name, value);
        }
    }
    let request = Request::from_http(request);
    let actual = detect_request(&request);
    match request.crawler() {
        Ok(mut detector) => {
            let detection = actual.expect("same limits and request headers");
            assert_eq!(detector.get_user_agent(), detection.user_agent());
            assert_eq!(detector.is_crawler(None), detection.is_crawler());
            assert_eq!(detector.get_matches(), detection.matches());
        }
        Err(error) => assert_eq!(actual, Err(error)),
    }
});
