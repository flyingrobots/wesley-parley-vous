//! A tool's message bindings in TypeScript (flyingrobots/wesley-parley-vous#1), rendered from the
//! [`model`](crate::model) as an swc syntax tree and printed by swc's code generator.
//!
//! They are written against the public surface of Parley-vous's `parley-vous/write` and
//! `parley-vous/read`, never its internals, so they survive the package becoming a thin API over
//! the Rust core. For each message (types come from the module [`typescript::render`] writes):
//!
//! - a tool-owned message (its id is outside `parley-vous.`) gets `<name>Schema`, its JSON Schema as
//!   an object, and `<name>Emits`, the `EmittedType` for `defineTool`'s `emits`, so the id, the
//!   version and the schema are written once, in the SDL;
//! - a tool-owned message gets `emit<Name>(run, fields)`: the fields are the message's own, without
//!   the envelope the writer fills (`t`, `seq`, `run`, `_schema`) and the constants the function
//!   fills (`event`), and it calls `run.result` with the message's identity;
//! - every message gets `read<Name>(line)`: the `_schema` pair and the `event` are checked, and the
//!   result is the typed message or a typed refusal. The body of the line is not validated: the
//!   reader says which message a line claims to be, not that it is a valid one.
//!
//! [`typescript::render`]: crate::typescript::render

use std::collections::BTreeSet;

use swc_atoms::{Atom, Wtf8Atom};
use swc_common::comments::{Comment, CommentKind, Comments, SingleThreadedComments};
use swc_common::sync::Lrc;
use swc_common::{BytePos, SourceMap, Span, SyntaxContext, DUMMY_SP};
use swc_ecma_ast as ast;
use swc_ecma_codegen::text_writer::JsWriter;
use swc_ecma_codegen::{Config, Emitter};

use crate::json_schema;
use crate::model::{Catalog, Field, Message, Object, Value};
use crate::Error;

/// A message id with this prefix is the protocol's: the writer owns its lines.
const PROTOCOL_PREFIX: &str = "parley-vous.";

/// Fields every line carries and the writer fills, so no emit function takes them.
/// The envelope fields every line carries and the writer stamps.
const STAMPED: [&str; 4] = ["t", "seq", "run", "_schema"];

/// The helper every emit function reads its fields through.
const GIVEN: &str = "givenField";

const WRITER_OWNED: [&str; 3] = ["t", "seq", "run"];

/// Renders the module. `types_module` is the specifier the message types are imported from, the
/// module [`typescript::render`](crate::typescript::render) wrote.
///
/// # Errors
///
/// [`Error::Render`] when two generated names collide, a name is not a TypeScript identifier, or a
/// schema holds a number TypeScript cannot hold exactly.
pub fn render(catalog: &Catalog, types_module: &str) -> Result<String, Error> {
    let plans = catalog
        .messages
        .iter()
        .enumerate()
        .map(|(index, m)| Plan::new(catalog, m, index))
        .collect::<Result<Vec<_>, _>>()?;
    if plans.is_empty() {
        return Ok(String::new());
    }
    check_names(&plans)?;
    let any_emit = plans.iter().any(|p| p.tool_owned);

    let mut items = Vec::new();
    items.push(import(
        "parley-vous/read",
        false,
        &[("schemaRef", false), ("SchemaRef", true)],
    ));
    if any_emit {
        items.push(import(
            "parley-vous/write",
            true,
            &[("EmittedType", false), ("Run", false)],
        ));
    }
    items.push(import_aliased(
        types_module,
        &plans
            .iter()
            .map(|p| (p.name.as_str(), p.alias.as_str()))
            .collect::<Vec<_>>(),
    ));

    items.push(export_type("ReadRefusal", None, refusal_type()));
    items.push(export_type(
        "Read",
        Some("T"),
        union(vec![
            object_type(&[("ok", lit_bool(true)), ("value", type_ref("T", vec![]))]),
            object_type(&[
                ("ok", lit_bool(false)),
                ("refusal", type_ref("ReadRefusal", vec![])),
            ]),
        ]),
    ));

    if plans.iter().any(|p| p.tool_owned && p.has_fields()) {
        items.push(given_function());
    }

    // Each schema is built once, and not at all for a catalog of protocol messages alone.
    let documents: std::collections::HashMap<String, json_schema::Document> = if any_emit {
        json_schema::documents(catalog)
            .into_iter()
            .map(|d| (d.id.clone(), d))
            .collect()
    } else {
        std::collections::HashMap::new()
    };

    for (plan, message) in plans.iter().zip(&catalog.messages) {
        if plan.tool_owned {
            let document = documents
                .get(&plan.id)
                .ok_or_else(|| Error::Render(format!("no schema for {}", plan.id)))?;
            items.push(export_const(
                &plan.schema_const,
                Some(record_of_unknown()),
                json_expr(&document.value)?,
            ));
            items.push(export_const(
                &plan.emits_const,
                Some(type_ref("EmittedType", vec![])),
                object_expr(vec![
                    kv("id", str_expr(&plan.id)),
                    kv("version", str_expr(&plan.version)),
                    kv("schema", ident_expr(&plan.schema_const)),
                ]),
            ));
            if plan.has_fields() {
                items.push(export_type(&plan.fields_type, None, fields_type(plan)));
            }
            items.push(emit_function(plan));
        }
        items.push(read_function(plan, message)?);
    }

    print(&items, types_module)
}

/// What the generator needs to know about one message.
enum Part {
    /// A constant the function writes.
    Filled(String, ast::Expr),
    /// A field the author gives, and whether it may be absent.
    Given(String, bool),
}

struct Plan {
    name: String,
    id: String,
    version: String,
    tool_owned: bool,
    /// The values `event` may take: its constant, or the members of its enum.
    events: Vec<String>,
    /// Whether `event` is an optional enum in the SDL: the parameter must still require it.
    event_optional: bool,
    /// What each field of the payload is, in field order: filled by the function, or given.
    payload: Vec<Part>,
    /// The keys the emit function's fields leave out and forbid, in field order.
    omitted: Vec<String>,
    /// Whether any field is left for the author to give.
    remaining: usize,
    schema_const: String,
    emits_const: String,
    fields_type: String,
    /// The local name of the message's type: the type is imported under it, so a message named
    /// like a global TypeScript type (`Omit`, `Pick`, `Required`) shadows nothing here.
    alias: String,
    emit_fn: String,
    read_fn: String,
}

