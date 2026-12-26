//! Parley-vous's vocabulary: the `@parley_vous_*` directives Parley-vous declares in its own SDL,
//! interpreted into the [`model`](crate::model). This is the only place they get their meaning.
//!
//! Ported from flyingrobots/parley `scripts/sdl-to-json-schema.ts` at `c80771c`, where every rule
//! here was proven against Parley's 17 hand-written schemas.

use std::collections::{BTreeMap, HashSet};

use indexmap::IndexMap;
use serde_json::{Map, Value as Json};
use wesley_core::{Field as IrField, TypeDefinition, TypeKind, WesleyIR};

use crate::model::{
    Catalog, Field, IntegerConstraints, Message, Object, Payload, Rules, StringConstraints, Value,
    When,
};
use crate::Error;

/// The Wesley IR version this target reads.
pub const IR_VERSION: &str = "1.0.0";

/// The directive that carried a regular expression. It is refused, with the replacement named.
const REMOVED_PATTERN: &str = "parley_vous_pattern";

/// The only names `@parley_vous_format` accepts. Each is a format the Parley-vous core checks; this
/// generator only writes the name as JSON Schema `format` and adds no constraint of its own.
pub const FORMAT_NAMES: [&str; 7] = [
    "parley-vous-sha256",
    "parley-vous-code",
    "parley-vous-startup-code",
    "parley-vous-semver",
    "parley-vous-absolute-path",
    "parley-vous-relative-path",
    "json-pointer",
];

/// Every directive in Parley-vous's vocabulary, with the arguments it takes.
pub const DIRECTIVES: &[(&str, &[&str])] = &[
    ("parley_vous_message", &["id", "version", "title"]),
    ("parley_vous_payload", &[]),
    ("parley_vous_int64", &[]),
    ("parley_vous_scalar", &["json"]),
    ("parley_vous_optional", &[]),
    ("parley_vous_const", &["string", "int", "bool"]),
    ("parley_vous_message_ref", &[]),
    ("parley_vous_enum", &["values"]),
    ("parley_vous_open", &[]),
    ("parley_vous_closed", &[]),
    ("parley_vous_minLength", &["value"]),
    ("parley_vous_format", &["name"]),
    ("parley_vous_minimum", &["value"]),
    ("parley_vous_maximum", &["value"]),
    ("parley_vous_not_equal", &["int"]),
    ("parley_vous_minItems", &["value"]),
    ("parley_vous_maxItems", &["value"]),
    ("parley_vous_minProperties", &["value"]),
    ("parley_vous_exclusive", &["fields"]),
    ("parley_vous_any_non_empty", &["fields"]),
    (
        "parley_vous_when",
        &[
            "path",
            "equals",
            "guarded",
            "require",
            "forbidOtherwise",
            "set",
        ],
    ),
];

const ON_OBJECT: &[&str] = &[
    "parley_vous_message",
    "parley_vous_payload",
    "parley_vous_open",
    "parley_vous_closed",
    "parley_vous_exclusive",
    "parley_vous_any_non_empty",
    "parley_vous_when",
];
const ON_SCALAR: &[&str] = &["parley_vous_int64", "parley_vous_scalar"];

fn fail<T>(message: impl Into<String>) -> Result<T, Error> {
    Err(Error::Vocabulary(message.into()))
}

type Args = Map<String, Json>;

fn check_directive_args(name: &str, args: &Args, at: &str) -> Result<(), Error> {
    let known = DIRECTIVES
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(&[][..], |(_, a)| *a);
    for k in args.keys() {
        if !known.contains(&k.as_str()) {
            return fail(format!("{at}: @{name} has no argument {k}"));
        }
    }
    Ok(())
}

/// One directive's arguments; a directive with no arguments lowers to `true`. Repeats are refused.
fn arg(directives: &IndexMap<String, Json>, name: &str, at: &str) -> Result<Option<Args>, Error> {
    let Some(value) = directives.get(name) else {
        return Ok(None);
    };
    let args = match value {
        Json::Bool(true) => Map::new(),
        Json::Object(map) => map.clone(),
        Json::Array(_) => return fail(format!("{at}: @{name} is repeated")),
        other => return fail(format!("{at}: @{name} has an unreadable value {other}")),
    };
    check_directive_args(name, &args, at)?;
    Ok(Some(args))
}

