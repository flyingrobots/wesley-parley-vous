//! `wesley-parley-vous`: reads the Wesley IR of a Parley-vous SDL and writes Parley-vous's
//! artefacts.
//!
//! ```text
//! wesley schema lower --schema spec/parley-vous.graphql --json | wesley-parley-vous json-schema --out schemas/
//! wesley schema lower --schema spec/parley-vous.graphql --json | wesley-parley-vous model
//! ```

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage:\n  wesley-parley-vous json-schema --out <dir> [--bundle <file>] [--ir <file>]\n                                                            write <id>.schema.json for every message and\n                                                            <Type>.schema.json for every payload, and\n                                                            with --bundle one 2020-12 document embedding every message\n  wesley-parley-vous typescript --out <file> [--ir <file>]   write the message and payload types as one TypeScript module\n  wesley-parley-vous bindings --out <file> --types <module> [--ir <file>]\n                                                            write each tool message's emits entry, emit function and\n                                                            reader, importing the types from <module> (the typescript output)\n  wesley-parley-vous rust --out <file> [--ir <file>]         write the message and payload types as one Rust module\n  wesley-parley-vous versions --released <dir> [--ir <file>] check every message version against the released snapshots\n  wesley-parley-vous model [--ir <file>]                     print the interpreted model as JSON\n\nThe IR is Wesley's (`wesley schema lower --json`), read from --ir or stdin.";

/// Where `path` leads: the path itself when it exists (following every symbolic link, the last
/// included), otherwise its longest existing ancestor resolved and the rest appended, `..` and `.`
/// applied. A path that does not exist yet resolves to where it would be created, and a dangling
/// symbolic link to where writing through it would create its target.
fn resolve(path: &Path) -> Result<PathBuf, String> {
    resolve_within(path, 40)
}

fn resolve_within(path: &Path, links: u32) -> Result<PathBuf, String> {
    let absolute = std::env::current_dir()
        .map_err(|e| format!("current directory: {e}"))?
        .join(path);
    if std::fs::canonicalize(&absolute).is_err()
        && std::fs::symlink_metadata(&absolute).is_ok_and(|m| m.file_type().is_symlink())
    {
        if links == 0 {
            return Err(format!("{}: too many symbolic links", path.display()));
        }
        let target =
            std::fs::read_link(&absolute).map_err(|e| format!("{}: {e}", path.display()))?;
        let from = absolute.parent().unwrap_or(Path::new("/"));
        return resolve_within(&from.join(target), links - 1);
    }
    let mut rest = Vec::new();
    let mut base = absolute.as_path();
    loop {
        if let Ok(found) = std::fs::canonicalize(base) {
            let mut out = found;
            for part in rest.iter().rev() {
                match part {
                    std::path::Component::ParentDir => {
                        out.pop();
                    }
                    std::path::Component::CurDir => {}
                    other => out.push(other.as_os_str()),
                }
            }
            return Ok(out);
        }
        let Some(parent) = base.parent() else {
            return Err(format!("{}: no existing ancestor", path.display()));
        };
        rest.push(base.components().next_back().expect("a last component"));
        base = parent;
    }
}

/// Refuses a bundle path that leads into `out` or is `out`, after resolving symbolic links and
/// `..`, before anything is created: `out` holds exactly one schema per message, and a bundle
/// there would be read as one more.
fn refuse_inside(out: &Path, bundle: &Path) -> Result<(), String> {
    if resolve(bundle)?.starts_with(resolve(out)?) {
        return Err(format!(
            "--bundle {} is inside --out {}, which holds exactly one schema per message",
            bundle.display(),
            out.display()
        ));
    }
    Ok(())
}

enum Command {
    JsonSchema {
        out: PathBuf,
        bundle: Option<PathBuf>,
    },
    TypeScript {
        out: PathBuf,
    },
    Bindings {
        out: PathBuf,
        types: String,
    },
    Rust {
        out: PathBuf,
    },
    Versions {
        released: PathBuf,
    },
    Model,
}