impl Plan {
    fn new(catalog: &Catalog, message: &Message, index: usize) -> Result<Self, Error> {
        let object = catalog.objects.get(&message.object).ok_or_else(|| {
            Error::Render(format!(
                "message {}: its object type is not in the catalog",
                message.object
            ))
        })?;
        let mut events = None;
        let mut event_optional = false;
        let mut payload = Vec::new();
        let mut omitted = Vec::new();
        let mut remaining = 0;
        for field in &object.fields {
            check_writer_field(
                &message.object,
                field,
                !message.id.starts_with(PROTOCOL_PREFIX),
            )?;
            match classify(field) {
                Role::EventConst(value) => {
                    events = Some(vec![value.clone()]);
                    payload.push(Part::Filled(field.name.clone(), str_expr(&value)));
                    omitted.push(field.name.clone());
                }
                Role::EventEnum(values, required) => {
                    event_optional = !required;
                    events = Some(values);
                    payload.push(Part::Given(field.name.clone(), false));
                    remaining += 1;
                }
                Role::Filled(expr) => {
                    payload.push(Part::Filled(field.name.clone(), expr));
                    omitted.push(field.name.clone());
                }
                Role::WriterOwned => omitted.push(field.name.clone()),
                Role::Given => {
                    payload.push(Part::Given(field.name.clone(), !field.required));
                    remaining += 1;
                }
            }
        }
        let events = events.ok_or_else(|| {
            Error::Render(format!(
                "message {}: `event` must be a string constant or an enum of strings, so the emit function can name it and the reader can check it",
                message.object
            ))
        })?;
        if events.iter().any(String::is_empty) {
            return Err(Error::Render(format!(
                "message {}: `event` allows an empty name, which the writer refuses; every event must be a non-empty string",
                message.object
            )));
        }
        refuse_rules_that_forbid_event(
            &message.object,
            object,
            !message.id.starts_with(PROTOCOL_PREFIX),
        )?;
        let name = &message.object;
        let lower = lower_first(name);
        Ok(Self {
            name: name.clone(),
            id: message.id.clone(),
            version: message.version.clone(),
            tool_owned: !message.id.starts_with(PROTOCOL_PREFIX),
            events,
            event_optional,
            payload,
            omitted,
            remaining,
            schema_const: format!("{lower}Schema"),
            emits_const: format!("{lower}Emits"),
            fields_type: format!("{name}Fields"),
            alias: format!("Message{index}"),
            emit_fn: format!("emit{name}"),
            read_fn: format!("read{name}"),
        })
    }

    fn has_fields(&self) -> bool {
        self.remaining > 0
    }
}

enum Role {
    /// The `event` constant.
    EventConst(String),
    /// `event` is one of these: the author names it.
    EventEnum(Vec<String>, bool),
    /// Another constant the function fills.
    Filled(ast::Expr),
    /// `t`, `seq`, `run` and the `_schema` stamp: the writer's.
    WriterOwned,
    /// The author's.
    Given,
}

fn classify(field: &Field) -> Role {
    // The envelope's own keys: `t`, `seq`, `run` and the `_schema` stamp. Another field that is a
    // message reference is the message's own identity, which the function fills, not the writer.
    let envelope_ref = field.name == "_schema" && matches!(field.value, Value::MessageRef { .. });
    if envelope_ref || WRITER_OWNED.contains(&field.name.as_str()) {
        return Role::WriterOwned;
    }
    // `event` names the line, so it is classified before any constant or optional arm: a constant
    // `event` is filled, and an enum `event` is named by the author, optional or not.
    match &field.value {
        Value::StringEnum { values, .. } if field.name == "event" => {
            Role::EventEnum(values.clone(), field.required)
        }
        Value::Const {
            value: serde_json::Value::String(s),
        } if field.name == "event" => Role::EventConst(s.clone()),
        Value::MessageRef { id, version, .. } if field.required => Role::Filled(object_expr(vec![
            kv("id", str_expr(id)),
            kv("version", str_expr(version)),
        ])),
        // An optional constant is the caller's to include: a rule (`@parley_vous_when`) may make it
        // present in one branch and forbidden in the other.
        Value::Const { .. } if !field.required => Role::Given,
        Value::Const { value } => match value {
            serde_json::Value::String(s) if field.name == "event" => Role::EventConst(s.clone()),
            serde_json::Value::String(s) => Role::Filled(str_expr(s)),
            serde_json::Value::Bool(b) => Role::Filled(bool_expr(*b)),
            serde_json::Value::Number(n) => n
                .as_i64()
                .map_or(Role::Given, |i| Role::Filled(num_expr(i as f64))),
            _ => Role::Given,
        },
        _ => Role::Given,
    }
}

/// Refuses a tool message's writer-stamped field (`t`, `seq`, `run`) or `_schema` that its schema
/// would not admit the writer's value for. The function leaves these out and the writer fills
/// them, so a schema that excludes what the writer may stamp fails the line.
///
/// What is checked, and so guaranteed: the declared type is any JSON value, or the right kind
/// (`t` and `seq` an integer, `run` a string), with no constant and no constraint that excludes a
/// value the writer may stamp. For an integer that means a minimum no higher than the first value
/// stamped (`t` 0, `seq` 1 on a tool line), no maximum below the largest safe integer (`2^53 - 1`,
/// which the vocabulary's `@parley_vous_maximum` carries for `t`) and no excluded value inside that
/// range (an exclusion outside it, such as -1, admits every stamped value); for `run`, no format and a minimum length of 1 or less.
/// What is not checked: that the writer's `run` identifiers or timestamps stay inside a
/// constraint the check admits. `_schema` must be the message reference, which pins to the
/// message's own identity. Protocol messages are not checked here: the writer emits their lines
/// itself (the bootstrap's `seq` is the constant 0).
fn check_writer_field(message: &str, field: &Field, tool_owned: bool) -> Result<(), Error> {
    const SAFE_MAX: i64 = (1 << 53) - 1;
    let fits = match field.name.as_str() {
        "t" | "seq" if tool_owned => match &field.value {
            Value::Any => true,
            Value::Integer { constraints, .. } => {
                // A tool line's `seq` starts at 1 (the bootstrap line is 0); `t` starts at 0.
                let lowest = i64::from(field.name == "seq");
                constraints.minimum.is_none_or(|m| m <= lowest)
                    && constraints.maximum.is_none_or(|m| m >= SAFE_MAX)
                    && constraints
                        .not_equal
                        .is_none_or(|v| v < lowest || v > SAFE_MAX)
            }
            _ => false,
        },
        "run" if tool_owned => match &field.value {
            Value::Any => true,
            Value::String(constraints) => {
                constraints.format.is_none() && constraints.min_length.is_none_or(|m| m <= 1)
            }
            _ => false,
        },
        "_schema" => matches!(field.value, Value::MessageRef { .. }),
        _ => return Ok(()),
    };
    if fits {
        return Ok(());
    }
    let wanted = match field.name.as_str() {
        "t" => "any integer from 0 through 2^53 - 1",
        "seq" => "any integer from 1 through 2^53 - 1 on a tool line",
        "run" => "any non-empty string",
        _ => "the message reference (@parley_vous_message_ref)",
    };
    Err(Error::Render(format!(
        "message {message}: field `{}` is stamped by the writer, which may stamp {wanted}, but its declaration excludes some of those values (another type, a constant, or a constraint), so emitted lines would fail the message's schema",
        field.name
    )))
}

