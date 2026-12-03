//! Laravel Rust's template helpers, bound to one render's `Template`.

use laravel::session::Session;
use laravel::view::{DataLayers, Template};
use rustblade::{Html, RenderRequest, Value, escape_html};

use crate::views::from_json;

/// The error for a helper that needs a session on a route without one, worded as Laravel
/// Rust's MiniJinja engine words it.
fn needs_session(helper: &str) -> String {
    format!("`{helper}()` needs a session: use it in routes of the `web` group, which start one")
}

fn string_arg<'a>(helper: &str, args: &'a [Value], index: usize) -> Result<&'a str, String> {
    match args.get(index) {
        Some(Value::Str(text)) => Ok(text),
        Some(other) => Err(format!(
            "`{helper}` expects a string, not {}",
            other.type_name()
        )),
        None => Err(format!("`{helper}` needs an argument")),
    }
}

/// Reads `path` (dotted, such as `address.city` or `items.0`) from JSON input.
fn dotted<'a>(input: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    path.split('.').try_fold(input, |value, part| match value {
        serde_json::Value::Object(map) => map.get(part),
        serde_json::Value::Array(items) => part
            .parse::<usize>()
            .ok()
            .and_then(|index| items.get(index)),
        _ => None,
    })
}

/// `name` from the data layers: the view's own data first, then the request's, then shared.
fn layered<'a>(layers: &DataLayers<'a>, name: &str) -> Option<&'a serde_json::Value> {
    layers
        .view
        .get(name)
        .or_else(|| layers.request.get(name))
        .or_else(|| layers.shared.get(name))
}

/// The first message of `field` in an error bag `{ field: [messages] }`.
fn first_message(bag: Option<&serde_json::Value>, field: &str) -> Value {
    bag.and_then(|bag| bag.get(field))
        .and_then(|messages| messages.get(0))
        .map_or(Value::Null, from_json)
}

/// The configuration keys `config(key)` reads. Only these: Laravel Rust's configuration also
/// holds secrets such as `APP_KEY`, and templates shouldn't reach them by accident.
const CONFIG_KEYS: [&str; 4] = ["app.name", "app.url", "app.env", "app.debug"];

/// The values of [`CONFIG_KEYS`] for this render.
fn config_values(template: &Template<'_>) -> Vec<(&'static str, Value)> {
    let app = &template.config().app;
    let values = vec![
        ("app.name", Value::from(app.name.as_str())),
        ("app.url", Value::from(app.url.as_str())),
        ("app.env", Value::from(app.env.as_str())),
        ("app.debug", Value::Bool(app.debug)),
    ];
    debug_assert!(values.iter().map(|(key, _)| *key).eq(CONFIG_KEYS));
    values
}

