//! The generated modules are included by `#[path]` from another package, so say so to cargo:
//! a warm target directory must not hide a change to them.

fn main() {
    println!("cargo:rerun-if-changed=../wesley-parley-vous/tests/golden");
    println!("cargo:rerun-if-changed=build.rs");
}
