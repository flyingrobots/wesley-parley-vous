//! The generated modules are included by `#[path]` from another package, and cargo does not see
//! a change to them in a target directory that is already warm: a golden with a broken link would
//! pass. Say so to cargo (flyingrobots/wesley-parley-vous#20).

fn main() {
    println!("cargo:rerun-if-changed=../wesley-parley-vous/tests/golden");
    println!("cargo:rerun-if-changed=build.rs");
}
