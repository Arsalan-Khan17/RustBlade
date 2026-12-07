//! `@can`, `@cannot`, `@canany`, `@auth` and `@guest`: the answers the application's
//! authorization gave in Rust, for templates to test.
//!
//! Blade asks Laravel's gate while it renders. Rust policies are typed, and in Laravel Rust
//! asynchronous (`request.can(PostPolicy::update, &post).await`), while templates render
//! synchronously, so the application asks before rendering and passes the answers in a
//! [`Gate`]. A template that asks something the gate wasn't told is an error, never a silent
//! "no" or "yes".

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{Map, Value};

/// The variable templates read the gate from.
///
/// ```
/// use rustblade::{GATE_VARIABLE, Gate, RenderRequest};
///
/// // `RenderRequest::gate` shares the gate under this name; templates don't use it directly.
/// assert_eq!(GATE_VARIABLE, "__gate");
/// let request = RenderRequest::view("home").gate(&Gate::new().authenticated(true));
/// ```
pub const GATE_VARIABLE: &str = "__gate";

/// What the application's authorization said, for `@can`/`@cannot`/`@canany` and
/// `@auth`/`@guest` (Blade's authorization directives).
///
/// ```
/// use rustblade::{Gate, RenderRequest, RustBlade};
///
/// # #[derive(serde::Serialize)] struct Post { id: i64 }
/// let post = Post { id: 7 };
/// // In a Laravel Rust handler: `request.authenticated().await?` and
/// // `request.can(PostPolicy::update, &post).await?`.
/// let gate = Gate::new()
///     .authenticated(true)
///     .check("update", &post, true)
///     .check("delete", &post, false);
///
/// let mut data = rustblade::Map::new();
/// data.insert("post", rustblade::to_value(&post).unwrap());
/// let engine = RustBlade::builder().build();
/// let html = engine.render_with(
///     RenderRequest::source(
///         "page",
///         "@auth signed in @endauth @can('update', post) edit @endcan @cannot('delete', post) no delete @endcannot",
///     )
///     .data(data)
///     .gate(&gate),
/// )?;
/// assert_eq!(html, " signed in   edit   no delete ");
/// # Ok::<(), rustblade::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Gate {
    authenticated: Option<bool>,
    guards: BTreeMap<String, bool>,
    abilities: Vec<Check>,
}

#[derive(Clone, Debug)]
struct Check {
    ability: String,
    arguments: Vec<Value>,
    allowed: bool,
}

impl Gate {
    /// A gate that knows nothing yet.
    ///
    /// ```
    /// use rustblade::{Gate, RenderRequest, RustBlade};
    ///
    /// // A template that asks a gate something it wasn't told fails, never a silent "no".
    /// let engine = RustBlade::builder().build();
    /// let request = RenderRequest::source("page", "@auth yes @endauth").gate(&Gate::new());
    /// assert!(engine.render_with(request).is_err());
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a user is signed in, for `@auth` and `@guest`.
    ///
    /// ```
    /// use rustblade::{Gate, RenderRequest, RustBlade};
    ///
    /// let engine = RustBlade::builder().build();
    /// let html = engine.render_with(
    ///     RenderRequest::source("nav", "@auth Account @else Log in @endauth")
    ///         .gate(&Gate::new().authenticated(true)),
    /// )?;
    /// assert_eq!(html, " Account ");
    /// # Ok::<(), rustblade::Error>(())
    /// ```
    #[must_use]
    pub const fn authenticated(mut self, authenticated: bool) -> Self {
        self.authenticated = Some(authenticated);
        self
    }

    /// Whether a user is signed in with `guard`, for `@auth('admin')` and `@guest('admin')`.
    ///
    /// ```
    /// use rustblade::{Gate, RenderRequest, RustBlade};
    ///
    /// let gate = Gate::new().authenticated(true).guard("admin", false);
    /// let engine = RustBlade::builder().build();
    /// let html = engine.render_with(
    ///     RenderRequest::source("nav", "@auth('admin') Admin @endauth @guest('admin') Staff only @endguest")
    ///         .gate(&gate),
    /// )?;
    /// assert_eq!(html, "  Staff only ");
    /// # Ok::<(), rustblade::Error>(())
    /// ```
    #[must_use]
    pub fn guard(mut self, guard: impl Into<String>, authenticated: bool) -> Self {
        self.guards.insert(guard.into(), authenticated);
        self
    }

    /// The answer for `@can(ability, arguments)`. `arguments` is what the template passes: one
    /// value, a list or tuple of them, or `()`; a model is matched by its serialized fields.
    ///
    /// ```
    /// use rustblade::{Gate, Map, RenderRequest, RustBlade, to_value};
    ///
    /// #[derive(serde::Serialize)]
    /// struct Post {
    ///     id: i64,
    /// }
    ///
    /// let post = Post { id: 7 };
    /// let gate = Gate::new()
    ///     .check("update", &post, true)
    ///     .check("create", (), false);
    ///
    /// let mut data = Map::new();
    /// data.insert("post", to_value(&post).unwrap());
    /// let engine = RustBlade::builder().build();
    /// let html = engine.render_with(
    ///     RenderRequest::source("p", "@can('update', post) Edit @endcan @cannot('create') No new posts @endcannot")
    ///         .data(data)
    ///         .gate(&gate),
    /// )?;
    /// assert_eq!(html, " Edit   No new posts ");
    /// # Ok::<(), rustblade::Error>(())
    /// ```
    ///
    /// # Panics
    ///
    /// Panics if `arguments` can't be serialized.
    #[must_use]
    pub fn check(
        mut self,
        ability: impl Into<String>,
        arguments: impl Serialize,
        allowed: bool,
    ) -> Self {
        let arguments = wrap(crate::to_value(&arguments).expect("gate arguments must serialize"));
        self.abilities.push(Check {
            ability: ability.into(),
            arguments,
            allowed,
        });
        self
    }

