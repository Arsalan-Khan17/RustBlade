//! Rust-backed components.
//!
//! Most components are anonymous: a `.blade.rs` file under `components/`. A Rust component
//! prepares data for its view in Rust, the way a Blade class component does, but without
//! exposing methods or reflection to the template.

use rustblade_core::Map;

use crate::Context;

/// A component registered from Rust with [`Builder::component`](crate::Builder::component).
///
/// ```
/// use rustblade::{Component, Context, Map, MemoryLoader, RustBlade, Value, context};
///
/// /// `<x-greeting name="Ada" />`: greets by name, computing the text in Rust.
/// struct Greeting;
///
/// impl Component for Greeting {
///     fn view(&self) -> &str {
///         "components.greeting"
///     }
///
///     fn props(&self) -> &[&str] {
///         &["name"]
///     }
///
///     fn data(&self, attributes: &Map) -> Result<Context, String> {
///         let Some(Value::Str(name)) = attributes.get("name") else {
///             return Err("`name` is required".to_owned());
///         };
///         Ok(context! { greeting => format!("Hello, {name}!") })
///     }
/// }
///
/// let engine = RustBlade::builder()
///     .loader(
///         MemoryLoader::new()
///             .with("components.greeting", "<p {{ attributes }}>{{ greeting }}</p>")
///             .with("page", r#"<x-greeting name="Ada" class="hi" />"#),
///     )
///     .component("greeting", Greeting)
///     .build();
/// assert_eq!(engine.render("page", &context! {})?, r#"<p class="hi">Hello, Ada!</p>"#);
/// # Ok::<(), rustblade::Error>(())
/// ```
pub trait Component: Send + Sync + 'static {
    /// The view that renders the component, such as `components.greeting`.
    fn view(&self) -> &str;

    /// The attributes this component consumes as props, by camelCase name. They are removed
    /// from the view's `attributes` bag. The default is none.
    fn props(&self) -> &[&str] {
        &[]
    }

    /// Data for the view, computed from the tag's attributes (camelCase names). It is added
    /// to the view's variables, over the attributes with the same names.
    ///
    /// # Errors
    ///
    /// Returns a message when the attributes are unusable; it becomes a render error at the
    /// component's tag.
    fn data(&self, attributes: &Map) -> Result<Context, String>;
}
