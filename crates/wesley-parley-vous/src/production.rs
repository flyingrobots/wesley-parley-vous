//! How the lines of a tool message are produced, and whether the message's own schema admits
//! them.
//!
//! One model, used by the bindings' generation and by every check on it. For each field of a tool
//! message there is a **supplier** (the caller, the emit function, or the writer), a **presence**
//! (always, or optional) and a **domain** (the values the supplier can put there). The writer's
//! contract for a tool line lives here and nowhere else: [`WRITER`].
//!
//! [`check`] is the one compatibility checker over that model. Its invariant: for the supported
//! caller inputs and every reachable writer state, nothing the emit function or the writer
//! supplies contradicts the declared schema (the records produced are among those the schema
//! allows). A caller-supplied field keeps its own obligations: the checker does not look inside
//! what the caller gives. Its three outcomes are [`Verdict::Compatible`],
//! [`Verdict::Incompatible`] (a line the generated function can produce fails the schema) and
//! [`Verdict::Unsupported`] (a construct the analysis does not cover). Binding generation refuses
//! the last two; the schema itself stays valid for reading.
//!
//! The supported subset, the rules and constraints analysed on each supplier, is stated in the
//! README ("What the bindings check").
//!
//! Protocol-owned messages get readers only, so none of this applies to them.

use serde_json::{json, Value as Json};

use crate::model::{Catalog, Field, Message, Object, StringConstraints, Value, When};

/// The largest integer a JSON number holds exactly in JavaScript, which bounds `t` and `seq`.
pub(crate) const SAFE_MAX: i64 = (1 << 53) - 1;

/// Who puts a field's value in the record.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Supplier {
    /// The author of the call.
    Caller,
    /// The generated emit function: a constant, or the message's own identity.
    Emitter,
    /// The runtime writer, which adds the envelope to every line.
    Writer,
}

/// Whether the field is in every record.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Presence {
    /// Every record carries it.
    Always,
    /// The caller may leave it out.
    Optional,
}

/// The values a supplier can put in a field.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Domain {
    /// Exactly this value.
    Fixed(Json),
    /// One of these values; the caller picks.
    Finite(Vec<Json>),
    /// Any integer from the first through the second.
    Interval(i64, i64),
    /// Any non-empty string.
    NonEmptyString,
    /// Whatever the field's declared type admits: the caller's.
    Declared,
}

impl Domain {
    /// The domain of a set of values: a set of one is that value, fixed. The one place a finite set
    /// is built, so a one-value enum, a one-value event and an integer with equal bounds all
    /// analyse alike.
    pub(crate) fn of_values(mut values: Vec<Json>) -> Self {
        if values.len() == 1 {
            Self::Fixed(values.remove(0))
        } else {
            Self::Finite(values)
        }
    }

    /// The values of a fixed or finite domain.
    pub(crate) fn values(&self) -> Option<Vec<Json>> {
        match self {
            Self::Fixed(v) => Some(vec![v.clone()]),
            Self::Finite(vs) => Some(vs.clone()),
            _ => None,
        }
    }

    /// Whether `value` can occur.
    fn can_be(&self, value: &Json) -> bool {
        match self {
            Self::Fixed(v) => v == value,
            Self::Finite(vs) => vs.contains(value),
            Self::Interval(lo, hi) => value.as_i64().is_some_and(|i| i >= *lo && i <= *hi),
            Self::NonEmptyString => value.as_str().is_some_and(|s| !s.is_empty()),
            Self::Declared => true,
        }
    }

    /// Whether a value other than `value` can occur.
    fn can_differ_from(&self, value: &Json) -> bool {
        match self {
            Self::Fixed(v) => v != value,
            Self::Finite(vs) => vs.iter().any(|v| v != value),
            Self::Interval(lo, hi) => lo != hi || !self.can_be(value),
            Self::NonEmptyString | Self::Declared => true,
        }
    }
}

/// One field of a tool line.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Production {
    pub(crate) name: String,
    pub(crate) supplier: Supplier,
    pub(crate) presence: Presence,
    pub(crate) domain: Domain,
    /// Whether the message declares the field. The writer's keys are in every line, declared or
    /// not.
    pub(crate) declared: bool,
}

impl Production {
    /// Whether the emit function or the writer puts it there. `event` counts: the function names
    /// it on every call, because every line carries it (spec section 1.3).
    pub(crate) fn supplied(&self) -> bool {
        self.supplier != Supplier::Caller || self.name == "event"
    }
}