/// Every occurrence of a repeatable directive's arguments, in declaration order.
fn args_list(
    directives: &IndexMap<String, Json>,
    name: &str,
    at: &str,
) -> Result<Vec<Args>, Error> {
    let Some(value) = directives.get(name) else {
        return Ok(Vec::new());
    };
    let items: Vec<Args> = match value {
        Json::Bool(true) => vec![Map::new()],
        Json::Object(map) => vec![map.clone()],
        Json::Array(list) => list
            .iter()
            .map(|item| match item {
                Json::Bool(true) => Ok(Map::new()),
                Json::Object(map) => Ok(map.clone()),
                other => fail(format!("{at}: @{name} has an unreadable value {other}")),
            })
            .collect::<Result<Vec<_>, _>>()?,
        other => return fail(format!("{at}: @{name} has an unreadable value {other}")),
    };
    for args in &items {
        check_directive_args(name, args, at)?;
    }
    Ok(items)
}

fn is_known(name: &str) -> bool {
    DIRECTIVES.iter().any(|(n, _)| *n == name)
}

fn string_arg(args: &Args, key: &str, at: &str) -> Result<String, Error> {
    match args.get(key) {
        Some(Json::String(s)) => Ok(s.clone()),
        _ => fail(format!("{at}: needs a string {key}")),
    }
}

fn u64_arg(args: &Args, key: &str, at: &str) -> Result<u64, Error> {
    args.get(key).and_then(Json::as_u64).map_or_else(
        || fail(format!("{at}: needs a non-negative integer {key}")),
        Ok,
    )
}

fn i64_arg(args: &Args, key: &str, at: &str) -> Result<i64, Error> {
    args.get(key)
        .and_then(Json::as_i64)
        .map_or_else(|| fail(format!("{at}: needs an integer {key}")), Ok)
}

fn names_arg(args: &Args, key: &str, at: &str) -> Result<Vec<String>, Error> {
    match args.get(key) {
        Some(Json::Array(items)) => items
            .iter()
            .map(|i| match i {
                Json::String(s) => Ok(s.clone()),
                _ => fail(format!("{at}: {key} holds names")),
            })
            .collect(),
        None => Ok(Vec::new()),
        _ => fail(format!("{at}: {key} is a list of names")),
    }
}

struct Context<'a> {
    types: BTreeMap<&'a str, &'a TypeDefinition>,
    objects: IndexMap<String, Object>,
    /// Object types being interpreted, outermost first, to refuse a cycle instead of recursing.
    visiting: Vec<String>,
    /// What kind of type the object types being interpreted are reached from.
    root: Root,
}

/// The kind of type an object type is reached from. Every message is interpreted before any
/// payload, so an object type a message reaches is checked as a message's, even when a payload
/// reaches it too.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Root {
    Message,
    Payload,
}

fn is_payload(t: &TypeDefinition) -> bool {
    t.directives.contains_key("parley_vous_payload")
}

struct Identity {
    id: String,
    version: String,
}

/// Interprets a Parley-vous SDL's IR into a [`Catalog`].
///
/// # Errors
///
/// [`Error::Vocabulary`] for anything the vocabulary cannot render faithfully, naming the type,
/// field and directive.
pub fn catalog(ir: &WesleyIR) -> Result<Catalog, Error> {
    if ir.version != IR_VERSION {
        return fail(format!(
            "IR version {}, but this target reads {IR_VERSION}",
            ir.version
        ));
    }
    check_placement(ir)?;
    let mut cx = Context {
        types: ir.types.iter().map(|t| (t.name.as_str(), t)).collect(),
        objects: IndexMap::new(),
        visiting: Vec::new(),
        root: Root::Message,
    };
    let mut messages = Vec::new();
    let mut seen = HashSet::new();
    for t in &ir.types {
        let Some(msg) = arg(&t.directives, "parley_vous_message", &t.name)? else {
            continue;
        };
        if is_payload(t) {
            return fail(format!(
                "{}: a type is a message or a payload, not both",
                t.name
            ));
        }
        let identity = Identity {
            id: string_arg(&msg, "id", &t.name)?,
            version: string_arg(&msg, "version", &t.name)?,
        };
        check_message_id(&t.name, &identity.id)?;
        check_message_version(&t.name, &identity.version)?;
        if !seen.insert(identity.id.clone()) {
            return fail(format!(
                "{}: message {} is declared twice",
                t.name, identity.id
            ));
        }
        let object = object(&mut cx, t, Some(&identity))?;
        cx.objects.insert(t.name.clone(), object);
        messages.push(Message {
            id: identity.id,
            version: identity.version,
            title: string_arg(&msg, "title", &t.name)?,
            object: t.name.clone(),
        });
    }
    let payloads = payloads(&mut cx, ir, &messages)?;
    cx.objects.sort_keys();
    Ok(Catalog {
        messages,
        payloads,
        objects: cx.objects,
    })
}