/// Adds the helpers that depend on this render's template to `request`.
pub(crate) fn register(mut request: RenderRequest, template: &Template<'_>) -> RenderRequest {
    let session: Option<Session> = template.session().cloned();
    let old_input = template
        .old_input()
        .map(|input| serde_json::Value::Object(input.clone()));
    let layers = template.data_layers();
    let errors = layered(&layers, "errors").cloned();
    let form_errors = layered(&layers, "form_errors").cloned();
    let app_name = template.config().app.name.clone();
    let app_url = template.config().app.url.clone();
    let config = config_values(template);

    let token_session = session.clone();
    request = request.helper("csrf_token", move |_: &[Value]| {
        let session = token_session
            .as_ref()
            .ok_or_else(|| needs_session("csrf_token"))?;
        Ok(Value::from(session.token()))
    });

    let field_session = session.clone();
    request = request.helper("csrf_field", move |_: &[Value]| {
        let session = field_session
            .as_ref()
            .ok_or_else(|| needs_session("csrf_field"))?;
        // The same markup as Laravel Rust's `session::csrf_field`.
        Ok(Value::Html(Html::trusted(format!(
            r#"<input type="hidden" name="_token" value="{}" autocomplete="off">"#,
            escape_html(&session.token())
        ))))
    });

    let value_session = session.clone();
    request = request.helper("session", move |args: &[Value]| {
        let key = string_arg("session", args, 0)?;
        let session = value_session
            .as_ref()
            .ok_or_else(|| needs_session("session"))?;
        Ok(session
            .get::<serde_json::Value>(key)
            .map_or(Value::Null, |value| from_json(&value)))
    });

    request = request.helper("old", move |args: &[Value]| {
        let name = string_arg("old", args, 0)?;
        let found = old_input
            .as_ref()
            .and_then(|input| dotted(input, name).cloned())
            .or_else(|| {
                session
                    .as_ref()
                    .and_then(|session| session.old::<serde_json::Value>(name))
            });
        Ok(found.map_or_else(
            || args.get(1).cloned().unwrap_or(Value::Null),
            |value| from_json(&value),
        ))
    });

    request = request.helper("error", move |args: &[Value]| {
        let field = string_arg("error", args, 0)?;
        Ok(match args.get(1) {
            None => first_message(errors.as_ref(), field),
            Some(_) => {
                let form = string_arg("error", args, 1)?;
                first_message(
                    form_errors.as_ref().and_then(|forms| forms.get(form)),
                    field,
                )
            }
        })
    });

    request = request.helper("url", |args: &[Value]| {
        Ok(Value::from(laravel::url::to(string_arg("url", args, 0)?)))
    });
    // Laravel's `asset(path)`. Laravel Rust serves `public/` at the site's root and has no
    // `ASSET_URL`, so an asset's URL is the path's URL, as Laravel's is without `ASSET_URL`.
    request = request.helper("asset", |args: &[Value]| {
        Ok(Value::from(laravel::url::to(string_arg("asset", args, 0)?)))
    });
    request = request.helper("config", move |args: &[Value]| {
        let key = string_arg("config", args, 0)?;
        if args.len() > 2 {
            return Err(format!(
                "`config` takes 1 or 2 arguments, not {}",
                args.len()
            ));
        }
        match (config.iter().find(|(name, _)| *name == key), args.get(1)) {
            (Some((_, value)), _) => Ok(value.clone()),
            (None, Some(default)) => Ok(default.clone()),
            (None, None) => Err(format!(
                "`config('{key}')` isn't available to templates; they can read {}. Pass other values from Rust, or give a default: `config('{key}', …)`",
                CONFIG_KEYS.join(", ")
            )),
        }
    });
    request = request.helper("vendor_asset", |args: &[Value]| {
        Ok(Value::from(laravel::url::vendor_asset(
            string_arg("vendor_asset", args, 0)?,
            string_arg("vendor_asset", args, 1)?,
        )))
    });

    request = request.helper("vite", |args: &[Value]| {
        let mut entries = Vec::new();
        for arg in args {
            match arg {
                Value::Str(entry) => entries.push(entry.to_string()),
                Value::List(items) => {
                    for item in items.iter() {
                        let Value::Str(entry) = item else {
                            return Err("`vite` expects entry paths as strings".to_owned());
                        };
                        entries.push(entry.to_string());
                    }
                }
                other => {
                    return Err(format!(
                        "`vite` expects entry paths, not {}",
                        other.type_name()
                    ));
                }
            }
        }
        Ok(Value::Html(Html::trusted(
            laravel::view::vite(entries).into_string(),
        )))
    });
    request = request.helper("vite_react_refresh", |_: &[Value]| {
        Ok(Value::Html(Html::trusted(
            laravel::view::vite_react_refresh().into_string(),
        )))
    });
    request = request.helper("csp_nonce", |_: &[Value]| {
        Ok(laravel::view::csp_nonce().map_or(Value::Null, Value::from))
    });
    request = request.helper("head", |_: &[Value]| {
        laravel::head::render()
            .map(|head| Value::Html(Html::trusted(head.into_string())))
            .map_err(|error| error.to_string())
    });

    request = request.helper("app_name", move |_: &[Value]| {
        Ok(Value::from(app_name.as_str()))
    });
    request.helper("app_url", move |_: &[Value]| {
        Ok(Value::from(app_url.as_str()))
    })
}