/// The writer's contract for a tool line: the keys it adds, in order, and the values it can stamp.
/// `t` is POSIX milliseconds; `seq` counts from 1 on a tool line (the bootstrap line is 0); `run`
/// is the run's identifier; `_schema` is the message's own identity.
pub(crate) const WRITER: [&str; 4] = ["t", "seq", "run", "_schema"];

fn writer_domain(name: &str, message: &Message) -> Option<Domain> {
    Some(match name {
        "t" => Domain::Interval(0, SAFE_MAX),
        "seq" => Domain::Interval(1, SAFE_MAX),
        "run" => Domain::NonEmptyString,
        "_schema" => Domain::Fixed(json!({ "id": message.id, "version": message.version })),
        _ => return None,
    })
}

/// A message that cannot be modelled.
#[derive(Debug)]
pub(crate) struct Unmodelled(pub(crate) String);

/// Models the fields of a tool message: the declared ones in order, then the writer's keys the
/// message does not declare.
pub(crate) fn productions(
    object: &Object,
    message: &Message,
) -> Result<Vec<Production>, Unmodelled> {
    let mut out = Vec::new();
    for field in &object.fields {
        out.push(production_of(field, message)?);
    }
    for key in WRITER {
        if !out.iter().any(|p| p.name == key) {
            if let Some(domain) = writer_domain(key, message) {
                out.push(Production {
                    name: key.to_owned(),
                    supplier: Supplier::Writer,
                    presence: Presence::Always,
                    domain,
                    declared: false,
                });
            }
        }
    }
    if !out.iter().any(|p| p.name == "event") {
        return Err(Unmodelled(
            "`event` must be a string constant or an enum of strings".into(),
        ));
    }
    Ok(out)
}

fn production_of(field: &Field, message: &Message) -> Result<Production, Unmodelled> {
    let make = |supplier, presence, domain| Production {
        name: field.name.clone(),
        supplier,
        presence,
        domain,
        declared: true,
    };
    if let Some(domain) = writer_domain(&field.name, message) {
        return Ok(make(Supplier::Writer, Presence::Always, domain));
    }
    if field.name == "event" {
        return match &field.value {
            Value::Const {
                value: Json::String(s),
            } => Ok(make(
                Supplier::Emitter,
                Presence::Always,
                Domain::Fixed(Json::String(s.clone())),
            )),
            // The function requires it of the caller whether or not the SDL marks it optional.
            Value::StringEnum { values, .. } => Ok(make(
                Supplier::Caller,
                Presence::Always,
                Domain::of_values(values.iter().cloned().map(Json::String).collect()),
            )),
            _ => Err(Unmodelled(
                "`event` must be a string constant or an enum of strings".into(),
            )),
        };
    }
    let presence = if field.required {
        Presence::Always
    } else {
        Presence::Optional
    };
    Ok(match &field.value {
        Value::MessageRef { id, version, .. } if field.required => make(
            Supplier::Emitter,
            Presence::Always,
            Domain::Fixed(json!({ "id": id, "version": version })),
        ),
        Value::Const { value } if field.required && is_fillable(value) => make(
            Supplier::Emitter,
            Presence::Always,
            Domain::Fixed(value.clone()),
        ),
        // An optional constant is the caller's to include; a rule's trigger can still read it,
        // so its value is known when it is present.
        Value::Const { value } => make(Supplier::Caller, presence, Domain::Fixed(value.clone())),
        // A string enum is a finite set the caller picks from, so a rule's trigger on it can be
        // reached only through those values (and absence, when it is optional).
        Value::StringEnum { values, .. } => make(
            Supplier::Caller,
            presence,
            Domain::of_values(values.iter().cloned().map(Json::String).collect()),
        ),
        // An integer whose bounds meet takes one value.
        Value::Integer { constraints, .. }
            if constraints.minimum.is_some() && constraints.minimum == constraints.maximum =>
        {
            let at = constraints.minimum.unwrap_or_default();
            make(Supplier::Caller, presence, Domain::Fixed(json!(at)))
        }
        _ => make(Supplier::Caller, presence, Domain::Declared),
    })
}

/// A constant the emit function can write: a string, a boolean or an integer JavaScript holds.
fn is_fillable(value: &Json) -> bool {
    match value {
        Json::String(_) | Json::Bool(_) => true,
        Json::Number(n) => n
            .as_i64()
            .is_some_and(|i| i.unsigned_abs() <= SAFE_MAX.unsigned_abs()),
        _ => false,
    }
}