/// Interprets every `@parley_vous_payload` type, after every message (see [`Root`]). A payload is
/// an object type with no identity; it reaches the object types its fields reference, at any depth,
/// as a message does, and it may be reached from another payload.
fn payloads(
    cx: &mut Context<'_>,
    ir: &WesleyIR,
    messages: &[Message],
) -> Result<Vec<Payload>, Error> {
    cx.root = Root::Payload;
    let mut payloads: Vec<Payload> = Vec::new();
    for t in &ir.types {
        if arg(&t.directives, "parley_vous_payload", &t.name)?.is_none() {
            continue;
        }
        check_payload(t, messages, &payloads)?;
        ensure_object(cx, t)?;
        payloads.push(Payload {
            object: t.name.clone(),
        });
    }
    Ok(payloads)
}

/// A payload's name is a GraphQL name, so its schema file, `<Type>.schema.json`, is one path
/// component that cannot leave the output directory, whatever IR it came from. That file shares a
/// directory with every message's `<id>.schema.json` and every other payload's, and a
/// case-insensitive volume reads two names that differ only in case as one file, so neither may
/// equal another but for case. A payload has no `event` and no `_schema`, so it declares neither.
fn check_payload(
    t: &TypeDefinition,
    messages: &[Message],
    earlier: &[Payload],
) -> Result<(), Error> {
    if !is_graphql_name(&t.name) {
        return fail(format!(
            "payload {:?} is not a GraphQL name ([_A-Za-z][_0-9A-Za-z]*), so it cannot name a schema file",
            t.name
        ));
    }
    for f in &t.fields {
        if f.name == "event" || f.name == "_schema" {
            return fail(format!(
                "{}.{}: a payload has no {}; it is not a message",
                t.name, f.name, f.name
            ));
        }
    }
    let file = format!("{}.schema.json", t.name);
    for m in messages {
        if m.id == t.name {
            return fail(format!(
                "{}: the payload is named like the message id {}; their schema files would collide",
                t.name, m.id
            ));
        }
        if m.id.eq_ignore_ascii_case(&t.name) {
            return fail(format!(
                "{}: the payload's schema file {file} is the message {}'s file but for case, and a case-insensitive volume holds one of them",
                t.name, m.id
            ));
        }
    }
    for p in earlier {
        if p.object.eq_ignore_ascii_case(&t.name) {
            return fail(format!(
                "{}: the payload's schema file {file} is the payload {}'s file but for case, and a case-insensitive volume holds one of them",
                t.name, p.object
            ));
        }
    }
    Ok(())
}

/// The GraphQL Name grammar, `[_A-Za-z][_0-9A-Za-z]*`, checked by plain code.
fn is_graphql_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|b| b == b'_' || b.is_ascii_alphabetic())
        && bytes.all(|b| b == b'_' || b.is_ascii_alphanumeric())
}

/// A format name must be one of Parley-vous's. Checked in the scan of every type, so a type no
/// message reaches is held to it too, and again where a field is lowered.
fn check_format_name(format: &str, at: &str) -> Result<(), Error> {
    if FORMAT_NAMES.contains(&format) {
        Ok(())
    } else {
        fail(format!(
            "{at}: @parley_vous_format(name: {format:?}) is not a format of Parley-vous; the names are {}",
            FORMAT_NAMES.join(", ")
        ))
    }
}

fn is_parley_directive(name: &str) -> bool {
    name.starts_with("parley_vous_") || name.starts_with("parley_")
}