/// Refuses a rule that can forbid `event` or a field the writer stamps (`t`, `seq`, `run`,
/// `_schema`).
///
/// Parley-vous's spec section 1.3 ("Every line"): every emitted line MUST carry `event`, the
/// discriminator naming the line's kind. The emit function always names it, and the reader checks
/// it, so a rule under which a valid line has no `event` contradicts the wire contract and no
/// binding could satisfy both. The vocabulary already refuses `@parley_vous_exclusive` naming
/// `event` (it has no single JSON type); what remains is a `@parley_vous_when` on a field of this
/// object (a path of one step) that requires `event` and forbids it otherwise.
fn refuse_rules_that_forbid_event(
    message: &str,
    object: &Object,
    tool_owned: bool,
) -> Result<(), Error> {
    refuse_other_rules_on_stamped_fields(message, object, tool_owned)?;
    if let Some(when) = &object.rules.when {
        // The forbidding branch is where the trigger does not hold. The trigger always holds when
        // its field is one whose value the emitter guarantees and `equals` is every one of them.
        let always_holds = when.path.len() == 1
            && guaranteed_values(object, &when.path[0])
                .is_some_and(|values| values.iter().all(|v| *v == when.equals));
        if when.path.len() == 1 && when.forbid_otherwise && !always_holds {
            // `event` is named by the function and the writer stamps the rest of the envelope, so
            // every line carries all of them (spec section 1.3).
            if let Some(field) = when
                .require
                .iter()
                .find(|f| *f == "event" || STAMPED.contains(&f.as_str()))
            {
                return Err(Error::Render(format!(
                    "message {message}: @parley_vous_when can forbid `{field}`, but every line must carry `{field}` (spec section 1.3) and the emit function always supplies it, so the rule cannot hold for every emitted line; remove `{field}` from the rule"
                )));
            }
        }
    }
    Ok(())
}

/// Refuses what else a schema can say that a stamped field cannot satisfy: a conditional constant
/// (`@parley_vous_when ... set`) on a field the writer stamps; an `@parley_vous_exclusive` between
/// two fields the emitter always supplies; and a closed tool message that leaves out a key the
/// writer adds (`t`, `seq` or `run`), which `additionalProperties: false` would then refuse.
fn refuse_other_rules_on_stamped_fields(
    message: &str,
    object: &Object,
    tool_owned: bool,
) -> Result<(), Error> {
    let supplied = |name: &str| {
        name == "event" || STAMPED.contains(&name) || guaranteed_values(object, name).is_some()
    };
    if let Some(when) = &object.rules.when {
        if when.path.len() == 1 {
            if let Some(field) = when
                .set
                .keys()
                .find(|f| *f != "event" && STAMPED.contains(&f.as_str()))
            {
                return Err(Error::Render(format!(
                    "message {message}: @parley_vous_when sets `{field}`, which the writer stamps with a value the rule cannot know, so emitted lines would fail the message's schema; remove `{field}` from `set`"
                )));
            }
        }
    }
    if let Some([a, b]) = &object.rules.exclusive {
        if supplied(a) && supplied(b) {
            return Err(Error::Render(format!(
                "message {message}: @parley_vous_exclusive names `{a}` and `{b}`, which the emitter or the writer always supplies together, so no emitted line could satisfy it; name a field the caller controls"
            )));
        }
    }
    if tool_owned && !object.open {
        if let Some(key) = ["t", "seq", "run"]
            .into_iter()
            .find(|k| !object.fields.iter().any(|f| f.name == *k))
        {
            return Err(Error::Render(format!(
                "message {message}: the message is closed but does not declare `{key}`, which the writer adds to every line, so `additionalProperties: false` would refuse every emitted line; declare `t`, `seq` and `run`, or make the message open"
            )));
        }
    }
    Ok(())
}

/// The values the emit function guarantees for a field of the message, or `None` when it
/// guarantees none: the `event` constant, or every member of an `event` enum (the author picks
/// one); a required constant it fills; a required message reference it fills (the message's own
/// identity). An optional field is the caller's, so nothing is guaranteed for it. A rule trigger
/// never names a message reference, because the vocabulary refuses one in `equals`: that value is
/// guaranteed but never compared.
fn guaranteed_values(object: &Object, name: &str) -> Option<Vec<serde_json::Value>> {
    let field = object.fields.iter().find(|f| f.name == name)?;
    match &field.value {
        Value::StringEnum { values, .. } if name == "event" => Some(
            values
                .iter()
                .map(|v| serde_json::Value::String(v.clone()))
                .collect(),
        ),
        Value::Const { value } if field.required || name == "event" => Some(vec![value.clone()]),
        Value::MessageRef { id, version, .. } if field.required && name != "_schema" => {
            Some(vec![serde_json::json!({ "id": id, "version": version })])
        }
        _ => None,
    }
}

fn lower_first(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |c| {
        c.to_lowercase().chain(chars).collect::<String>()
    })
}

