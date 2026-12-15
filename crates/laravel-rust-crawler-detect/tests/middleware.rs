//! Exercise crawler detection and blocking through a Laravel application.

use std::{error::Error, sync::Arc};

use laravel::{
    Application,
    axum::{
        body::Body,
        http::{self, HeaderValue, header::USER_AGENT},
    },
    http::{Middleware, Next, Request, Response, StatusCode},
    testing::MakesHttpRequests,
};
use laravel_rust_crawler_detect::{
    BlockCrawlers, Crawler, CrawlerDetect, CrawlerDetectConfig, CrawlerDetectServiceProvider,
    CrawlerRequestExt, DetectCrawler, InvalidInputPolicy, Limits, detect_request,
};

const BOT: &str = "Googlebot/2.1";
const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/124.0.0.0 Safari/537.36";

async fn classified(request: Request) -> laravel::Result<String> {
    let detection = request
        .crawler_detection()
        .ok_or_else(|| laravel::abort_with(500, "missing crawler detection"))?;
    assert_eq!(request.is_crawler(), detection.is_crawler());
    assert_eq!(request.crawler_matches().as_deref(), detection.matches());
    Ok(detection.matches().unwrap_or("browser").to_owned())
}

#[tokio::test]
async fn detect_crawler_middleware_attaches_detection_for_bots_and_browsers() -> Result<(), Box<dyn Error>> {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../conformance/fixtures/laravel.json"))?;
    let id = "laravel-provider-singleton-and-facade-crawler";
    let bot = fixture["cases"]
        .as_array()
        .and_then(|cases| cases.iter().find(|case| case["id"] == id))
        .ok_or_else(|| format!("{id}: missing fixture"))?;
    let agent = bot["in"]["server"]["HTTP_USER_AGENT"]
        .as_str()
        .ok_or_else(|| format!("{id}: missing crawler user agent"))?;
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_routing(|routing, _| {
            routing.routes(|router| {
                router.get("/", classified).middleware(DetectCrawler::new());
            });
        })
        .create();

    let response = app.get("/").header("user-agent", agent).await;
    assert_eq!(response.status(), StatusCode::OK, "{id}");
    assert_eq!(response.text(), bot["out"]["facade_matches"], "{id}");
    assert_eq!(
        app.get("/")
            .header("user-agent", BROWSER)
            .await
            .assert_ok()
            .text(),
        "browser"
    );
    Ok(())
}

#[tokio::test]
async fn detect_crawler_middleware_handles_oversized_input_fail_closed_and_allow() {
    let detector = Arc::new(CrawlerDetect::with_limits(
        Limits::default().with_max_input_bytes(16),
    ));
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_routing(move |routing, _| {
            routing.routes(move |router| {
                router
                    .get("/reject", classified)
                    .middleware(DetectCrawler::with_detector(detector.clone()));
                router.get("/allow", classified).middleware(
                    DetectCrawler::with_detector(detector.clone())
                        .on_invalid_input(InvalidInputPolicy::Allow),
                );
                router
                    .get("/block", classified)
                    .middleware(BlockCrawlers::with_detector(detector));
            });
        })
        .create();

    app.get("/reject")
        .header("user-agent", BROWSER)
        .await
        .assert_status(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE);
    // The oversized header would match a crawler at the default limit. A forwarded request
    // must use the attached non-crawler result instead of running the fallback detector.
    let oversized_bot = format!("{BOT} {}", "x".repeat(16));
    let response = app.get("/allow").header("user-agent", &oversized_bot).await;
    assert_eq!(response.assert_ok().text(), "browser");
    app.get("/block")
        .header("user-agent", oversized_bot)
        .await
        .assert_status(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE);
}

