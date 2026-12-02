//! The service provider that registers the engine.

use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::BladeEngine;

/// Renders `.blade.rs` views with RustBlade. Laravel Rust's `.html` MiniJinja views keep
/// working. When a view exists with both extensions, the engine registered last is tried first
/// (Laravel Rust's rule); a provider runs after the framework's own, so `.blade.rs` wins.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustBladeServiceProvider;

impl ServiceProvider for RustBladeServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.views().engine("blade.rs", BladeEngine::new());
    }
}