fn check_placement(ir: &WesleyIR) -> Result<(), Error> {
    for t in &ir.types {
        for name in t.directives.keys() {
            if !is_parley_directive(name) {
                continue;
            }
            if !is_known(name) {
                return fail(format!("{}: unknown directive @{name}", t.name));
            }
            let allowed = match t.kind {
                TypeKind::Object => ON_OBJECT,
                TypeKind::Scalar => ON_SCALAR,
                _ => &[],
            };
            if !allowed.contains(&name.as_str()) {
                return fail(format!(
                    "{}: @{name} does not belong on a {:?}",
                    t.name, t.kind
                ));
            }
        }
        for f in &t.fields {
            for name in f.directives.keys() {
                if name == REMOVED_PATTERN {
                    return fail(format!(
                        "{}.{}: @{REMOVED_PATTERN} is removed: Parley-vous allows no regular expression anywhere. Use @parley_vous_format(name:) with one of {}",
                        t.name,
                        f.name,
                        FORMAT_NAMES.join(", ")
                    ));
                }
                if !is_parley_directive(name) {
                    continue;
                }
                if !is_known(name) {
                    return fail(format!("{}.{}: unknown directive @{name}", t.name, f.name));
                }
                if name == "parley_vous_format" {
                    if let Some(format) = f.directives[name.as_str()]
                        .get("name")
                        .and_then(serde_json::Value::as_str)
                    {
                        check_format_name(format, &format!("{}.{}", t.name, f.name))?;
                    }
                }
                if ON_OBJECT.contains(&name.as_str()) || ON_SCALAR.contains(&name.as_str()) {
                    return fail(format!(
                        "{}.{}: @{name} does not belong on a field",
                        t.name, f.name
                    ));
                }
            }
        }
    }
    Ok(())
}

fn object(
    cx: &mut Context<'_>,
    t: &TypeDefinition,
    message: Option<&Identity>,
) -> Result<Object, Error> {
    let open = arg(&t.directives, "parley_vous_open", &t.name)?.is_some();
    let closed = arg(&t.directives, "parley_vous_closed", &t.name)?.is_some();
    if open == closed {
        return fail(format!(
            "{}: an object type carries exactly one of @parley_vous_open and @parley_vous_closed",
            t.name
        ));
    }
    let mut fields: Vec<Field> = Vec::new();
    for f in &t.fields {
        if fields.iter().any(|x| x.name == f.name) {
            return fail(format!("{}.{} is declared twice", t.name, f.name));
        }
        fields.push(field(cx, t, f, message)?);
    }
    let mut out = Object {
        name: t.name.clone(),
        description: t.description.clone(),
        open,
        fields,
        rules: Rules::default(),
    };
    out.rules = rules(cx, t, &out, message)?;
    Ok(out)
}

fn find_field<'f>(
    fields: &'f [Field],
    owner: &str,
    name: &str,
    rule: &str,
) -> Result<&'f Field, Error> {
    fields.iter().find(|f| f.name == name).map_or_else(
        || {
            fail(format!(
                "@{rule} names {owner}.{name}, which does not exist"
            ))
        },
        Ok,
    )
}

/// The single JSON type a value has, if it has one.
pub(crate) fn json_type(value: &Value) -> Option<&'static str> {
    match value {
        Value::String(_) => Some("string"),
        Value::Integer { .. } => Some("integer"),
        Value::Boolean => Some("boolean"),
        Value::JsonObject { .. } | Value::Object { .. } | Value::MessageRef { .. } => {
            Some("object")
        }
        Value::List { .. } => Some("array"),
        Value::Any | Value::Const { .. } | Value::StringEnum { .. } => None,
    }
}

