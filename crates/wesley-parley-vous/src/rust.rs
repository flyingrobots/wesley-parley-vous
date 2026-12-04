//! Parley-vous's message types in Rust (flyingrobots/parley#123), rendered from the
//! [`model`](crate::model) as a `syn` tree and printed through wesley-rust's `prettyplease`
//! printer.
//!
//! - One struct per message and per object a message reaches, deriving serde's traits. An optional
//!   field is `Option<T>`, absent when `None` and never serialised as `null`.
//!   Read, an absent property is `None` and an explicit `null` is an error naming the field, unless
//!   the schema allows `null` (an optional field holding any JSON value), where `null` is kept. The
//!   module emits the helper that does it, `refuse_null_field`, and one reader per field, named
//!   `deserialize_<type>_<field>`; the helper's name has no such prefix, so no type and field can
//!   produce it. The helper uses only `core` and `serde` paths; whether the whole module builds
//!   under `no_std` is a matter of the paths of its types, not of the helper.
//! - An open object keeps the fields it does not name in a flattened `extra` map, so a reader or a
//!   transforming writer never drops a tool's own fields; a closed object refuses unknown fields.
//! - Every integer is `i64`; any JSON value is `serde_json::Value`; a GraphQL enum and an inline
//!   `@parley_vous_enum` are Rust enums whose variants rename to the wire strings.
//! - A string with a `@parley_vous_format` stays a `String`: the format is written to the JSON Schema only, and the Parley-vous core checks it.
//! - Each message has `SCHEMA_ID` and `SCHEMA_VERSION` constants.
//! - A payload (flyingrobots/wesley-parley-vous#35) is a struct like any other object, with its
//!   description as its doc, and has no such constants.
//!
//! A description is text, not Markdown: its brackets, angle brackets, backticks and the like are
//! escaped, so rustdoc shows it as written and finds no link or HTML in it.
//!
//! Standard and serde paths are fully qualified, so a Parley-vous type named like one cannot shadow
//! it. They are `::core::` and `::alloc::` paths, never `::std::`, so the module builds in a
//! `#![no_std]` crate with `alloc`. The crate that includes it, `std` or not, needs
//! `extern crate alloc;` at its root, and `serde` and `serde_json` with their `alloc` feature.

use std::collections::BTreeMap;

use proc_macro2::{Span, TokenStream};
use quote::quote;
use syn::{parse_quote, Item, LitStr};
use wesley_rust_syntax::{doc_attrs, ident, inner_doc_attrs, naming, print_file, unique_names};

use crate::model::{Catalog, Field, Object, Value};
use crate::Error;

/// Renders the module.
///
/// # Errors
///
/// [`Error::Render`] when two enum names collide.
pub fn render(catalog: &Catalog) -> Result<String, Error> {
    let enums = enum_names(catalog)?;
    let mut items: Vec<Item> = Vec::new();

    let mut declared: Vec<(&String, &Vec<String>)> = enums
        .iter()
        .map(|(name, (values, _))| (name, values))
        .collect();
    declared.sort();
    for (name, values) in declared {
        items.push(enum_item(name, values));
    }
    let refusers = refusers(catalog);
    for o in catalog.objects.values() {
        items.push(struct_item(o, &enums, &refusers));
    }
    for m in &catalog.messages {
        let name = ident(&naming::type_name(&m.object));
        let id = LitStr::new(&m.id, Span::call_site());
        let version = LitStr::new(&m.version, Span::call_site());
        items.push(parse_quote! {
            impl #name {
                /// The message id this type carries in `_schema.id`.
                pub const SCHEMA_ID: &'static str = #id;
                /// The schema version this type carries in `_schema.version`.
                pub const SCHEMA_VERSION: &'static str = #version;
            }
        });
    }

    // An optional field holding any JSON value tells a present `null` from an absent field.
    let keeps_null = catalog
        .objects
        .values()
        .flat_map(|o| o.fields.iter())
        .any(keeps_present_null);
    if keeps_null {
        items.push(parse_quote! {
            /// Deserialises a present value, `null` included, as `Some`; an absent field stays `None`.
            fn deserialize_present<'de, D: ::serde::Deserializer<'de>>(
                deserializer: D,
            ) -> ::core::result::Result<::core::option::Option<::serde_json::Value>, D::Error> {
                <::serde_json::Value as ::serde::Deserialize>::deserialize(deserializer).map(::core::option::Option::Some)
            }
        });
    }

    if !refusers.is_empty() {
        items.push(parse_quote! {
            /// Reads an optional field that the schema does not allow to be `null`: an absent field
            /// stays `None` through `#[serde(default)]`, and a present `null` is an error naming `field`.
            fn refuse_null_field<'de, T, D>(
                deserializer: D,
                field: &'static str,
            ) -> ::core::result::Result<::core::option::Option<T>, D::Error>
            where
                T: ::serde::Deserialize<'de>,
                D: ::serde::Deserializer<'de>,
            {
                match <::core::option::Option<T> as ::serde::Deserialize>::deserialize(deserializer)? {
                    ::core::option::Option::Some(value) => {
                        ::core::result::Result::Ok(::core::option::Option::Some(value))
                    }
                    ::core::option::Option::None => {
                        ::core::result::Result::Err(<D::Error as ::serde::de::Error>::custom(
                            ::core::format_args!(
                                "the field `{field}` must be absent or not null, but it is null"
                            ),
                        ))
                    }
                }
            }
        });
        for (key, name) in &refusers {
            let function = ident(name);
            let field = LitStr::new(&key.1, Span::call_site());
            let ty = field_type(catalog, &enums, key);
            items.push(parse_quote! {
                fn #function<'de, D: ::serde::Deserializer<'de>>(
                    deserializer: D,
                ) -> ::core::result::Result<::core::option::Option<#ty>, D::Error> {
                    refuse_null_field(deserializer, #field)
                }
            });
        }
    }

    let file = syn::File {
        shebang: None,
        attrs: inner_doc_attrs(&format!(
            "Parley-vous's {} types, generated by wesley-parley-vous from Parley-vous's SDL. Do not edit.\n\nThe crate that includes this module, `std` or `no_std`, needs `extern crate alloc;` at its root: the module names `::alloc::` and `::core::` paths and never `::std::`.",
            catalog.kinds()
        )),
        items,
    };
    Ok(print_file(&file))
}

