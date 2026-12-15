//! Compare shared classification behavior with the Laravel PHP oracle.

use std::error::Error;

use laravel::{
    axum::{body::Body, http},
    http::Request,
};
use laravel_rust_crawler_detect::{Crawler, CrawlerRequestExt};
use serde_json::{Value, json};

type TestResult<T> = Result<T, Box<dyn Error>>;

fn fixtures() -> TestResult<Vec<Value>> {
    let fixture: Value = serde_json::from_str(include_str!("../../../conformance/fixtures/laravel.json"))?;
    let cases = fixture["cases"]
        .as_array()
        .ok_or("missing Laravel fixture cases")?;
    assert_eq!(cases.len(), 4);
    Ok(cases.clone())
}

fn request(server: &Value) -> TestResult<Request> {
    let mut request = http::Request::builder();
    for (name, value) in server.as_object().ok_or("missing server headers")? {
        let header = name.strip_prefix("HTTP_").ok_or("expected an HTTP_* key")?;
        request = request.header(
            header.replace('_', "-"),
            value.as_str().ok_or("expected header text")?,
        );
    }
    Ok(Request::from_http(request.body(Body::empty())?))
}

#[test]
fn facade_classification_matches_php() -> TestResult<()> {
    let fixtures = fixtures()?;
    let cases: Vec<_> = fixtures
        .iter()
        .filter(|case| case["in"]["fn"] == "laravel_provider")
        .collect();
    assert_eq!(cases.len(), 2);
    for case in cases {
        let id = &case["id"];
        let input = &case["in"];
        let expected = &case["out"];
        let request = request(&input["server"])?;
        let from_headers = Crawler::detect_request(&request)?;
        assert_eq!(
            json!(from_headers.user_agent()),
            expected["facade_user_agent"],
            "{id}"
        );
        let classification = match input["user_agent"].as_str() {
            Some(agent) => Crawler::detect(agent)?,
            None => from_headers,
        };
        assert_eq!(
            json!(classification.is_crawler()),
            expected["facade_is_crawler"],
            "{id}"
        );
        assert_eq!(
            json!(classification.matches()),
            expected["facade_matches"],
            "{id}"
        );
        assert_eq!(
            json!(Crawler::ua_http_headers().len()),
            expected["ua_http_headers_count"],
            "{id}"
        );
    }
    Ok(())
}

#[test]
fn request_helper_classification_matches_php() -> TestResult<()> {
    let fixtures = fixtures()?;
    let cases: Vec<_> = fixtures
        .iter()
        .filter(|case| case["in"]["fn"] == "laravel_request_macros")
        .collect();
    assert_eq!(cases.len(), 2);
    for case in cases {
        let id = &case["id"];
        let input = &case["in"];
        let expected = &case["out"];
        let first = request(&input["request_1_server"])?;
        let second = request(&input["request_2_server"])?;
        let agent = input["override_user_agent"]
            .as_str()
            .ok_or("missing override user agent")?;

        assert_eq!(json!(first.is_crawler()), expected["req1_initial"], "{id}");
        assert_eq!(
            json!(first.crawler_matches()),
            expected["req1_initial_matches"],
            "{id}"
        );
        assert_eq!(
            json!(first.is_crawler_agent(agent)),
            expected["req1_override"],
            "{id}"
        );
        assert_eq!(json!(first.is_crawler()), expected["req1_after_override"], "{id}");
        assert_eq!(
            json!(first.crawler_matches()),
            expected["req1_after_matches"],
            "{id}"
        );
        assert_eq!(json!(second.is_crawler()), expected["req2_initial"], "{id}");
        assert_eq!(
            json!(second.crawler_matches()),
            expected["req2_initial_matches"],
            "{id}"
        );

        let mut owned = first.crawler()?;
        owned.try_is_crawler(Some(agent))?;
        assert_eq!(
            json!(owned.get_matches()),
            expected["req1_override_matches"],
            "{id}"
        );
        owned.try_set_user_agent(Some("changed"))?;
        let mut fresh = first.crawler()?;
        assert_ne!(fresh.get_user_agent(), owned.get_user_agent(), "{id}");
        assert_eq!(fresh.get_matches(), None, "{id}");
        assert_eq!(
            json!(fresh.try_is_crawler(None)?),
            expected["req1_initial"],
            "{id}"
        );
    }
    Ok(())
}