fn rules(
    cx: &mut Context<'_>,
    t: &TypeDefinition,
    o: &Object,
    message: Option<&Identity>,
) -> Result<Rules, Error> {
    let mut rules = Rules::default();
    if let Some(a) = arg(&t.directives, "parley_vous_exclusive", &t.name)? {
        let names = names_arg(&a, "fields", &t.name)?;
        for n in &names {
            find_field(&o.fields, &t.name, n, "parley_vous_exclusive")?;
        }
        // `not` of all of them present is "at most one" only for two names.
        let [a_name, b_name] = <[String; 2]>::try_from(names.clone()).map_or_else(
            |_| {
                fail(format!(
                    "@parley_vous_exclusive on {} names {} fields; the rendering is exactly two",
                    t.name,
                    names.len()
                ))
            },
            Ok,
        )?;
        for n in [&a_name, &b_name] {
            if json_type(&find_field(&o.fields, &t.name, n, "parley_vous_exclusive")?.value)
                .is_none()
            {
                return fail(format!(
                    "@parley_vous_exclusive names {}.{n}, which has no single JSON type",
                    t.name
                ));
            }
        }
        if a_name == b_name {
            return fail(format!(
                "@parley_vous_exclusive on {} names {a_name} twice; it needs two different fields",
                t.name
            ));
        }
        rules.exclusive = Some([a_name, b_name]);
    }
    if let Some(a) = arg(&t.directives, "parley_vous_any_non_empty", &t.name)? {
        let names = names_arg(&a, "fields", &t.name)?;
        if names.is_empty() {
            return fail(format!(
                "@parley_vous_any_non_empty on {} names no fields; it needs at least one",
                t.name
            ));
        }
        for n in &names {
            let f = find_field(&o.fields, &t.name, n, "parley_vous_any_non_empty")?;
            if !matches!(f.value, Value::List { .. }) {
                return fail(format!(
                    "@parley_vous_any_non_empty names {}.{n}, which is not a list",
                    t.name
                ));
            }
        }
        rules.any_non_empty = Some(names);
    }
    for a in args_list(&t.directives, "parley_vous_when", &t.name)? {
        rules.when.push(when(cx, t, o, &a, message)?);
    }
    Ok(rules)
}

fn when(
    cx: &mut Context<'_>,
    t: &TypeDefinition,
    o: &Object,
    a: &Args,
    message: Option<&Identity>,
) -> Result<When, Error> {
    let path = names_arg(a, "path", &t.name)?;
    if path.is_empty() {
        return fail(format!(
            "{}: @parley_vous_when needs a non-empty path",
            t.name
        ));
    }
    let Some(Json::Bool(guarded)) = a.get("guarded") else {
        return fail(format!(
            "{}: @parley_vous_when needs guarded: true or false",
            t.name
        ));
    };
    // Walk the path; the last step is the trigger, and its parent holds the fields the rule names.
    let mut parent_fields: Vec<Field> = o.fields.clone();
    let mut parent_name = t.name.clone();
    for (i, step) in path.iter().enumerate() {
        let f = find_field(&parent_fields, &parent_name, step, "parley_vous_when")?.clone();
        if i + 1 < path.len() {
            let Value::Object { name, .. } = &f.value else {
                return fail(format!(
                    "@parley_vous_when path {}: {parent_name}.{step} is not an object",
                    path.join(".")
                ));
            };
            let def = *cx
                .types
                .get(name.as_str())
                .ok_or_else(|| Error::Vocabulary(format!("unknown type {name}")))?;
            ensure_object(cx, def)?;
            parent_fields = cx.objects[name.as_str()].fields.clone();
            parent_name = name.clone();
        }
    }
    let _ = message;
    let shape = |name: &str| -> Result<Value, Error> {
        Ok(
            find_field(&parent_fields, &parent_name, name, "parley_vous_when")?
                .value
                .clone(),
        )
    };
    let trigger = shape(path.last().map_or("", String::as_str))?;
    let equals = a.get("equals").cloned().unwrap_or(Json::Null);
    check_value(
        &equals,
        &trigger,
        &format!("@parley_vous_when on {}: equals", t.name),
    )?;

    let require = names_arg(a, "require", &t.name)?;
    let forbid_otherwise = matches!(a.get("forbidOtherwise"), Some(Json::Bool(true)));
    if forbid_otherwise && require.len() != 1 {
        return fail(format!("{}: @parley_vous_when forbidOtherwise forbids one required field; `not` of several would only forbid all of them together", t.name));
    }
    let set: IndexMap<String, Json> = match a.get("set") {
        None | Some(Json::Null) => IndexMap::new(),
        Some(Json::Object(m)) => m.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        Some(_) => return fail(format!("{}: @parley_vous_when set is an object", t.name)),
    };
    if require.is_empty() && set.is_empty() {
        return fail(format!(
            "{}: @parley_vous_when requires or sets nothing",
            t.name
        ));
    }
    for (i, n) in require.iter().enumerate() {
        if require[..i].contains(n) {
            return fail(format!("{}: @parley_vous_when requires {n} twice", t.name));
        }
    }
    for n in &require {
        shape(n)?;
    }
    for (n, v) in &set {
        check_value(
            v,
            &shape(n)?,
            &format!("@parley_vous_when on {}: set {n}", t.name),
        )?;
    }
    if forbid_otherwise && !set.is_empty() {
        return fail(format!(
            "{}: @parley_vous_when forbidOtherwise applies to required fields only",
            t.name
        ));
    }
    Ok(When {
        path,
        equals,
        guarded: *guarded,
        require,
        forbid_otherwise,
        set,
    })
}