/// Every name the module declares or imports is unique, so no message shadows another's or the
/// module's own.
fn check_names(plans: &[Plan]) -> Result<(), Error> {
    let mut seen: BTreeSet<&str> = [
        "ReadRefusal",
        "Read",
        "schemaRef",
        "SchemaRef",
        "EmittedType",
        "Run",
        GIVEN,
    ]
    .into_iter()
    .collect();
    for plan in plans {
        // The message's own type is imported under an alias, so its name is not declared here.
        let mut names = vec![plan.read_fn.as_str()];
        if plan.tool_owned {
            names.extend([
                plan.schema_const.as_str(),
                plan.emits_const.as_str(),
                plan.emit_fn.as_str(),
            ]);
            if plan.has_fields() {
                names.push(plan.fields_type.as_str());
            }
        }
        for name in names {
            if !seen.insert(name) {
                return Err(Error::Render(format!(
                    "the name {name} is generated twice, or is one the bindings module uses; rename the message type {}",
                    plan.name
                )));
            }
        }
    }
    Ok(())
}

// ---- the declarations ---------------------------------------------------------------------

fn emit_function(plan: &Plan) -> ast::ModuleItem {
    let mut params = vec![param("run", type_ref("Run", vec![]))];
    if plan.has_fields() {
        params.push(param("fields", type_ref(&plan.fields_type, vec![])));
    }
    // The payload is built from the declared fields alone, so a key the type did not stop (a cast,
    // plain JavaScript, a variable with more properties) is never forwarded to the writer, which
    // owns the envelope and refuses it. Each declared field is read once, into a local.
    let mut body = Vec::new();
    let mut members = Vec::new();
    for (index, part) in plan.payload.iter().enumerate() {
        match part {
            Part::Filled(name, value) => members.push(kv(name, value.clone())),
            Part::Given(name, optional) => {
                let local = format!("field{index}");
                // One read, through the helper that locates the property first and reads it once.
                body.push(const_stmt(
                    &local,
                    None,
                    call(
                        ident_expr(GIVEN),
                        vec![ident_expr("fields"), str_expr(name)],
                    ),
                ));
                if *optional {
                    // An optional field is absent when unset, never `undefined` or null.
                    members.push(spread(ast::Expr::Cond(ast::CondExpr {
                        span: DUMMY_SP,
                        test: Box::new(binary(
                            ast::BinaryOp::EqEqEq,
                            ident_expr(&local),
                            ident_expr("undefined"),
                        )),
                        cons: Box::new(object_expr(Vec::new())),
                        alt: Box::new(object_expr(vec![kv(name, ident_expr(&local))])),
                    })));
                } else {
                    members.push(kv(name, ident_expr(&local)));
                }
            }
        }
    }
    let call = call(
        member(ident_expr("run"), "result"),
        vec![object_expr(members), ident_expr(&plan.emits_const)],
    );
    body.push(return_stmt(call));
    export_function(
        &plan.emit_fn,
        params,
        keyword_type(ast::TsKeywordTypeKind::TsNumberKeyword),
        body,
    )
}

/// The type of an emit function's fields: the message without the keys the function fills or the
/// writer owns, and those keys forbidden, so a variable that carries one is a type error too (an
/// excess-property check only sees a fresh object literal).
fn fields_type(plan: &Plan) -> ast::TsType {
    let mut forbidden: Vec<&str> = WRITER_OWNED.to_vec();
    forbidden.push("_schema");
    for name in &plan.omitted {
        if !forbidden.contains(&name.as_str()) {
            forbidden.push(name);
        }
    }
    let never = keyword_type(ast::TsKeywordTypeKind::TsNeverKeyword);
    let forbid = ast::TsType::TsTypeLit(ast::TsTypeLit {
        span: DUMMY_SP,
        members: forbidden
            .iter()
            .map(|name| {
                ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature {
                    span: DUMMY_SP,
                    readonly: true,
                    key: Box::new(key_expr(name)),
                    computed: false,
                    optional: true,
                    type_ann: Some(type_ann(never.clone())),
                })
            })
            .collect(),
    });
    let mut types = vec![
        Box::new(type_ref(
            "Omit",
            vec![
                type_ref(&plan.alias, vec![]),
                union(plan.omitted.iter().map(|k| lit_str(k)).collect()),
            ],
        )),
        Box::new(forbid),
    ];
    if plan.event_optional {
        // The author names `event` on every emit, and every line carries it (spec section 1.3),
        // so the parameter requires it even where the SDL marks it optional.
        types.push(Box::new(type_ref(
            "Required",
            vec![type_ref(
                "Pick",
                vec![type_ref(&plan.alias, vec![]), lit_str("event")],
            )],
        )));
    }
    ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsIntersectionType(
        ast::TsIntersectionType {
            span: DUMMY_SP,
            types,
        },
    ))
}