/// What the checker decides.
#[derive(Debug, PartialEq)]
pub(crate) enum Verdict {
    /// Nothing the emit function or the writer supplies contradicts the schema.
    Compatible,
    /// A line the generated function can produce fails the schema.
    Incompatible(String),
    /// A construct the analysis does not cover.
    Unsupported(String),
}

/// Checks a tool message against its own schema.
pub(crate) fn check(catalog: &Catalog, object: &Object, prods: &[Production]) -> Verdict {
    let get = |name: &str| prods.iter().find(|p| p.name == name);
    let bad = |s: String| Verdict::Incompatible(s);

    // The writer adds every key of its envelope: a closed message must declare them all.
    if !object.open {
        let missing: Vec<String> = prods
            .iter()
            .filter(|p| p.supplier == Supplier::Writer && !p.declared)
            .map(|p| format!("`{}`", p.name))
            .collect();
        if !missing.is_empty() {
            return bad(format!(
                "the message is closed but does not declare {}, which the writer adds to every line, so `additionalProperties: false` would refuse every emitted line; declare them, or make the message open",
                missing.join(", ")
            ));
        }
    }

    // The pair the emit function or the writer supplies for a message reference is checked against
    // the reference's own object type only when that type carries nothing but its two fields: a
    // rule or a constraint inside it is outside the analysis.
    for field in &object.fields {
        let supplied = get(&field.name).is_some_and(|p| p.supplier != Supplier::Caller);
        if let (true, Value::MessageRef { object: ty, .. }) = (supplied, &field.value) {
            if let Some(inner) = catalog.objects.get(ty) {
                let bare = inner.rules == crate::model::Rules::default()
                    && inner.fields.iter().all(|f| match &f.value {
                        Value::String(c) => *c == StringConstraints::default(),
                        _ => false,
                    });
                if !bare {
                    return Verdict::Unsupported(format!(
                        "field `{}` is a message reference to `{ty}`, which the emit function or the writer supplies, and `{ty}` carries a rule or a constraint; the analysis covers a reference type of a bare `id` and `version` only",
                        field.name
                    ));
                }
            }
        }
    }

    // What the writer stamps must be admitted by the declared type of the field.
    for field in &object.fields {
        let Some(p) = get(&field.name) else { continue };
        if p.supplier == Supplier::Writer && !declared_admits(field, &p.domain) {
            return bad(format!(
                "field `{}` is stamped by the writer, which may stamp {}, but its declaration excludes some of those values (another type, a constant, or a constraint), so emitted lines would fail the message's schema",
                field.name,
                describe(&p.domain)
            ));
        }
    }

    // The rules are analysed one at a time, so a message whose rules interact through a field the
    // function or the writer supplies is outside the analysis: no line might satisfy them jointly
    // while each one alone is compatible.
    let rules = &object.rules;
    let rule_fields = |names: Vec<&str>| {
        names
            .iter()
            .any(|n| get(n).is_some_and(Production::supplied))
    };
    let mut involved: Vec<&str> = Vec::new();
    if let Some([a, b]) = &rules.exclusive {
        if rule_fields(vec![a, b]) {
            involved.push("@parley_vous_exclusive");
        }
    }
    if let Some(names) = &rules.any_non_empty {
        if rule_fields(names.iter().map(String::as_str).collect()) {
            involved.push("@parley_vous_any_non_empty");
        }
    }
    for when in &rules.when {
        // `require` and `set` name fields of the trigger's parent: this object for a one-step path,
        // and a nested object for a longer one, where only the root segment is a field of this
        // message.
        let mut names: Vec<&str> = when.path.iter().take(1).map(String::as_str).collect();
        if when.path.len() == 1 {
            names.extend(when.require.iter().map(String::as_str));
            names.extend(when.set.keys().map(String::as_str));
        }
        if rule_fields(names) {
            involved.push("@parley_vous_when");
            break;
        }
    }
    let rule_count = usize::from(rules.exclusive.is_some())
        + usize::from(rules.any_non_empty.is_some())
        + rules.when.len();
    if rule_count >= 2 && !involved.is_empty() {
        return Verdict::Unsupported(format!(
            "the message has several cross-field rules and {} concern a field the emit function or the writer supplies; the analysis covers one such rule at a time, so a combination whose rules could not hold together is not analysed",
            involved.join(", ")
        ));
    }

    if let Some([a, b]) = &object.rules.exclusive {
        if let (Some(pa), Some(pb)) = (get(a), get(b)) {
            // Both in every record, and one of them put there by the function or the writer.
            if pa.presence == Presence::Always
                && pb.presence == Presence::Always
                && (pa.supplied() || pb.supplied())
            {
                return bad(format!(
                    "@parley_vous_exclusive names `{a}` and `{b}`, which every emitted line carries together (one is supplied by the emit function or the writer, the other is required), so no emitted line could satisfy it; name a field the caller may leave out"
                ));
            }
        }
    }

    if let Some(names) = &object.rules.any_non_empty {
        if let Some(n) = names
            .iter()
            .find(|n| get(n).is_some_and(Production::supplied))
        {
            return Verdict::Unsupported(format!(
                "@parley_vous_any_non_empty names `{n}`, which the emit function or the writer supplies; the analysis covers it only on caller-supplied lists"
            ));
        }
    }

    for when in &object.rules.when {
        let verdict = check_when(when, prods);
        if verdict != Verdict::Compatible {
            return verdict;
        }
    }
    Verdict::Compatible
}

