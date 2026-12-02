//! Rust data to template values.

use std::collections::BTreeMap;

use rustblade::{Context, Html, Map, Value, context, to_value};
use serde::Serialize;

#[test]
fn the_macro_takes_variables_pairs_and_string_names() {
    let users = vec!["Ada"];
    let r#type = "admin";
    let context = context! { users, title => "Users", "page-title" => "All", r#type };
    assert_eq!(context.get("title"), Some(&Value::from("Users")));
    assert_eq!(context.get("page-title"), Some(&Value::from("All")));
    assert_eq!(context.get("type"), Some(&Value::from("admin")));
    assert_eq!(
        context.get("users"),
        Some(&Value::from(vec![Value::from("Ada")]))
    );
    assert!(context! {}.is_empty());
    assert!(Context::new().is_empty());
}

#[test]
fn structs_become_maps_in_field_order() {
    #[derive(Serialize)]
    struct User {
        name: &'static str,
        age: u8,
        tags: Vec<&'static str>,
        nickname: Option<&'static str>,
    }
    let value = to_value(&User {
        name: "Ada",
        age: 36,
        tags: vec!["math"],
        nickname: None,
    })
    .unwrap();
    let Value::Map(map) = value else {
        panic!("expected a map")
    };
    let keys: Vec<&str> = map.keys().map(|key| &**key).collect();
    assert_eq!(keys, ["name", "age", "tags", "nickname"]);
    assert_eq!(map["age"], Value::Int(36));
    assert_eq!(map["nickname"], Value::Null);
}

#[test]
fn numbers_are_converted_without_surprises() {
    assert_eq!(to_value(&7u64).unwrap(), Value::Int(7));
    assert_eq!(to_value(&u64::MAX).unwrap(), Value::Float(u64::MAX as f64));
    assert_eq!(to_value(&-5i128).unwrap(), Value::Int(-5));
    assert_eq!(to_value(&1.5f32).unwrap(), Value::Float(1.5));
    assert_eq!(to_value(&'x').unwrap(), Value::from("x"));
}

#[test]
fn enums_follow_serde_conventions() {
    #[derive(Serialize)]
    enum Role {
        Admin,
        Guest(u8),
        Member { since: u16 },
    }
    assert_eq!(to_value(&Role::Admin).unwrap(), Value::from("Admin"));
    let Value::Map(guest) = to_value(&Role::Guest(3)).unwrap() else {
        panic!()
    };
    assert_eq!(guest["Guest"], Value::Int(3));
    let Value::Map(member) = to_value(&Role::Member { since: 2020 }).unwrap() else {
        panic!()
    };
    let Value::Map(fields) = &member["Member"] else {
        panic!()
    };
    assert_eq!(fields["since"], Value::Int(2020));
}

#[test]
fn integer_map_keys_become_strings_and_others_are_rejected() {
    let Value::Map(map) = to_value(&BTreeMap::from([(1, "one")])).unwrap() else {
        panic!()
    };
    assert_eq!(map["1"], Value::from("one"));
    assert!(to_value(&BTreeMap::from([((1, 2), 3)])).is_err());
}

#[test]
fn html_stays_trusted_through_serialization() {
    assert_eq!(
        to_value(&Html::trusted("<b>x</b>")).unwrap(),
        Value::Html(Html::trusted("<b>x</b>"))
    );
    let Value::Map(map) = to_value(&context! { body => Html::trusted("<b>x</b>") }).unwrap() else {
        panic!()
    };
    assert!(matches!(map["body"], Value::Html(_)));
}

/// Mimics how serde_json serializes a number when its `arbitrary_precision` feature is on,
/// which Laravel Rust enables (docs/RESEARCH.md §1.1, trap 1).
struct ArbitraryPrecision(&'static str);

impl Serialize for ArbitraryPrecision {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut number = serializer.serialize_struct("$serde_json::private::Number", 1)?;
        number.serialize_field("$serde_json::private::Number", self.0)?;
        number.end()
    }
}

#[test]
fn serde_json_arbitrary_precision_numbers_become_numbers() {
    assert_eq!(to_value(&ArbitraryPrecision("42")).unwrap(), Value::Int(42));
    assert_eq!(
        to_value(&ArbitraryPrecision("-1.25")).unwrap(),
        Value::Float(-1.25)
    );
    assert_eq!(
        to_value(&ArbitraryPrecision("18446744073709551616")).unwrap(),
        Value::Float(18_446_744_073_709_551_616.0)
    );
}

#[test]
fn values_round_trip_through_to_value() {
    let mut map = Map::new();
    map.insert("a".into(), Value::from(vec![Value::Int(1), Value::Null]));
    map.insert("b".into(), Value::Html(Html::trusted("<i>")));
    let value = Value::from(map);
    assert_eq!(to_value(&value).unwrap(), value);
}