/// `givenField(fields, key)`: locates the property first, then reads it once.
///
/// ```text
/// function givenField(fields: object, key: string): unknown {
///     for (let o: object | null = fields; o !== null && o !== Object.prototype; o = Object.getPrototypeOf(o)) {
///         const d = Object.getOwnPropertyDescriptor(o, key);
///         if (d !== undefined) {
///             const raw = Object.hasOwn(d, "value") ? d.value : Object.hasOwn(d, "get") && d.get !== undefined ? Reflect.apply(d.get, fields, []) : undefined;
///             return typeof raw === "function" ? undefined : raw;
///         }
///         if (key === "__proto__") { return undefined; }
///     }
///     return undefined;
/// }
/// ```
///
/// The walk starts at `fields` and stops before this realm's `Object.prototype`, whose properties
/// are never read and whose accessors are never invoked. A getter runs once, with `fields` as the
/// receiver. A function value is absent. `__proto__` is read only as an own property.
fn given_function() -> ast::ModuleItem {
    let o = || ident_expr("o");
    let d = || ident_expr("d");
    let null = || ast::Expr::Lit(ast::Lit::Null(ast::Null { span: DUMMY_SP }));
    let undefined = || ident_expr("undefined");
    let block = |stmts: Vec<ast::Stmt>| {
        ast::Stmt::Block(ast::BlockStmt {
            span: DUMMY_SP,
            ctxt: SyntaxContext::empty(),
            stmts,
        })
    };
    let holder = union(vec![
        keyword_type(ast::TsKeywordTypeKind::TsObjectKeyword),
        keyword_type(ast::TsKeywordTypeKind::TsNullKeyword),
    ]);
    let init = ast::VarDecl {
        kind: ast::VarDeclKind::Let,
        ..var_decl("o", Some(holder), ident_expr("fields"))
    };
    let test = binary(
        ast::BinaryOp::LogicalAnd,
        binary(ast::BinaryOp::NotEqEq, o(), null()),
        binary(
            ast::BinaryOp::NotEqEq,
            o(),
            member(ident_expr("Object"), "prototype"),
        ),
    );
    let update = ast::Expr::Assign(ast::AssignExpr {
        span: DUMMY_SP,
        op: ast::AssignOp::Assign,
        left: ast::AssignTarget::Simple(ast::SimpleAssignTarget::Ident(ast::BindingIdent {
            id: ident("o"),
            type_ann: None,
        })),
        right: Box::new(call(
            member(ident_expr("Object"), "getPrototypeOf"),
            vec![o()],
        )),
    });
    // `__proto__` is the caller's only as an own property: a miss on the first object answers,
    // before the prototype chain is asked anything.
    let proto_only_own = if_stmt(
        binary(
            ast::BinaryOp::EqEqEq,
            ident_expr("key"),
            str_expr("__proto__"),
        ),
        return_stmt(undefined()),
    );
    let descriptor = const_stmt(
        "d",
        None,
        call(
            member(ident_expr("Object"), "getOwnPropertyDescriptor"),
            vec![o(), ident_expr("key")],
        ),
    );
    // Own checks on the descriptor: it inherits from `Object.prototype`, so a polluted `value` or
    // `get` there is not the property's.
    let has_own = |name: &str| {
        call(
            member(ident_expr("Object"), "hasOwn"),
            vec![d(), str_expr(name)],
        )
    };
    let accessor = ast::Expr::Cond(ast::CondExpr {
        span: DUMMY_SP,
        test: Box::new(binary(
            ast::BinaryOp::LogicalAnd,
            has_own("get"),
            binary(ast::BinaryOp::NotEqEq, member(d(), "get"), undefined()),
        )),
        cons: Box::new(call(
            member(ident_expr("Reflect"), "apply"),
            vec![
                member(d(), "get"),
                ident_expr("fields"),
                ast::Expr::Array(ast::ArrayLit {
                    span: DUMMY_SP,
                    elems: Vec::new(),
                }),
            ],
        )),
        alt: Box::new(undefined()),
    });
    let raw = const_stmt(
        "raw",
        None,
        ast::Expr::Cond(ast::CondExpr {
            span: DUMMY_SP,
            test: Box::new(has_own("value")),
            cons: Box::new(member(d(), "value")),
            alt: Box::new(accessor),
        }),
    );
    let found = return_stmt(ast::Expr::Cond(ast::CondExpr {
        span: DUMMY_SP,
        test: Box::new(binary(
            ast::BinaryOp::EqEqEq,
            ast::Expr::Unary(ast::UnaryExpr {
                span: DUMMY_SP,
                op: ast::UnaryOp::TypeOf,
                arg: Box::new(ident_expr("raw")),
            }),
            str_expr("function"),
        )),
        cons: Box::new(undefined()),
        alt: Box::new(ident_expr("raw")),
    }));
    let walk = ast::Stmt::For(ast::ForStmt {
        span: DUMMY_SP,
        init: Some(ast::VarDeclOrExpr::VarDecl(Box::new(init))),
        test: Some(Box::new(test)),
        update: Some(Box::new(update)),
        body: Box::new(block(vec![
            descriptor,
            if_stmt(
                binary(ast::BinaryOp::NotEqEq, d(), undefined()),
                block(vec![raw, found]),
            ),
            proto_only_own,
        ])),
    });
    export_function(
        GIVEN,
        vec![
            param(
                "fields",
                keyword_type(ast::TsKeywordTypeKind::TsObjectKeyword),
            ),
            param("key", keyword_type(ast::TsKeywordTypeKind::TsStringKeyword)),
        ],
        keyword_type(ast::TsKeywordTypeKind::TsUnknownKeyword),
        vec![walk, return_stmt(undefined())],
    )
}