fn describe(domain: &Domain) -> String {
    match domain {
        Domain::Interval(lo, _) => {
            if *lo == 1 {
                "stamp any integer from 1 through 2^53 - 1 on a tool line".into()
            } else {
                "stamp any integer from 0 through 2^53 - 1,".into()
            }
        }
        Domain::NonEmptyString => "stamp any non-empty string,".into(),
        _ => "stamp the message reference (@parley_vous_message_ref),".into(),
    }
}

/// Whether the field's declared type admits every value of the domain.
fn declared_admits(field: &Field, domain: &Domain) -> bool {
    match (domain, &field.value) {
        (_, Value::Any) => true,
        (Domain::Interval(lo, hi), Value::Integer { constraints, .. }) => {
            constraints.minimum.is_none_or(|m| m <= *lo)
                && constraints.maximum.is_none_or(|m| m >= *hi)
                && constraints.not_equal.is_none_or(|v| v < *lo || v > *hi)
        }
        (Domain::NonEmptyString, Value::String(c)) => {
            c.format.is_none() && c.min_length.is_none_or(|m| m <= 1)
        }
        (Domain::Fixed(_), Value::MessageRef { .. }) => true,
        _ => false,
    }
}

fn check_when(when: &When, prods: &[Production]) -> Verdict {
    let get = |name: &str| prods.iter().find(|p| p.name == name);
    let Some(trigger) = when.path.first().and_then(|n| get(n)) else {
        return Verdict::Compatible;
    };
    if when.path.len() > 1 {
        // The rule is about a nested object, which the caller gives. A trigger that runs through a
        // field the emit function or the writer supplies is outside the analysis.
        return if trigger.supplied() {
            Verdict::Unsupported(format!(
                "@parley_vous_when has a trigger path through `{}`, which the emit function or the writer supplies",
                trigger.name
            ))
        } else {
            Verdict::Compatible
        };
    }

    // Which branches can a call reach: the trigger holds, and it does not. JSON Schema's `if` is
    // true for a present value that equals, and for an absent property too when the rule is not
    // guarded; a guarded rule's `if` is false for an absent property, which takes the `else`.
    let can_be_absent = trigger.presence == Presence::Optional;
    let holds = trigger.domain.can_be(&when.equals) || (can_be_absent && !when.guarded);
    let fails = trigger.domain.can_differ_from(&when.equals) || (can_be_absent && when.guarded);

    if holds {
        for (name, value) in &when.set {
            let Some(target) = get(name).filter(|t| t.supplied()) else {
                continue;
            };
            // A supplied field must already be the value the rule sets: the trigger itself being
            // that field makes it so, otherwise the field must be fixed to it.
            let fixed = target.domain == Domain::Fixed(value.clone());
            let is_trigger = target.name == trigger.name && when.equals == *value;
            if !fixed && !is_trigger {
                return Verdict::Incompatible(format!(
                    "@parley_vous_when sets `{name}`, which the emit function or the writer supplies with a value the rule cannot know, so emitted lines would fail the message's schema; remove `{name}` from `set`"
                ));
            }
        }
    }
    if fails && when.forbid_otherwise && !when.require.is_empty() {
        let all_present = when
            .require
            .iter()
            .all(|r| get(r).is_some_and(|p| p.presence == Presence::Always));
        let any_supplied = when
            .require
            .iter()
            .any(|r| get(r).is_some_and(Production::supplied));
        if all_present && any_supplied {
            let field = when
                .require
                .iter()
                .find(|r| get(r).is_some_and(Production::supplied))
                .map_or("", String::as_str);
            return Verdict::Incompatible(format!(
                "@parley_vous_when can forbid `{field}` (when `{}` is not {}), but every emitted line carries `{field}` (the emit function or the writer supplies it, spec section 1.3), so the rule cannot hold for every emitted line; remove `{field}` from the rule",
                trigger.name, when.equals
            ));
        }
    }
    Verdict::Compatible
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prod(name: &str, supplier: Supplier, presence: Presence, domain: Domain) -> Production {
        Production {
            name: name.to_owned(),
            supplier,
            presence,
            domain,
            declared: true,
        }
    }

    /// A rule that fires on `enabled` equal to `true` and sets the stamped `seq` to 5.
    fn sets_seq_when_enabled(guarded: bool) -> When {
        When {
            path: vec!["enabled".to_owned()],
            equals: json!(true),
            guarded,
            require: Vec::new(),
            forbid_otherwise: false,
            set: [("seq".to_owned(), json!(5))].into_iter().collect(),
        }
    }

    /// A synthetic checker-state test: it hands the checker a state the vocabulary would refuse (a
    /// constant `false` against a rule that waits for `true`), because that is the only way to
    /// reach the holding branch by absence alone. This is about an optional trigger: an optional
    /// constant must match the value the vocabulary validated, and any other optional caller field
    /// keeps its declared domain, so from SDL a present value reaches the holding branch whenever
    /// absence does, and the absent term of `holds` changes no SDL outcome for it; this test pins
    /// it. It is not true of a stamped trigger, whose domain is the writer's narrower one: `seq`
    /// starts at 1, so a rule on `seq` with `equals: 0` (which the vocabulary accepts) never holds.
    ///
    /// The SDL coverage of absence is the other side, the forbidding branch of a guarded rule and
    /// the unguarded rule that never forbids: `an_unguarded_trigger_holds_when_an_optional_field_is_absent`
    /// and `a_rule_on_an_optional_constant_trigger_is_refused_because_the_caller_can_omit_it` in
    /// `tests/bindings_names.rs`. Both fail when absence is dropped from `fails`; neither fails when
    /// it is dropped from `holds`.
    #[test]
    fn absence_is_the_only_way_to_reach_the_holding_branch() {
        // `enabled` is an optional constant `false`: a present value never equals `true`, so the
        // holding branch is reached by absence alone, and only when the rule is unguarded.
        let prods = [
            prod(
                "enabled",
                Supplier::Caller,
                Presence::Optional,
                Domain::Fixed(json!(false)),
            ),
            prod(
                "seq",
                Supplier::Writer,
                Presence::Always,
                Domain::Interval(1, SAFE_MAX),
            ),
        ];
        // Unguarded: absent `enabled` holds, the rule sets `seq` to 5, and the writer stamps any
        // `seq`: incompatible.
        assert!(matches!(
            check_when(&sets_seq_when_enabled(false), &prods),
            Verdict::Incompatible(_)
        ));
        // Guarded: absent `enabled` is not a match, and no present value is: unreachable.
        assert_eq!(
            check_when(&sets_seq_when_enabled(true), &prods),
            Verdict::Compatible
        );
        // The field is present whenever the function or the writer supplies it, so absence adds
        // nothing there.
        let always = [
            prod(
                "enabled",
                Supplier::Emitter,
                Presence::Always,
                Domain::Fixed(json!(false)),
            ),
            prod(
                "seq",
                Supplier::Writer,
                Presence::Always,
                Domain::Interval(1, SAFE_MAX),
            ),
        ];
        assert_eq!(
            check_when(&sets_seq_when_enabled(false), &always),
            Verdict::Compatible
        );
    }

    #[test]
    fn the_smallest_integer_is_not_fillable_and_does_not_panic() {
        assert!(!is_fillable(&json!(i64::MIN)));
        assert!(!is_fillable(&json!(i64::MAX)));
        assert!(!is_fillable(&json!(-SAFE_MAX - 1)));
        assert!(is_fillable(&json!(-SAFE_MAX)));
        assert!(is_fillable(&json!(SAFE_MAX)));
        assert!(!is_fillable(&json!(u64::MAX)));
    }
}
