//! `route()` for Laravel Rust's routes (decision R-7): Blade's route names mapped to Laravel Rust
//! handlers, so the URL comes from Laravel Rust's own route table, as `laravel::url::route`
//! builds it.

use std::collections::HashMap;
use std::sync::Arc;

use laravel::routing::RouteHandler;
use laravel::url::RouteParam;
use rustblade::{Routes, Value};

/// Builds one route's URL from a template's parameters.
type HandlerUrl = Arc<dyn Fn(&Value) -> Result<String, String> + Send + Sync>;

/// Blade route names for Laravel Rust handlers. Laravel Rust names a route by its handler
/// (`app::http::handlers::articles::show`), and Blade views name it as Laravel does
/// (`articles.show`), so this says which handler each name means:
///
/// ```no_run
/// # mod handlers { pub mod articles { pub async fn index() {} pub async fn show() {} } }
/// use rustblade_laravel::{BladeEngine, RouteHandlers};
///
/// let routes = RouteHandlers::new()
///     .add("articles", handlers::articles::index)
///     .add("articles.show", handlers::articles::show);
/// let engine = BladeEngine::new().route_handlers(routes);
/// // {{ route('articles.show', [article]) }} → http://localhost/articles/hello-world
/// ```
///
/// The URL is Laravel Rust's (`laravel::url::route`): its URI, its parameters and its encoding,
/// on the request's scheme and host. Parameters follow Blade: a list fills the placeholders in
/// order, a map fills them by name and puts the rest in the query string, and a single value is
/// one parameter. A map in the parameters is a model: its `id`, or the field the placeholder
/// names (`{article:slug}`), as in Laravel Rust's own templates.
#[derive(Clone, Default)]
pub struct RouteHandlers {
    handlers: HashMap<String, HandlerUrl>,
}

impl std::fmt::Debug for RouteHandlers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut names: Vec<&String> = self.handlers.keys().collect();
        names.sort();
        f.debug_tuple("RouteHandlers").field(&names).finish()
    }
}

impl RouteHandlers {
    /// No names.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `name` means the route `handler` handles.
    #[must_use]
    pub fn add<H, T>(mut self, name: impl Into<String>, handler: H) -> Self
    where
        H: RouteHandler<T> + Copy + Send + Sync + 'static,
        T: 'static,
    {
        let url: HandlerUrl = Arc::new(move |parameters: &Value| url(handler, parameters));
        self.handlers.insert(name.into(), url);
        self
    }

    /// Whether `name` is one of these.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.handlers.contains_key(name)
    }

    /// The URL for `name`, or `None` if it isn't one of these.
    fn url(
        &self,
        name: &str,
        parameters: &Value,
        absolute: bool,
    ) -> Option<Result<String, String>> {
        let url = self.handlers.get(name)?;
        Some(url(parameters).map(|url| if absolute { url } else { relative(&url) }))
    }

    /// Makes `route()` in compiled templates (`rustblade::view!`) use these, then `routes` for
    /// names that aren't handlers. Compiled templates have no engine to register them with, so
    /// this is process-wide; call it once at startup.
    pub fn use_in_compiled_templates(self, routes: Option<Routes>) {
        rustblade::compiled::set_route_resolver(move |name, parameters, absolute| {
            match self.url(name, parameters, absolute) {
                Some(result) => result,
                None => match &routes {
                    Some(routes) => {
                        routes.url_from(&laravel::url::to("/"), name, parameters, absolute)
                    }
                    None => Err(format!("Route [{name}] not defined.")),
                },
            }
        });
    }
}

/// Shares `gate` with every view rendered for the current request, for `@can`, `@cannot`,
/// `@canany`, `@auth` and `@guest`: call it in a handler or a middleware once the request's
/// policies have answered.
///
/// ```no_run
/// # async fn show(request: laravel::http::Request) -> laravel::Result<()> {
/// let gate = rustblade::Gate::new().authenticated(request.authenticated().await?);
/// // .check("update", &post, request.can(PostPolicy::update, &post).await?)
/// rustblade_laravel::share_gate(&gate);
/// # Ok(()) }
/// ```
///
/// # Panics
///
/// Panics outside the application, as `laravel::view::share` does.
pub fn share_gate(gate: &rustblade::Gate) {
    laravel::view::share(rustblade::GATE_VARIABLE, gate);
}