#[tokio::test]
async fn block_crawlers_middleware_rejects_bots_and_allows_browsers() -> Result<(), Box<dyn Error>> {
    let custom = Arc::new(CrawlerDetect::builder().crawlers(["^indexclient"]).build()?);
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_routing(move |routing, _| {
            routing.routes(move |router| {
                router.get("/", classified).middleware(BlockCrawlers::new());
                router
                    .get("/cached", classified)
                    .middleware(DetectCrawler::with_detector(Arc::clone(&custom)))
                    .middleware(
                        BlockCrawlers::with_detector(custom)
                            .with_status(StatusCode::TOO_MANY_REQUESTS)
                            .with_body("Crawler traffic is blocked"),
                    );
            });
        })
        .create();

    app.get("/").header("user-agent", BOT).await.assert_forbidden();
    assert_eq!(
        app.get("/")
            .header("user-agent", BROWSER)
            .await
            .assert_ok()
            .text(),
        "browser"
    );
    let response = app.get("/cached").header("user-agent", "IndexClient/1.0").await;
    response.assert_status(StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.text(), "Crawler traffic is blocked");
    assert_eq!(response.header("content-type"), Some("text/plain; charset=utf-8"));
    assert_eq!(
        app.get("/cached")
            .header("user-agent", BOT)
            .await
            .assert_ok()
            .text(),
        "browser"
    );
    Ok(())
}

#[tokio::test]
async fn block_crawlers_enforces_stricter_limits_behind_detect_crawler() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_routing(|routing, _| {
            routing.routes(|router| {
                let strict = Arc::new(CrawlerDetect::with_limits(
                    Limits::default().with_max_input_bytes(16),
                ));
                router
                    .get("/", classified)
                    .middleware(DetectCrawler::new())
                    .middleware(BlockCrawlers::with_detector(strict));
            });
        })
        .create();

    app.get("/").header("user-agent", "Mozilla").await.assert_ok();
    app.get("/")
        .header("user-agent", BROWSER)
        .await
        .assert_status(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE);
}

#[tokio::test]
async fn block_crawlers_rejects_oversized_behind_detect_crawler_allow() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_routing(|routing, _| {
            routing.routes(|router| {
                router
                    .get("/", classified)
                    .middleware(DetectCrawler::new().on_invalid_input(InvalidInputPolicy::Allow))
                    .middleware(BlockCrawlers::new());
            });
        })
        .create();

    app.get("/")
        .header("user-agent", "x".repeat(Limits::default().max_input_bytes()))
        .await
        .assert_status(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE);
}

#[test]
fn request_headers_canonical_collision_prefers_standard_http_header() -> Result<(), Box<dyn Error>> {
    for (standard, alias) in [
        ("User-Agent", "http_user_agent"),
        ("From", "http_from"),
        ("Sec-CH-UA", "http_sec_ch_ua"),
    ] {
        let pairs = [(standard, "Browser"), (alias, BOT)];
        for headers in [pairs, [pairs[1], pairs[0]]] {
            let mut request = http::Request::builder();
            for (name, value) in headers {
                request = request.header(name, value);
            }
            let request = Request::from_http(request.body(Body::empty())?);
            assert_eq!(detect_request(&request)?.user_agent(), Some("Browser "));
            assert!(!request.is_crawler());
        }
    }
    let request = Request::from_http(
        http::Request::builder()
            .header(USER_AGENT, BOT)
            .body(Body::empty())?,
    );
    assert!(request.is_crawler_agent(""));
    assert!(request.is_crawler_agent("0"));
    assert!(!request.is_crawler_agent("00"));
    Ok(())
}

#[tokio::test]
async fn provider_boot_validates_config_and_registers_singleton() -> Result<(), Box<dyn Error>> {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("CRAWLER_DETECT_MAX_HEADERS", "32")
        .with_env("CRAWLER_DETECT_MAX_PATTERNS", "10")
        .with_env("CRAWLER_DETECT_MAX_INPUT_BYTES", "")
        .with_providers(|providers| {
            providers.add(CrawlerDetectServiceProvider::new());
        })
        .booted(|container| async move {
            let from_facade = Crawler::resolve(&container).await?;
            let from_container = container.resolve::<CrawlerDetect>().await?;
            assert!(Arc::ptr_eq(&from_facade, &from_container));
            assert_eq!(from_facade.limits().max_headers(), 32);
            assert_eq!(from_facade.limits().max_patterns(), 10);
            assert_eq!(
                from_facade.limits().max_input_bytes(),
                Limits::default().max_input_bytes()
            );
            assert_eq!(from_facade.get_user_agent(), None);
            Ok(())
        })
        .create();
    app.boot().await.map_err(|error| format!("{error:#}"))?;

    for (key, value) in [
        ("CRAWLER_DETECT_MAX_INPUT_BYTES", "0"),
        ("CRAWLER_DETECT_MAX_HEADERS", "invalid"),
        ("CRAWLER_DETECT_MAX_PATTERNS", "-1"),
        ("CRAWLER_DETECT_MAX_REGEX_SIZE_BYTES", "0"),
        ("CRAWLER_DETECT_MAX_DFA_SIZE_BYTES", "invalid"),
    ] {
        let app = Application::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .with_providers(|providers| {
                providers.add(CrawlerDetectServiceProvider::new());
            })
            .with_env(key, value)
            .create();
        let Err(error) = app.boot().await else {
            panic!("boot accepted invalid configuration {key}={value}");
        };
        assert!(format!("{error:#}").contains(key), "{error:#}");
    }

    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CrawlerDetectServiceProvider::new());
        })
        .with_env("CRAWLER_DETECT_MAX_HEADERS", "invalid")
        .with_config(|config, _| {
            config.set(CrawlerDetectConfig::default().with_limits(Limits::default().with_max_headers(64)));
        })
        .create();
    app.boot().await.map_err(|error| format!("{error:#}"))?;
    assert_eq!(app.resolve::<CrawlerDetect>().await.limits().max_headers(), 64);

    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CrawlerDetectServiceProvider::new());
        })
        .with_env("CRAWLER_DETECT_MAX_REGEX_SIZE_BYTES", "1")
        .create();
    assert!(
        app.boot().await.is_err(),
        "boot accepted an unusable regex size limit"
    );
    Ok(())
}