fn read_function(plan: &Plan, message: &Message) -> Result<ast::ModuleItem, Error> {
    let refuse = |fields: Vec<ast::PropOrSpread>| {
        ast::Stmt::Block(ast::BlockStmt {
            span: DUMMY_SP,
            ctxt: SyntaxContext::empty(),
            stmts: vec![return_stmt(object_expr(vec![
                kv("ok", bool_expr(false)),
                kv("refusal", object_expr(fields)),
            ]))],
        })
    };
    let record = ident_expr("record");
    let mut body = vec![
        // if (typeof line !== "object" || line === null || Array.isArray(line)) { ... }
        if_stmt(
            or(
                or(
                    binary(
                        ast::BinaryOp::NotEqEq,
                        ast::Expr::Unary(ast::UnaryExpr {
                            span: DUMMY_SP,
                            op: ast::UnaryOp::TypeOf,
                            arg: Box::new(ident_expr("line")),
                        }),
                        str_expr("object"),
                    ),
                    binary(
                        ast::BinaryOp::EqEqEq,
                        ident_expr("line"),
                        ast::Expr::Lit(ast::Lit::Null(ast::Null { span: DUMMY_SP })),
                    ),
                ),
                call(
                    member(ident_expr("Array"), "isArray"),
                    vec![ident_expr("line")],
                ),
            ),
            refuse(vec![kv("refused", str_expr("not_an_object"))]),
        ),
        const_stmt(
            "record",
            None,
            as_expr(ident_expr("line"), record_of_unknown()),
        ),
        const_stmt(
            "found",
            None,
            call(ident_expr("schemaRef"), vec![record.clone()]),
        ),
        if_stmt(
            binary(
                ast::BinaryOp::EqEqEq,
                ident_expr("found"),
                ast::Expr::Lit(ast::Lit::Null(ast::Null { span: DUMMY_SP })),
            ),
            refuse(vec![kv("refused", str_expr("no_schema_ref"))]),
        ),
        const_stmt(
            "expected",
            Some(type_ref("SchemaRef", vec![])),
            object_expr(vec![
                kv("id", str_expr(&message.id)),
                kv("version", str_expr(&message.version)),
            ]),
        ),
    ];
    for (property, refused) in [("id", "other_message"), ("version", "other_version")] {
        body.push(if_stmt(
            binary(
                ast::BinaryOp::NotEqEq,
                member(ident_expr("found"), property),
                member(ident_expr("expected"), property),
            ),
            refuse(vec![
                kv("refused", str_expr(refused)),
                kv("expected", ident_expr("expected")),
                kv("found", ident_expr("found")),
            ]),
        ));
    }
    // `event` is read once, and that value is what is compared and what is reported.
    body.push(const_stmt("event", None, member(record.clone(), "event")));
    // `event` is one of the values the SDL allows: its constant, or the members of its enum.
    let outside = plan
        .events
        .iter()
        .map(|event| binary(ast::BinaryOp::NotEqEq, ident_expr("event"), str_expr(event)))
        .reduce(|all, next| binary(ast::BinaryOp::LogicalAnd, all, next))
        .ok_or_else(|| {
            Error::Render(format!(
                "message {}: `event` allows no value, so no line could be one of its kind",
                plan.name
            ))
        })?;
    body.push(if_stmt(
        outside,
        refuse(vec![
            kv("refused", str_expr("wrong_event")),
            kv(
                "expected",
                ast::Expr::Array(ast::ArrayLit {
                    span: DUMMY_SP,
                    elems: plan
                        .events
                        .iter()
                        .map(|e| {
                            Some(ast::ExprOrSpread {
                                spread: None,
                                expr: Box::new(str_expr(e)),
                            })
                        })
                        .collect(),
                }),
            ),
            kv("found", ident_expr("event")),
        ]),
    ));
    body.push(return_stmt(object_expr(vec![
        kv("ok", bool_expr(true)),
        kv(
            "value",
            as_expr(ident_expr("line"), type_ref(&plan.alias, vec![])),
        ),
    ])));
    Ok(export_function(
        &plan.read_fn,
        vec![param(
            "line",
            keyword_type(ast::TsKeywordTypeKind::TsUnknownKeyword),
        )],
        type_ref("Read", vec![type_ref(&plan.alias, vec![])]),
        body,
    ))
}

fn refusal_type() -> ast::TsType {
    let schema_ref = || type_ref("SchemaRef", vec![]);
    let refused = |name: &str| ("refused", lit_str(name));
    union(vec![
        object_type(&[refused("not_an_object")]),
        object_type(&[refused("no_schema_ref")]),
        object_type(&[
            refused("other_message"),
            ("expected", schema_ref()),
            ("found", schema_ref()),
        ]),
        object_type(&[
            refused("other_version"),
            ("expected", schema_ref()),
            ("found", schema_ref()),
        ]),
        object_type(&[
            refused("wrong_event"),
            (
                "expected",
                ast::TsType::TsArrayType(ast::TsArrayType {
                    span: DUMMY_SP,
                    elem_type: Box::new(keyword_type(ast::TsKeywordTypeKind::TsStringKeyword)),
                }),
            ),
            (
                "found",
                keyword_type(ast::TsKeywordTypeKind::TsUnknownKeyword),
            ),
        ]),
    ])
}

// ---- JSON as an expression ----------------------------------------------------------------

fn json_expr(value: &serde_json::Value) -> Result<ast::Expr, Error> {
    Ok(match value {
        serde_json::Value::Null => ast::Expr::Lit(ast::Lit::Null(ast::Null { span: DUMMY_SP })),
        serde_json::Value::Bool(b) => bool_expr(*b),
        serde_json::Value::String(s) => str_expr(s),
        serde_json::Value::Number(n) => {
            // A JavaScript number holds an integer exactly up to 2^53 - 1; a larger one would be
            // written as another value, so it is refused.
            if let Some(i) = n.as_i64() {
                if i.unsigned_abs() > (1 << 53) - 1 {
                    return Err(Error::Render(format!(
                        "the schema holds {i}, which a TypeScript number cannot hold exactly"
                    )));
                }
                #[allow(clippy::cast_precision_loss)]
                num_expr(i as f64)
            } else if n.is_u64() {
                return Err(Error::Render(format!(
                    "the schema holds {n}, which a TypeScript number cannot hold exactly"
                )));
            } else {
                num_expr(
                    n.as_f64()
                        .ok_or_else(|| Error::Render(format!("number {n}")))?,
                )
            }
        }
        serde_json::Value::Array(items) => ast::Expr::Array(ast::ArrayLit {
            span: DUMMY_SP,
            elems: items
                .iter()
                .map(|v| {
                    Ok(Some(ast::ExprOrSpread {
                        spread: None,
                        expr: Box::new(json_expr(v)?),
                    }))
                })
                .collect::<Result<_, Error>>()?,
        }),
        serde_json::Value::Object(map) => ast::Expr::Object(ast::ObjectLit {
            span: DUMMY_SP,
            props: map
                .iter()
                .map(|(k, v)| Ok(kv(k, json_expr(v)?)))
                .collect::<Result<_, Error>>()?,
        }),
    })
}

// ---- syntax-tree helpers ------------------------------------------------------------------

fn ident(name: &str) -> ast::Ident {
    ast::Ident::new_no_ctxt(Atom::from(name), DUMMY_SP)
}

fn ident_expr(name: &str) -> ast::Expr {
    ast::Expr::Ident(ident(name))
}

fn str_lit(value: &str) -> ast::Str {
    ast::Str {
        span: DUMMY_SP,
        value: Wtf8Atom::from(value),
        raw: None,
    }
}

fn str_expr(value: &str) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Str(str_lit(value)))
}

fn bool_expr(value: bool) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Bool(ast::Bool {
        span: DUMMY_SP,
        value,
    }))
}

fn num_expr(value: f64) -> ast::Expr {
    ast::Expr::Lit(ast::Lit::Num(ast::Number {
        span: DUMMY_SP,
        value,
        raw: None,
    }))
}

/// Whether a name is written as a plain key: an identifier name that is not `__proto__`, which an
/// object literal reads as the prototype setter, `{ __proto__: x }`, even when quoted.
fn is_plain_key(name: &str) -> bool {
    name != "__proto__" && wesley_typescript_syntax::is_identifier_name(name)
}