    /// `check(ability, arguments, true)`.
    ///
    /// ```
    /// use rustblade::Gate;
    ///
    /// let gate = Gate::new().allow("viewReports", ());
    /// ```
    #[must_use]
    pub fn allow(self, ability: impl Into<String>, arguments: impl Serialize) -> Self {
        self.check(ability, arguments, true)
    }

    /// `check(ability, arguments, false)`.
    ///
    /// ```
    /// use rustblade::Gate;
    ///
    /// let gate = Gate::new().deny("delete", ["post", "7"]);
    /// ```
    #[must_use]
    pub fn deny(self, ability: impl Into<String>, arguments: impl Serialize) -> Self {
        self.check(ability, arguments, false)
    }
}

// Written out rather than derived, so `rustblade` doesn't need `serde`'s derive macros.
impl Serialize for Gate {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut gate = serializer.serialize_struct("Gate", 3)?;
        if let Some(authenticated) = self.authenticated {
            gate.serialize_field("authenticated", &authenticated)?;
        } else {
            gate.skip_field("authenticated")?;
        }
        gate.serialize_field("guards", &self.guards)?;
        gate.serialize_field("abilities", &self.abilities)?;
        gate.end()
    }
}

impl Serialize for Check {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut check = serializer.serialize_struct("Check", 3)?;
        check.serialize_field("ability", &self.ability)?;
        check.serialize_field("arguments", &self.arguments)?;
        check.serialize_field("allowed", &self.allowed)?;
        check.end()
    }
}

/// Laravel's `Arr::wrap` for a gate's arguments.
fn wrap(arguments: Value) -> Vec<Value> {
    match arguments {
        Value::Null => Vec::new(),
        Value::List(items) => items.to_vec(),
        other => vec![other],
    }
}

fn field<'a>(gate: &'a Map, key: &str) -> Option<&'a Value> {
    gate.get(key)
}

/// `@gate(kind, gate, args…)`: the test of `@can`, `@cannot`, `@canany`, `@auth` and `@guest`
/// on a gate as templates see it (a map).
pub(crate) fn test(args: &[Value]) -> Result<Value, String> {
    let [Value::Str(kind), gate, rest @ ..] = args else {
        return Err("the gate test takes a kind and a gate".to_owned());
    };
    let Value::Map(gate) = gate else {
        return Err(format!(
            "`@{kind}` needs the request's gate: pass a `rustblade::Gate` with `RenderRequest::gate` (or `rustblade_laravel::share_gate` in Laravel Rust)"
        ));
    };
    let allowed = match &**kind {
        "auth" | "guest" => {
            let known = match rest.first() {
                None => field(gate, "authenticated"),
                Some(Value::Str(guard)) => match field(gate, "guards") {
                    Some(Value::Map(guards)) => guards.get(guard),
                    _ => None,
                },
                Some(other) => {
                    return Err(format!(
                        "`@{kind}` takes a guard name, not {}",
                        other.type_name()
                    ));
                }
            };
            let Some(Value::Bool(authenticated)) = known else {
                return Err(match rest.first() {
                    None => format!(
                        "`@{kind}`: the gate doesn't say whether the user is signed in; set `Gate::authenticated`"
                    ),
                    Some(_) => format!(
                        "`@{kind}(…)`: the gate doesn't say whether the user is signed in with that guard; set `Gate::guard`"
                    ),
                });
            };
            if &**kind == "auth" {
                *authenticated
            } else {
                !authenticated
            }
        }
        "can" | "cannot" | "canany" => {
            let abilities: Vec<&str> = match rest.first() {
                Some(Value::Str(ability)) => vec![ability],
                Some(Value::List(items)) if &**kind == "canany" => items
                    .iter()
                    .map(|item| match item {
                        Value::Str(ability) => Ok(&**ability),
                        other => Err(format!(
                            "`@canany` takes ability names, not {}",
                            other.type_name()
                        )),
                    })
                    .collect::<Result<_, _>>()?,
                _ => return Err(format!("`@{kind}` takes an ability name first")),
            };
            let arguments = wrap(rest.get(1).cloned().unwrap_or(Value::Null));
            let mut any = false;
            for ability in abilities {
                any |= answer(gate, ability, &arguments)?;
            }
            if &**kind == "cannot" { !any } else { any }
        }
        other => return Err(format!("unknown gate test `{other}`")),
    };
    Ok(Value::Bool(allowed))
}

/// The gate's answer for one ability and its arguments.
fn answer(gate: &Map, ability: &str, arguments: &[Value]) -> Result<bool, String> {
    let checks = match field(gate, "abilities") {
        Some(Value::List(checks)) => checks.as_slice(),
        _ => &[],
    };
    for check in checks {
        let Value::Map(check) = check else { continue };
        let same_ability = matches!(check.get("ability"), Some(Value::Str(a)) if &**a == ability);
        let same_arguments = match check.get("arguments") {
            Some(Value::List(checked)) => {
                checked.len() == arguments.len()
                    && checked.iter().zip(arguments).all(|(a, b)| a.equals(b))
            }
            _ => arguments.is_empty(),
        };
        if same_ability && same_arguments {
            return Ok(matches!(check.get("allowed"), Some(Value::Bool(true))));
        }
    }
    Err(format!(
        "the gate wasn't asked about `{ability}` with these arguments in Rust, so the template can't know: add `Gate::check(\"{ability}\", …)` before rendering"
    ))
}