/// Every enum the module declares, by Rust name: a GraphQL enum by its type name, an inline
/// `@parley_vous_enum` as `<Object><Field>`. The key of the inner map is where it is used.
type Enums = BTreeMap<String, (Vec<String>, Vec<(String, String)>)>;

fn enum_names(catalog: &Catalog) -> Result<Enums, Error> {
    let mut out: Enums = BTreeMap::new();
    for o in catalog.objects.values() {
        for f in &o.fields {
            let mut v = &f.value;
            while let Value::List { item, .. } = v {
                v = item;
            }
            if let Value::StringEnum { values, type_name } = v {
                let name = type_name.as_ref().map_or_else(
                    || naming::type_name(&format!("{}_{}", o.name, f.name)),
                    |t| naming::type_name(t),
                );
                let entry = out
                    .entry(name.clone())
                    .or_insert_with(|| (values.clone(), Vec::new()));
                if &entry.0 != values {
                    return Err(Error::Render(format!(
                        "two enums would both be named {name} with different values"
                    )));
                }
                entry.1.push((o.name.clone(), f.name.clone()));
            }
        }
    }
    Ok(out)
}

fn enum_item(name: &str, values: &[String]) -> Item {
    let name = ident(name);
    let variants = unique_names(values, naming::variant_name);
    let arms = values.iter().zip(&variants).map(|(wire, variant)| {
        let variant = ident(variant);
        let wire = LitStr::new(wire, Span::call_site());
        quote! {
            #[serde(rename = #wire)]
            #variant,
        }
    });
    parse_quote! {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, ::serde::Serialize, ::serde::Deserialize)]
        pub enum #name {
            #(#arms)*
        }
    }
}

