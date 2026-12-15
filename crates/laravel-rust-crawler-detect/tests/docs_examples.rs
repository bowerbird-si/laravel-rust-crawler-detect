//! Compile and runtime checks backing the recipes in `docs/` and `docs/home.toml`.

use laravel::{
    Application,
    axum::body::Body,
    http::{Request, StatusCode},
    routing::Router,
    testing::MakesHttpRequests,
};
use laravel_rust_crawler_detect::{
    BlockCrawlers, Crawler, CrawlerDetect, CrawlerDetectError, CrawlerDetectServiceProvider,
    CrawlerRequestExt, DetectCrawler, InvalidInputPolicy, Limits,
};

#[tokio::test]
async fn cookbook_analytics_and_blocking_recipes_work() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(CrawlerDetectServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.routes(|router| {
                register_routes(router);
            });
        })
        .create();
    app.boot().await?;

    let bot_posts = app.get("/posts").header("user-agent", "Googlebot/2.1").await;
    bot_posts.assert_ok();
    assert_eq!(bot_posts.text(), "rendered for crawler (Googlebot)");

    let human_posts = app
        .get("/posts")
        .header(
            "user-agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/124.0.0.0 Safari/537.36",
        )
        .await;
    human_posts.assert_ok();
    assert_eq!(human_posts.text(), "rendered and recorded page view");

    let blocked = app
        .get("/expensive-search")
        .header("user-agent", "Googlebot/2.1")
        .await;
    blocked.assert_status(StatusCode::FORBIDDEN);

    let allowed = app
        .get("/expensive-search")
        .header(
            "user-agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/124.0.0.0 Safari/537.36",
        )
        .await;
    allowed.assert_ok();

    Ok(())
}

fn register_routes(router: &mut Router) {
    router
        .get("/posts", |request: Request| async move {
            if let Some(detection) = request.crawler_detection()
                && detection.is_crawler()
            {
                return format!("rendered for crawler ({})", detection.matches().unwrap_or("bot"));
            }
            "rendered and recorded page view".to_owned()
        })
        .middleware(DetectCrawler::new().on_invalid_input(InvalidInputPolicy::Allow));

    router
        .get("/expensive-search", || async { "search results" })
        .middleware(
            BlockCrawlers::new()
                .with_status(StatusCode::FORBIDDEN)
                .with_body("Crawlers are not permitted on this endpoint"),
        );
}

#[test]
fn cookbook_core_and_custom_detector_recipes_work() -> Result<(), CrawlerDetectError> {
    let detector = CrawlerDetect::new();
    let matched = detector
        .detect_headers([
            ("User-Agent", "Mozilla/5.0 Chrome/124.0.0.0 Safari/537.36"),
            ("From", "googlebot(at)example.test"),
        ])?
        .matches()
        .map(str::to_owned);
    assert_eq!(matched.as_deref(), Some("googlebot"));

    let limits = Limits::default().with_max_input_bytes(4_096).with_max_headers(64);
    let custom = CrawlerDetect::builder()
        .limits(limits)
        .crawlers(["^internal-indexer", r"monitor/\d+"])
        .exclusions(["health-check-noise"])
        .ua_http_headers(["User-Agent", "X-Client-Agent"])
        .build()?;
    assert!(
        custom
            .detect("health-check-noise internal-indexer/1.0")?
            .is_crawler()
    );
    assert!(custom.detect("monitor/42")?.is_crawler());

    let result = Crawler::detect("Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)")?;
    assert!(result.is_crawler());
    assert_eq!(result.matches(), Some("Googlebot"));

    let mut req = laravel::axum::http::Request::new(Body::empty());
    req.headers_mut().insert(
        laravel::http::header::USER_AGENT,
        laravel::http::HeaderValue::from_static("Googlebot/2.1"),
    );
    let request = Request::from_http(req);
    assert!(request.is_crawler());
    assert_eq!(request.crawler_matches().as_deref(), Some("Googlebot"));

    Ok(())
}