fn member(object: ast::Expr, property: &str) -> ast::Expr {
    let prop = if is_plain_key(property) {
        ast::MemberProp::Ident(ast::IdentName::new(Atom::from(property), DUMMY_SP))
    } else {
        ast::MemberProp::Computed(ast::ComputedPropName {
            span: DUMMY_SP,
            expr: Box::new(str_expr(property)),
        })
    };
    ast::Expr::Member(ast::MemberExpr {
        span: DUMMY_SP,
        obj: Box::new(object),
        prop,
    })
}

fn call(callee: ast::Expr, args: Vec<ast::Expr>) -> ast::Expr {
    ast::Expr::Call(ast::CallExpr {
        span: DUMMY_SP,
        ctxt: SyntaxContext::empty(),
        callee: ast::Callee::Expr(Box::new(callee)),
        args: args
            .into_iter()
            .map(|a| ast::ExprOrSpread {
                spread: None,
                expr: Box::new(a),
            })
            .collect(),
        type_args: None,
    })
}

fn binary(op: ast::BinaryOp, left: ast::Expr, right: ast::Expr) -> ast::Expr {
    ast::Expr::Bin(ast::BinExpr {
        span: DUMMY_SP,
        op,
        left: Box::new(left),
        right: Box::new(right),
    })
}

fn or(left: ast::Expr, right: ast::Expr) -> ast::Expr {
    binary(ast::BinaryOp::LogicalOr, left, right)
}

fn as_expr(expr: ast::Expr, ty: ast::TsType) -> ast::Expr {
    ast::Expr::TsAs(ast::TsAsExpr {
        span: DUMMY_SP,
        expr: Box::new(expr),
        type_ann: Box::new(ty),
    })
}

fn prop_name(name: &str) -> ast::PropName {
    if name == "__proto__" {
        // A computed key defines an own property; a plain or quoted one sets the prototype.
        ast::PropName::Computed(ast::ComputedPropName {
            span: DUMMY_SP,
            expr: Box::new(str_expr(name)),
        })
    } else if wesley_typescript_syntax::is_identifier_name(name) {
        ast::PropName::Ident(ast::IdentName::new(Atom::from(name), DUMMY_SP))
    } else {
        ast::PropName::Str(str_lit(name))
    }
}

/// A property key of a type: an identifier, or a string for a name that is not one.
fn key_expr(name: &str) -> ast::Expr {
    if wesley_typescript_syntax::is_identifier_name(name) {
        ident_expr(name)
    } else {
        str_expr(name)
    }
}

fn kv(key: &str, value: ast::Expr) -> ast::PropOrSpread {
    ast::PropOrSpread::Prop(Box::new(ast::Prop::KeyValue(ast::KeyValueProp {
        key: prop_name(key),
        value: Box::new(value),
    })))
}

fn spread(expr: ast::Expr) -> ast::PropOrSpread {
    ast::PropOrSpread::Spread(ast::SpreadElement {
        dot3_token: DUMMY_SP,
        expr: Box::new(expr),
    })
}

fn object_expr(props: Vec<ast::PropOrSpread>) -> ast::Expr {
    ast::Expr::Object(ast::ObjectLit {
        span: DUMMY_SP,
        props,
    })
}

fn keyword_type(kind: ast::TsKeywordTypeKind) -> ast::TsType {
    ast::TsType::TsKeywordType(ast::TsKeywordType {
        span: DUMMY_SP,
        kind,
    })
}

fn type_ref(name: &str, params: Vec<ast::TsType>) -> ast::TsType {
    ast::TsType::TsTypeRef(ast::TsTypeRef {
        span: DUMMY_SP,
        type_name: ast::TsEntityName::Ident(ident(name)),
        type_params: if params.is_empty() {
            None
        } else {
            Some(Box::new(ast::TsTypeParamInstantiation {
                span: DUMMY_SP,
                params: params.into_iter().map(Box::new).collect(),
            }))
        },
    })
}

fn record_of_unknown() -> ast::TsType {
    type_ref(
        "Record",
        vec![
            keyword_type(ast::TsKeywordTypeKind::TsStringKeyword),
            keyword_type(ast::TsKeywordTypeKind::TsUnknownKeyword),
        ],
    )
}

fn lit_str(value: &str) -> ast::TsType {
    ast::TsType::TsLitType(ast::TsLitType {
        span: DUMMY_SP,
        lit: ast::TsLit::Str(str_lit(value)),
    })
}

fn lit_bool(value: bool) -> ast::TsType {
    ast::TsType::TsLitType(ast::TsLitType {
        span: DUMMY_SP,
        lit: ast::TsLit::Bool(ast::Bool {
            span: DUMMY_SP,
            value,
        }),
    })
}

fn union(types: Vec<ast::TsType>) -> ast::TsType {
    ast::TsType::TsUnionOrIntersectionType(ast::TsUnionOrIntersectionType::TsUnionType(
        ast::TsUnionType {
            span: DUMMY_SP,
            types: types.into_iter().map(Box::new).collect(),
        },
    ))
}

fn type_ann(ty: ast::TsType) -> Box<ast::TsTypeAnn> {
    Box::new(ast::TsTypeAnn {
        span: DUMMY_SP,
        type_ann: Box::new(ty),
    })
}

/// An inline object type whose properties are read-only.
fn object_type(properties: &[(&str, ast::TsType)]) -> ast::TsType {
    ast::TsType::TsTypeLit(ast::TsTypeLit {
        span: DUMMY_SP,
        members: properties
            .iter()
            .map(|(name, ty)| {
                ast::TsTypeElement::TsPropertySignature(ast::TsPropertySignature {
                    span: DUMMY_SP,
                    readonly: true,
                    key: Box::new(ident_expr(name)),
                    computed: false,
                    optional: false,
                    type_ann: Some(type_ann(ty.clone())),
                })
            })
            .collect(),
    })
}

fn param(name: &str, ty: ast::TsType) -> ast::Param {
    ast::Param {
        span: DUMMY_SP,
        decorators: Vec::new(),
        pat: ast::Pat::Ident(ast::BindingIdent {
            id: ident(name),
            type_ann: Some(type_ann(ty)),
        }),
    }
}