/// A literal a rule compares with must be a value the field can hold.
fn check_value(v: &Json, field: &Value, at: &str) -> Result<(), Error> {
    let ok = match field {
        Value::Const { value } => v == value,
        Value::StringEnum { values, .. } => {
            v.as_str().is_some_and(|s| values.iter().any(|x| x == s))
        }
        Value::String(c) => match v.as_str() {
            Some(s) => {
                // A format is not checked here: the Parley-vous core checks formats, and this
                // generator has no regular expression to do it with.
                c.min_length.is_none_or(|m| s.chars().count() as u64 >= m)
            }
            None => false,
        },
        Value::Boolean => v.is_boolean(),
        Value::Integer { constraints: c, .. } => match v.as_i64() {
            Some(n) => {
                c.minimum.is_none_or(|m| n >= m)
                    && c.maximum.is_none_or(|m| n <= m)
                    && c.not_equal != Some(n)
            }
            None => false,
        },
        _ => false,
    };
    if ok {
        Ok(())
    } else {
        fail(format!("{at} is {v}, which the field cannot hold"))
    }
}

fn field(
    cx: &mut Context<'_>,
    t: &TypeDefinition,
    f: &IrField,
    message: Option<&Identity>,
) -> Result<Field, Error> {
    let at = format!("{}.{}", t.name, f.name);
    let d = &f.directives;
    let r = &f.r#type;
    let optional = arg(d, "parley_vous_optional", &at)?.is_some();
    if r.nullable && !optional {
        return fail(format!("{at} is nullable but not marked @parley_vous_optional; null is never a legal Parley-vous value, so an optional field is absent when unset"));
    }
    if !r.nullable && optional {
        return fail(format!("{at} is non-null and marked @parley_vous_optional"));
    }
    if r.list_wrappers.len() > 1 {
        return fail(format!(
            "{at}: a nested list type has no JSON Schema rendering here"
        ));
    }
    if r.is_list && r.list_item_nullable != Some(false) {
        return fail(format!("{at}: list items are never null"));
    }

    let defining: Vec<&str> = [
        "parley_vous_const",
        "parley_vous_message_ref",
        "parley_vous_enum",
    ]
    .into_iter()
    .filter(|n| d.contains_key(*n))
    .collect();
    if defining.len() > 1 {
        return fail(format!(
            "{at}: @{} and @{} both define the value; a field takes one",
            defining[0], defining[1]
        ));
    }
    let mut value = if let Some(lit) = arg(d, "parley_vous_const", &at)? {
        if lit.len() != 1 {
            return fail(format!(
                "{at}: @parley_vous_const takes exactly one of string, int, bool"
            ));
        }
        let (kind, literal) = lit
            .iter()
            .next()
            .map_or_else(|| unreachable!(), |(k, v)| (k.clone(), v.clone()));
        let fits = match kind.as_str() {
            "string" => r.base == "String" && literal.is_string(),
            "int" => r.base == "Int" && literal.is_i64(),
            "bool" => r.base == "Boolean" && literal.is_boolean(),
            _ => false,
        };
        if !fits || r.is_list {
            return fail(format!(
                "{at}: @parley_vous_const({kind}:) does not fit {}",
                r.base
            ));
        }
        Value::Const { value: literal }
    } else if arg(d, "parley_vous_message_ref", &at)?.is_some() {
        let Some(identity) = message else {
            return fail(format!("{at}: @parley_vous_message_ref outside a message"));
        };
        if r.is_list {
            return fail(format!(
                "{at}: @parley_vous_message_ref needs a single object, not a list"
            ));
        }
        message_ref(cx, &at, &r.base, identity)?
    } else if let Some(e) = arg(d, "parley_vous_enum", &at)? {
        if r.base != "String" || r.is_list {
            return fail(format!(
                "{at}: @parley_vous_enum is for a String field whose values are not GraphQL names"
            ));
        }
        Value::StringEnum {
            values: names_arg(&e, "values", &at)?,
            type_name: None,
        }
    } else {
        let item = base(cx, &at, &r.base)?;
        if r.is_list {
            Value::List {
                item: Box::new(item),
                min_items: None,
                max_items: None,
            }
        } else {
            item
        }
    };

    // A string or integer constraint on a list field constrains its items; a list constraint, the list.
    let is_list = matches!(value, Value::List { .. });
    {
        let target = match &mut value {
            Value::List { item, .. } => item.as_mut(),
            other => other,
        };
        for (name, key) in [
            ("parley_vous_minLength", "value"),
            ("parley_vous_format", "name"),
        ] {
            let Some(c) = arg(d, name, &at)? else {
                continue;
            };
            let Value::String(sc) = target else {
                return fail(format!("{at}: @{name} needs a string"));
            };
            set_string_constraint(sc, name, &c, key, &at)?;
        }
        for name in ["parley_vous_minimum", "parley_vous_maximum"] {
            let Some(c) = arg(d, name, &at)? else {
                continue;
            };
            let Value::Integer { constraints, .. } = target else {
                return fail(format!("{at}: @{name} needs an integer"));
            };
            let v = i64_arg(&c, "value", &at)?;
            if name == "parley_vous_minimum" {
                constraints.minimum = Some(v);
            } else {
                constraints.maximum = Some(v);
            }
        }
        if let Some(c) = arg(d, "parley_vous_not_equal", &at)? {
            let Value::Integer { constraints, .. } = target else {
                return fail(format!(
                    "{at}: @parley_vous_not_equal(int:) needs an integer field"
                ));
            };
            constraints.not_equal = Some(i64_arg(&c, "int", &at)?);
        }
    }
    for name in ["parley_vous_minItems", "parley_vous_maxItems"] {
        let Some(c) = arg(d, name, &at)? else {
            continue;
        };
        let Value::List {
            min_items,
            max_items,
            ..
        } = &mut value
        else {
            return fail(format!("{at}: @{name} needs a list"));
        };
        let v = u64_arg(&c, "value", &at)?;
        if name == "parley_vous_minItems" {
            *min_items = Some(v);
        } else {
            *max_items = Some(v);
        }
    }
    if let Some(c) = arg(d, "parley_vous_minProperties", &at)? {
        let v = u64_arg(&c, "value", &at)?;
        match &mut value {
            Value::Object { min_properties, .. } | Value::JsonObject { min_properties }
                if !is_list =>
            {
                *min_properties = Some(v);
            }
            _ => return fail(format!("{at}: @parley_vous_minProperties needs an object")),
        }
    }
    Ok(Field {
        name: f.name.clone(),
        description: f.description.clone(),
        required: !r.nullable,
        value,
    })
}

