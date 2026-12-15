//! Register crawler detection in a Laravel application.

use laravel::{Application, http::Request};
use laravel_rust_crawler_detect::{Crawler, CrawlerDetectServiceProvider, CrawlerRequestExt, DetectCrawler};

fn main() {
    assert!(Crawler::is_crawler("Googlebot/2.1"));

    let _app = Application::configure()
        .with_providers(|providers| {
            providers.add(CrawlerDetectServiceProvider::new());
        })
        .with_routing(|routing, _| {
            routing.routes(|router| {
                router
                    .get("/", |request: Request| async move {
                        if request.is_crawler() {
                            "crawler"
                        } else {
                            "browser"
                        }
                    })
                    .middleware(DetectCrawler::new());
            });
        })
        .create();
}