fn parse(mut args: impl Iterator<Item = String>) -> Result<(Command, Option<PathBuf>), String> {
    let command = args.next();
    let (mut out, mut ir, mut released, mut bundle, mut types) = (None, None, None, None, None);
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--out" => out = Some(PathBuf::from(value()?)),
            "--ir" => ir = Some(PathBuf::from(value()?)),
            "--released" => released = Some(PathBuf::from(value()?)),
            "--bundle" => bundle = Some(PathBuf::from(value()?)),
            "--types" => types = Some(value()?),
            other => return Err(format!("unknown option {other}")),
        }
    }
    let command = match command.as_deref() {
        Some("json-schema") => Command::JsonSchema {
            out: out.ok_or("--out is required")?,
            bundle: bundle.take(),
        },
        Some("typescript") => Command::TypeScript {
            out: out.ok_or("--out is required")?,
        },
        Some("bindings") => Command::Bindings {
            out: out.ok_or("--out is required")?,
            types: types.take().ok_or("--types is required")?,
        },
        Some("rust") => Command::Rust {
            out: out.ok_or("--out is required")?,
        },
        Some("versions") => Command::Versions {
            released: released.ok_or("--released is required")?,
        },
        Some("model") if out.is_none() => Command::Model,
        Some("model") => return Err("model prints to stdout; it takes no --out".into()),
        Some("--help" | "-h") | None => return Err(String::new()),
        Some(other) => return Err(format!("unknown command {other}")),
    };
    if types.is_some() {
        return Err("--types belongs to bindings".into());
    }
    if bundle.is_some() {
        return Err("--bundle belongs to json-schema".into());
    }
    Ok((command, ir))
}

fn run(command: &Command, ir: Option<&PathBuf>) -> Result<(), String> {
    let text = match ir {
        Some(path) => {
            std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?
        }
        None => {
            let mut s = String::new();
            std::io::stdin()
                .read_to_string(&mut s)
                .map_err(|e| format!("stdin: {e}"))?;
            s
        }
    };
    let ir = serde_json::from_str(&text).map_err(|e| format!("IR: {e}"))?;
    let catalog = wesley_parley_vous::catalog(&ir).map_err(|e| e.to_string())?;
    match command {
        Command::JsonSchema { out, bundle } => {
            if let Some(path) = bundle {
                refuse_inside(out, path)?;
            }
            std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
            for d in wesley_parley_vous::json_schema::documents(&catalog) {
                let path = out.join(&d.file_name);
                std::fs::write(&path, wesley_parley_vous::json_schema::print(&d))
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            }
            for d in wesley_parley_vous::json_schema::payload_documents(&catalog) {
                let path = out.join(&d.file_name);
                std::fs::write(&path, wesley_parley_vous::json_schema::print_payload(&d))
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            }
            if let Some(path) = bundle {
                std::fs::write(
                    path,
                    wesley_parley_vous::json_schema::print_bundle(&catalog),
                )
                .map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        Command::TypeScript { out } => {
            let module =
                wesley_parley_vous::typescript::render(&catalog).map_err(|e| e.to_string())?;
            std::fs::write(out, module).map_err(|e| format!("{}: {e}", out.display()))?;
        }
        Command::Bindings { out, types } => {
            let module =
                wesley_parley_vous::bindings::render(&catalog, types).map_err(|e| e.to_string())?;
            std::fs::write(out, module).map_err(|e| format!("{}: {e}", out.display()))?;
        }
        Command::Rust { out } => {
            let module = wesley_parley_vous::rust::render(&catalog).map_err(|e| e.to_string())?;
            std::fs::write(out, module).map_err(|e| format!("{}: {e}", out.display()))?;
        }
        Command::Versions { released } => {
            let verdicts = wesley_parley_vous::versions::check(&catalog, released)
                .map_err(|e| e.to_string())?;
            let versions: std::collections::HashMap<&str, &str> = catalog
                .messages
                .iter()
                .map(|m| (m.id.as_str(), m.version.as_str()))
                .collect();
            let mut failed = 0;
            for (id, verdict) in &verdicts {
                println!(
                    "{id} {}: {verdict:?}",
                    versions.get(id.as_str()).copied().unwrap_or("?")
                );
                if !verdict.is_ok() {
                    failed += 1;
                }
            }
            if failed > 0 {
                return Err(format!("{failed} message version(s) break spec §4.5"));
            }
        }
        Command::Model => {
            let value = serde_json::to_value(&catalog).map_err(|e| e.to_string())?;
            std::io::stdout()
                .write_all(wesley_json_schema::to_document_string(&value).as_bytes())
                .map_err(|e| format!("stdout: {e}"))?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    let (command, ir) = match parse(std::env::args().skip(1)) {
        Ok(parsed) => parsed,
        Err(message) if message.is_empty() => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("wesley-parley-vous: {message}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(&command, ir.as_ref()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("wesley-parley-vous: {message}");
            ExitCode::FAILURE
        }
    }
}