fn set_string_constraint(
    sc: &mut StringConstraints,
    name: &str,
    c: &Args,
    key: &str,
    at: &str,
) -> Result<(), Error> {
    match name {
        "parley_vous_minLength" => sc.min_length = Some(u64_arg(c, key, at)?),
        _ => {
            let format = string_arg(c, key, at)?;
            check_format_name(&format, at)?;
            sc.format = Some(format);
        }
    }
    Ok(())
}

/// `_schema`: a closed `{id, version}` pinned by literal to the enclosing message's identity.
fn message_ref(
    cx: &mut Context<'_>,
    at: &str,
    base: &str,
    identity: &Identity,
) -> Result<Value, Error> {
    let Some(def) = cx
        .types
        .get(base)
        .copied()
        .filter(|t| t.kind == TypeKind::Object)
    else {
        return fail(format!(
            "{at}: @parley_vous_message_ref needs an object type"
        ));
    };
    if is_payload(def) {
        return fail(format!(
            "{at}: a message cannot nest the payload type {}; a payload is not protocol",
            def.name
        ));
    }
    let names: Vec<&str> = def.fields.iter().map(|f| f.name.as_str()).collect();
    if names != ["id", "version"]
        || arg(&def.directives, "parley_vous_closed", &def.name)?.is_none()
    {
        return fail(format!(
            "{at}: @parley_vous_message_ref needs a closed type of exactly id and version, not {}({})",
            def.name,
            names.join(",")
        ));
    }
    for f in &def.fields {
        if f.r#type.base != "String"
            || f.r#type.is_list
            || f.r#type.nullable
            || !f.directives.is_empty()
        {
            return fail(format!("{}.{} must be a bare String!", def.name, f.name));
        }
    }
    ensure_object(cx, def)?;
    Ok(Value::MessageRef {
        object: def.name.clone(),
        id: identity.id.clone(),
        version: identity.version.clone(),
    })
}

