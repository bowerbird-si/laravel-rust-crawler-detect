use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::{CrawlerDetect, CrawlerDetectConfig};

/// Registers a [`CrawlerDetect`] singleton, like PHP's `LaravelCrawlerDetectServiceProvider`.
///
/// ```
/// use laravel::Application;
/// use laravel_rust_crawler_detect::CrawlerDetectServiceProvider;
///
/// let _builder = Application::configure().with_providers(|providers| {
///     providers.add(CrawlerDetectServiceProvider::new());
/// });
/// ```
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct CrawlerDetectServiceProvider;

impl CrawlerDetectServiceProvider {
    /// Creates the provider corresponding to PHP's `LaravelCrawlerDetectServiceProvider`.
    ///
    /// ```
    /// # use laravel_rust_crawler_detect::CrawlerDetectServiceProvider;
    /// let provider = CrawlerDetectServiceProvider::new();
    /// ```
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl ServiceProvider for CrawlerDetectServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.singleton(|app: Container| async move {
            app.config()
                .section::<CrawlerDetectConfig>()
                .build_detector()
                .map_err(|error| laravel::abort_with(500, error.to_string()))
        });
    }

    async fn boot(&self, app: &Container) -> laravel::Result<()> {
        app.config()
            .section::<CrawlerDetectConfig>()
            .validate()
            .map_err(|error| laravel::abort_with(500, error.to_string()))?;
        app.resolve::<CrawlerDetect>().await?;
        Ok(())
    }
}