fn return_stmt(expr: ast::Expr) -> ast::Stmt {
    ast::Stmt::Return(ast::ReturnStmt {
        span: DUMMY_SP,
        arg: Some(Box::new(expr)),
    })
}

fn if_stmt(test: ast::Expr, consequent: ast::Stmt) -> ast::Stmt {
    ast::Stmt::If(ast::IfStmt {
        span: DUMMY_SP,
        test: Box::new(test),
        cons: Box::new(consequent),
        alt: None,
    })
}

fn var_decl(name: &str, ty: Option<ast::TsType>, init: ast::Expr) -> ast::VarDecl {
    ast::VarDecl {
        span: DUMMY_SP,
        ctxt: SyntaxContext::empty(),
        kind: ast::VarDeclKind::Const,
        declare: false,
        decls: vec![ast::VarDeclarator {
            span: DUMMY_SP,
            name: ast::Pat::Ident(ast::BindingIdent {
                id: ident(name),
                type_ann: ty.map(type_ann),
            }),
            init: Some(Box::new(init)),
            definite: false,
        }],
    }
}

fn const_stmt(name: &str, ty: Option<ast::TsType>, init: ast::Expr) -> ast::Stmt {
    ast::Stmt::Decl(ast::Decl::Var(Box::new(var_decl(name, ty, init))))
}

fn export(decl: ast::Decl) -> ast::ModuleItem {
    ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl {
        span: DUMMY_SP,
        decl,
    }))
}

fn export_const(name: &str, ty: Option<ast::TsType>, init: ast::Expr) -> ast::ModuleItem {
    export(ast::Decl::Var(Box::new(var_decl(name, ty, init))))
}

fn export_type(name: &str, parameter: Option<&str>, ty: ast::TsType) -> ast::ModuleItem {
    export(ast::Decl::TsTypeAlias(Box::new(ast::TsTypeAliasDecl {
        span: DUMMY_SP,
        declare: false,
        id: ident(name),
        type_params: parameter.map(|p| {
            Box::new(ast::TsTypeParamDecl {
                span: DUMMY_SP,
                params: vec![ast::TsTypeParam {
                    span: DUMMY_SP,
                    name: ident(p),
                    is_in: false,
                    is_out: false,
                    is_const: false,
                    constraint: None,
                    default: None,
                }],
            })
        }),
        type_ann: Box::new(ty),
    })))
}

fn export_function(
    name: &str,
    params: Vec<ast::Param>,
    returns: ast::TsType,
    body: Vec<ast::Stmt>,
) -> ast::ModuleItem {
    export(ast::Decl::Fn(ast::FnDecl {
        ident: ident(name),
        declare: false,
        function: Box::new(ast::Function {
            params,
            decorators: Vec::new(),
            span: DUMMY_SP,
            ctxt: SyntaxContext::empty(),
            body: Some(ast::FunctionBody {
                span: DUMMY_SP,
                stmts: body,
            }),
            this_param: None,
            is_generator: false,
            is_async: false,
            type_params: None,
            return_type: Some(type_ann(returns)),
        }),
    }))
}

/// `import type { Name as Alias, ... } from "source"`.
fn import_aliased(source: &str, names: &[(&str, &str)]) -> ast::ModuleItem {
    ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(ast::ImportDecl {
        span: DUMMY_SP,
        specifiers: names
            .iter()
            .map(|(name, alias)| {
                ast::ImportSpecifier::Named(ast::ImportNamedSpecifier {
                    span: DUMMY_SP,
                    local: ident(alias),
                    imported: Some(ast::ModuleExportName::Ident(ident(name))),
                    is_type_only: false,
                })
            })
            .collect(),
        src: Box::new(str_lit(source)),
        type_only: true,
        with: None,
        phase: ast::ImportPhase::Evaluation,
    }))
}

fn import(source: &str, type_only: bool, names: &[(&str, bool)]) -> ast::ModuleItem {
    ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(ast::ImportDecl {
        span: DUMMY_SP,
        specifiers: names
            .iter()
            .map(|(name, only_type)| {
                ast::ImportSpecifier::Named(ast::ImportNamedSpecifier {
                    span: DUMMY_SP,
                    local: ident(name),
                    imported: None,
                    is_type_only: *only_type,
                })
            })
            .collect(),
        src: Box::new(str_lit(source)),
        type_only,
        with: None,
        phase: ast::ImportPhase::Evaluation,
    }))
}

/// Prints the module, with a header comment on its first item, through swc's code generator.
fn print(items: &[ast::ModuleItem], _types_module: &str) -> Result<String, Error> {
    let comments = SingleThreadedComments::default();
    let header = BytePos(1);
    comments.add_leading(
        header,
        Comment {
            kind: CommentKind::Line,
            span: DUMMY_SP,
            text: Atom::from(" The bindings of a tool's messages, generated by wesley-parley-vous from the tool's SDL. Do not edit."),
        },
    );
    comments.add_leading(
        header,
        Comment {
            kind: CommentKind::Line,
            span: DUMMY_SP,
            text: Atom::from(" An emit function reads each field of its `fields` through givenField: the first property of that name on the object or a prototype of it, up to and not including this realm's Object.prototype, read once (a getter runs once, with the object as receiver). Nothing on this realm's Object.prototype is read or invoked. A function value is absent, and `__proto__` is read only as an own property. A Proxy must expose its fields through getOwnPropertyDescriptor. Another realm's polluted Object.prototype is outside this contract."),
        },
    );
    let mut items = items.to_vec();
    if let Some(ast::ModuleItem::ModuleDecl(ast::ModuleDecl::Import(first))) = items.first_mut() {
        first.span = Span::new(header, header);
    }
    let module = ast::Module {
        span: DUMMY_SP,
        body: items,
        shebang: None,
    };
    let cm: Lrc<SourceMap> = Lrc::default();
    let mut buf = Vec::new();
    {
        let mut emitter = Emitter {
            cfg: Config::default(),
            cm: cm.clone(),
            comments: Some(&comments),
            wr: JsWriter::new(cm, "\n", &mut buf, None),
        };
        emitter
            .emit_module(&module)
            .map_err(|e| Error::Render(e.to_string()))?;
    }
    String::from_utf8(buf).map_err(|e| Error::Render(e.to_string()))
}