fn ensure_object(cx: &mut Context<'_>, def: &TypeDefinition) -> Result<(), Error> {
    if cx.objects.contains_key(&def.name) {
        return Ok(());
    }
    if let Some(start) = cx.visiting.iter().position(|n| *n == def.name) {
        let mut cycle = cx.visiting[start..].to_vec();
        cycle.push(def.name.clone());
        return fail(format!(
            "{}: the object types form a cycle ({}), which has no inline JSON Schema rendering",
            def.name,
            cycle.join(" -> ")
        ));
    }
    cx.visiting.push(def.name.clone());
    let o = object(cx, def, None);
    cx.visiting.pop();
    cx.objects.insert(def.name.clone(), o?);
    Ok(())
}

fn base(cx: &mut Context<'_>, at: &str, name: &str) -> Result<Value, Error> {
    match name {
        "String" => return Ok(Value::String(StringConstraints::default())),
        "Boolean" => return Ok(Value::Boolean),
        "Int" => {
            return Ok(Value::Integer {
                bits: 32,
                constraints: IntegerConstraints::default(),
            })
        }
        _ => {}
    }
    let Some(t) = cx.types.get(name).copied() else {
        return fail(format!("{at}: unknown type {name}"));
    };
    match t.kind {
        TypeKind::Enum => Ok(Value::StringEnum {
            values: t.enum_values.clone(),
            type_name: Some(t.name.clone()),
        }),
        TypeKind::Object => {
            if t.directives.contains_key("parley_vous_message") {
                return fail(format!("{at}: a message type {name} cannot be nested"));
            }
            if is_payload(t) && cx.root == Root::Message {
                return fail(format!(
                    "{at}: a message cannot nest the payload type {name}; a payload is not protocol"
                ));
            }
            // A payload's description renders on its own declaration.
            if t.description.is_some() && !is_payload(t) {
                return fail(format!("{name}: a nested type's description renders nowhere; describe the field that uses it"));
            }
            ensure_object(cx, t)?;
            Ok(Value::Object {
                name: name.to_string(),
                min_properties: None,
            })
        }
        TypeKind::Scalar => {
            if arg(&t.directives, "parley_vous_int64", name)?.is_some() {
                return Ok(Value::Integer {
                    bits: 64,
                    constraints: IntegerConstraints::default(),
                });
            }
            match arg(&t.directives, "parley_vous_scalar", name)?
                .as_ref()
                .and_then(|a| a.get("json"))
                .and_then(Json::as_str)
            {
                Some("any") => Ok(Value::Any),
                Some("object") => Ok(Value::JsonObject { min_properties: None }),
                _ => fail(format!("{at}: scalar {name} declares no JSON kind (@parley_vous_int64, or @parley_vous_scalar(json: \"any\" | \"object\"))")),
            }
        }
        other => fail(format!(
            "{at}: {other:?} {name} has no JSON Schema rendering here"
        )),
    }
}

/// A message version is `MAJOR.MINOR.PATCH` (spec §4.5): three decimal numbers, with no sign and
/// no leading zero. It is then one path component, so it cannot move a `$id` outside its base.
fn check_message_version(type_name: &str, version: &str) -> Result<(), Error> {
    let numbers: Vec<&str> = version.split('.').collect();
    let valid = numbers.len() == 3
        && numbers.iter().all(|n| {
            !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit())
                && (n.len() == 1 || !n.starts_with('0'))
                && n.parse::<u64>().is_ok()
        });
    if valid {
        Ok(())
    } else {
        fail(format!(
            "{type_name}: message version {version:?} is not MAJOR.MINOR.PATCH"
        ))
    }
}

/// A message id names a file (`<id>.schema.json`), so it must be one safe path component.
fn check_message_id(type_name: &str, id: &str) -> Result<(), Error> {
    let safe = !id.is_empty()
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if safe {
        Ok(())
    } else {
        fail(format!(
            "{type_name}: message id {id:?} is not one path component of letters, digits, '.', '_' and '-' that does not start with '.'"
        ))
    }
}