fn struct_item(o: &Object, enums: &Enums, refusers: &Refusers) -> Item {
    let name = ident(&naming::type_name(&o.name));
    let wire: Vec<String> = o.fields.iter().map(|f| f.name.clone()).collect();
    let mut rust_names = unique_names(&wire, naming::field_name);
    let extra = if o.open {
        // The flattened map takes a name no field uses.
        let all = [wire.clone(), vec!["extra".to_string()]].concat();
        let names = unique_names(&all, naming::field_name);
        rust_names = names[..wire.len()].to_vec();
        Some(ident(&names[wire.len()]))
    } else {
        None
    };
    let fields = o
        .fields
        .iter()
        .zip(&rust_names)
        .map(|(f, rust)| field_tokens(o, f, rust, enums, refusers));
    let extra_field = extra.map(|e| {
        quote! {
            /// Fields this type does not name, kept so they survive a round trip.
            #[serde(flatten)]
            pub #e: ::serde_json::Map<::alloc::string::String, ::serde_json::Value>,
        }
    });
    let closed = (!o.open).then(|| quote! { #[serde(deny_unknown_fields)] });
    let docs = o
        .description
        .as_deref()
        .map(|d| doc_attrs(&escape_docs(d)))
        .unwrap_or_default();
    parse_quote! {
        #(#docs)*
        #[derive(Debug, Clone, PartialEq, ::serde::Serialize, ::serde::Deserialize)]
        #closed
        pub struct #name {
            #(#fields)*
            #extra_field
        }
    }
}

fn field_tokens(
    o: &Object,
    f: &Field,
    rust: &str,
    enums: &Enums,
    refusers: &Refusers,
) -> TokenStream {
    let name = ident(rust);
    let mut docs = f
        .description
        .as_deref()
        .map(escape_docs)
        .unwrap_or_default();
    match &f.value {
        Value::Const { value } => append(
            &mut docs,
            &format!("Always {}.", code_span(&value.to_string())),
        ),
        Value::MessageRef { id, version, .. } => {
            let reference = format!("{{\"id\": \"{id}\", \"version\": \"{version}\"}}");
            append(&mut docs, &format!("Always {}.", code_span(&reference)));
        }
        _ => {}
    }
    let docs = if docs.is_empty() {
        Vec::new()
    } else {
        doc_attrs(&docs)
    };
    let rename = (rust.trim_start_matches("r#") != f.name).then(|| {
        let wire = LitStr::new(&f.name, Span::call_site());
        quote! { #[serde(rename = #wire)] }
    });
    let ty = rust_type(o, f, &f.value, enums);
    if f.required {
        quote! {
            #(#docs)*
            #rename
            pub #name: #ty,
        }
    } else {
        let reader = if keeps_present_null(f) {
            Some("deserialize_present")
        } else {
            refusers
                .get(&(o.name.clone(), f.name.clone()))
                .map(String::as_str)
        };
        let present = reader.map(|name| {
            let name = LitStr::new(name, Span::call_site());
            quote! { deserialize_with = #name, }
        });

        quote! {
            #(#docs)*
            #rename
            #[serde(default, #present skip_serializing_if = "::core::option::Option::is_none")]
            pub #name: ::core::option::Option<#ty>,
        }
    }
}

fn append(docs: &mut String, line: &str) {
    if !docs.is_empty() {
        docs.push_str("\n\n");
    }
    docs.push_str(line);
}

fn rust_type(o: &Object, f: &Field, v: &Value, enums: &Enums) -> TokenStream {
    match v {
        Value::String(_) => quote! { ::alloc::string::String },
        Value::Integer { .. } => quote! { i64 },
        Value::Boolean => quote! { bool },
        Value::Any => quote! { ::serde_json::Value },
        Value::JsonObject { .. } => {
            quote! { ::serde_json::Map<::alloc::string::String, ::serde_json::Value> }
        }
        Value::Const { value } => match value {
            serde_json::Value::String(_) => quote! { ::alloc::string::String },
            serde_json::Value::Bool(_) => quote! { bool },
            serde_json::Value::Number(_) => quote! { i64 },
            _ => quote! { ::serde_json::Value },
        },
        Value::StringEnum { type_name, .. } => {
            let name = type_name.as_ref().map_or_else(
                || naming::type_name(&format!("{}_{}", o.name, f.name)),
                |t| naming::type_name(t),
            );
            debug_assert!(enums.contains_key(&name));
            let name = ident(&name);
            quote! { #name }
        }
        Value::MessageRef { object, .. } | Value::Object { name: object, .. } => {
            let name = ident(&naming::type_name(object));
            quote! { #name }
        }
        Value::List { item, .. } => {
            let item = rust_type(o, f, item, enums);
            quote! { ::alloc::vec::Vec<#item> }
        }
    }
}

/// An optional field that may hold any JSON value, `null` included: Parley-vous's schema leaves it
/// unconstrained, so a present `null` is data and must survive a round trip.
fn keeps_present_null(f: &Field) -> bool {
    !f.required && matches!(f.value, Value::Any)
}

/// Escapes `text` so that rustdoc, which reads a doc comment as CommonMark, shows it as written:
/// no link, no HTML, no code span, no emphasis, no entity, no heading, list, rule or code block,
/// no doctest, and no bare URL (rustdoc warns about one, and `-D warnings` makes that an error).
///
/// Lines end at `\n`, `\r\n` or a lone `\r`, as CommonMark and the doc-comment printer have it.
/// Indentation is dropped, since four spaces or a tab would make a line code and a doctest, and a
/// tab inside a line becomes a space, which clippy asks of a doc comment.
fn escape_docs(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(escape_line)
        .collect::<Vec<_>>()
        .join("\n")
}

fn escape_line(line: &str) -> String {
    let chars: Vec<char> = line
        .trim()
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .collect();
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
    let mut out = String::with_capacity(line.len() + 8);
    // The one character that would make the whole line a marker, if any.
    let marker = line_marker(&chars);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // Rustdoc warns about a URL glued to a letter too, so there is no word check here.
        if let Some(end) = bare_url_end(&chars, i) {
            out.push('<');
            out.extend(&chars[i..end]);
            out.push('>');
            i = end;
            continue;
        }
        let escape = match c {
            '\\' | '`' | '[' | ']' | '<' | '>' | '*' | '&' | '~' | '|' => true,
            // An underscore inside a word is not emphasis.
            '_' => !(i > 0 && word(chars.get(i - 1)) && word(chars.get(i + 1))),
            _ => marker == Some(i),
        };
        if escape {
            out.push('\\');
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Where a line starts a heading, a list, a rule or a setext underline, the index of the character
/// to escape: a `#`; a `-` or `+` with nothing or a space after it; a line of `-` and spaces (a
/// rule, a setext underline or an empty item); a line of `=` (a setext underline); a number and a
/// `.` or `)` with nothing or a space after it.
fn line_marker(chars: &[char]) -> Option<usize> {
    let first = *chars.first()?;
    let after = chars.get(1);
    let ends = |c: Option<&char>| c.is_none() || c == Some(&' ');
    match first {
        '#' => Some(0),
        '-' | '+' if ends(after) => Some(0),
        '-' if chars.iter().all(|c| matches!(c, '-' | ' ')) => Some(0),
        '=' if chars.iter().all(|c| *c == '=') => Some(0),
        d if d.is_ascii_digit() => {
            let digits = chars.iter().take_while(|c| c.is_ascii_digit()).count();
            let marker = chars.get(digits);
            (digits <= 9 && matches!(marker, Some('.' | ')')) && ends(chars.get(digits + 1)))
                .then_some(digits)
        }
        _ => None,
    }
}

/// The end of an `http://` or `https://` URL that starts at `start`, without the punctuation that
/// closes the sentence around it, or `None` when none starts there. The URL is written as an
/// autolink, `<https://...>`, which rustdoc does not call bare.
fn bare_url_end(chars: &[char], start: usize) -> Option<usize> {
    let rest: String = chars[start..].iter().take(8).collect();
    let scheme = ["https://", "http://"]
        .into_iter()
        .find(|s| rest.starts_with(s))?;
    let mut end = start + scheme.len();
    while end < chars.len() && !chars[end].is_whitespace() && !matches!(chars[end], '<' | '>') {
        end += 1;
    }
    while end > start + scheme.len() {
        let last = chars[end - 1];
        let opened = chars[start..end].contains(&'(');
        if matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '"' | ']')
            || (last == ')' && !opened)
        {
            end -= 1;
        } else {
            break;
        }
    }
    (end > start + scheme.len()).then_some(end)
}

/// `text` as a Markdown code span, with a fence longer than any run of backticks inside it.
fn code_span(text: &str) -> String {
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{text}{pad}{fence}")
}

/// An optional field that the schema does not allow to be `null`: every optional field but the one
/// that holds any JSON value. It is read by its own function, which names the field in the error.
fn refuses_null(f: &Field) -> bool {
    !f.required && !keeps_present_null(f)
}

/// Those fields by object and wire name, each with the name of the function that reads it.
type Refusers = BTreeMap<(String, String), String>;

fn refusers(catalog: &Catalog) -> Refusers {
    let keys: Vec<(String, String)> = catalog
        .objects
        .values()
        .flat_map(|o| {
            o.fields
                .iter()
                .filter(|f| refuses_null(f))
                .map(|f| (o.name.clone(), f.name.clone()))
        })
        .collect();
    let wanted: Vec<String> = keys
        .iter()
        .map(|(object, field)| {
            format!(
                "deserialize_{}_{}",
                naming::field_name(&naming::type_name(object)),
                naming::field_name(field).trim_start_matches("r#")
            )
        })
        .collect();
    let names = unique_names(&wanted, |name| name.to_string());
    keys.into_iter().zip(names).collect()
}

/// The type of a field named by object and wire name.
fn field_type(catalog: &Catalog, enums: &Enums, key: &(String, String)) -> TokenStream {
    let o = &catalog.objects[&key.0];
    let f = o
        .fields
        .iter()
        .find(|f| f.name == key.1)
        .expect("a refuser names a field of its object");
    rust_type(o, f, &f.value, enums)
}