#[derive(Clone, Copy)]
struct AppendNonUtf8Agent;

impl Middleware for AppendNonUtf8Agent {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let mut request = request.into_http();
        let value = HeaderValue::from_bytes(b"\xffGooglebot")
            .map_err(|error| laravel::abort_with(500, error.to_string()))?;
        request.headers_mut().append(USER_AGENT, value);
        Ok(next.run(Request::from_http(request)).await)
    }
}

#[tokio::test]
async fn request_headers_handle_multi_value_and_non_utf8_safely() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_routing(|routing, _| {
            routing.routes(|router| {
                router
                    .get("/", |request: Request| async move {
                        let detection = request
                            .crawler_detection()
                            .ok_or_else(|| laravel::abort_with(500, "missing crawler detection"))?;
                        assert_eq!(detection.matches(), Some("Googlebot"));
                        Ok::<_, laravel::Error>(detection.user_agent().unwrap_or_default().to_owned())
                    })
                    .middleware(AppendNonUtf8Agent)
                    .middleware(DetectCrawler::new());

                let detector = Arc::new(CrawlerDetect::with_limits(
                    Limits::default().with_max_input_bytes(16),
                ));
                router
                    .get("/bounded", classified)
                    .middleware(AppendNonUtf8Agent)
                    .middleware(DetectCrawler::with_detector(detector));
            });
        })
        .create();

    let response = app.get("/").header("user-agent", BROWSER).await;
    assert_eq!(
        response.assert_ok().text(),
        format!("{BROWSER}, \u{fffd}Googlebot ")
    );
    // "xx, " + the raw 10-byte value + the trailing space fit. Lossy conversion adds two bytes.
    app.get("/bounded")
        .header("user-agent", "xx")
        .await
        .assert_status(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE);
}

#[derive(Clone)]
struct ReplaceUserAgent(String);

impl Middleware for ReplaceUserAgent {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let mut request = request.into_http();
        let value =
            HeaderValue::from_str(&self.0).map_err(|error| laravel::abort_with(500, error.to_string()))?;
        request.headers_mut().insert(USER_AGENT, value);
        Ok(next.run(Request::from_http(request)).await)
    }
}

#[tokio::test]
async fn block_crawlers_reevaluates_after_intervening_middleware_mutates_headers() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_routing(|routing, _| {
            routing.routes(|router| {
                router
                    .get("/to-bot", || async { "ok" })
                    .middleware(DetectCrawler::new())
                    .middleware(ReplaceUserAgent("Googlebot/2.1".to_owned()))
                    .middleware(BlockCrawlers::new());

                router
                    .get("/to-oversized", || async { "ok" })
                    .middleware(DetectCrawler::new())
                    .middleware(ReplaceUserAgent("a".repeat(20_000)))
                    .middleware(BlockCrawlers::new());
            });
        })
        .create();

    app.get("/to-bot")
        .header("user-agent", BROWSER)
        .await
        .assert_status(StatusCode::FORBIDDEN);

    app.get("/to-oversized")
        .header("user-agent", BROWSER)
        .await
        .assert_status(StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE);
}