/// The `route()` helper: these handlers first, then `routes`, with absolute URLs on the
/// request's origin.
pub(crate) fn helper(
    handlers: Option<RouteHandlers>,
    routes: Option<Arc<Routes>>,
) -> impl Fn(&[Value]) -> Result<Value, String> + Send + Sync + 'static {
    move |args: &[Value]| {
        let (name, parameters, absolute) = arguments(args)?;
        if let Some(result) = handlers
            .as_ref()
            .and_then(|handlers| handlers.url(name, parameters, absolute))
        {
            return result.map(Value::from);
        }
        match &routes {
            Some(routes) => routes
                .url_from(&laravel::url::to("/"), name, parameters, absolute)
                .map(Value::from),
            None => Err(format!("Route [{name}] not defined.")),
        }
    }
}

/// `route(name, parameters = [], absolute = true)`.
fn arguments(args: &[Value]) -> Result<(&str, &Value, bool), String> {
    let name = match args.first() {
        Some(Value::Str(name)) => &**name,
        Some(other) => {
            return Err(format!(
                "`route` expects a route name, not {}",
                other.type_name()
            ));
        }
        None => return Err("`route` needs a route name".to_owned()),
    };
    if args.len() > 3 {
        return Err(format!(
            "`route` takes 1 to 3 arguments, not {}",
            args.len()
        ));
    }
    let absolute = match args.get(2) {
        None => true,
        Some(Value::Bool(absolute)) => *absolute,
        Some(other) => {
            return Err(format!(
                "`route`'s third argument (absolute) must be true or false, not {}",
                other.type_name()
            ));
        }
    };
    Ok((name, args.get(1).unwrap_or(&Value::Null), absolute))
}

/// Laravel's `route(…, false)`: the URL without its scheme and host.
fn relative(url: &str) -> String {
    let path = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest.find('/').map_or("", |at| &rest[at..]));
    if path.is_empty() {
        "/".to_owned()
    } else {
        path.to_owned()
    }
}

/// A template value as a Laravel Rust route parameter: a string or a number as it is, and a
/// map (a model) by its `id` or the field the placeholder names, as Laravel Rust's MiniJinja
/// `route()` does.
struct TemplateParam(Value);

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::Str(text) => Some(text.to_string()),
        Value::Int(int) => Some(int.to_string()),
        Value::Float(float) => Some(float.to_string()),
        Value::Bool(true) => Some("1".to_owned()),
        Value::Bool(false) | Value::Null => Some(String::new()),
        _ => None,
    }
}

impl RouteParam for TemplateParam {
    fn to_route_param(&self) -> String {
        self.__to_route_field(None).unwrap_or_default()
    }

    fn __to_route_field(&self, field: Option<&str>) -> Result<String, String> {
        match &self.0 {
            Value::Map(map) => {
                let key = field.unwrap_or("id");
                map.get(key).and_then(scalar).ok_or_else(|| match field {
                    None => "a route parameter given a map uses its `id`, which this one doesn't have: pass the value itself, such as `article.slug`".to_owned(),
                    Some(field) => format!("the map has no `{field}` for `{{..:{field}}}` to fill the placeholder with"),
                })
            }
            other => scalar(other).ok_or_else(|| {
                format!(
                    "a route parameter must be a string, a number or a map, not {}",
                    other.type_name()
                )
            }),
        }
    }
}

/// `laravel::url::route(handler, …)` with Blade's parameters.
fn url<H, T>(handler: H, parameters: &Value) -> Result<String, String>
where
    H: RouteHandler<T> + Copy,
{
    let param = |value: &Value| TemplateParam(value.clone());
    let result = match parameters {
        Value::Null => laravel::url::route(handler, ()),
        Value::List(items) => match items.as_slice() {
            [] => laravel::url::route(handler, ()),
            [a] => laravel::url::route(handler, param(a)),
            [a, b] => laravel::url::route(handler, (param(a), param(b))),
            [a, b, c] => laravel::url::route(handler, (param(a), param(b), param(c))),
            [a, b, c, d] => laravel::url::route(handler, (param(a), param(b), param(c), param(d))),
            _ => {
                return Err(
                    "a Laravel Rust route takes at most 4 positional parameters; pass the rest by name"
                        .to_owned(),
                );
            }
        },
        Value::Map(map) => {
            let named: Vec<(String, TemplateParam)> = map
                .iter()
                .map(|(key, value)| (key.to_string(), param(value)))
                .collect();
            laravel::url::route(handler, named)
        }
        other => laravel::url::route(handler, param(other)),
    };
    result.map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::relative;

    #[test]
    fn relative_drops_scheme_and_host() {
        assert_eq!(
            relative("https://acme.test/articles?tag=rust"),
            "/articles?tag=rust"
        );
        assert_eq!(relative("http://localhost"), "/");
        assert_eq!(relative("http://localhost:8080/a"), "/a");
    }
}
