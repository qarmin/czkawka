//! Message ids of the English (fallback) translations of Cedinia as Rust constants: a misspelled id does not compile.

const FALLBACK: &str = "i18n/en/cedinia.ftl";

fn main() {
    println!("cargo::rerun-if-changed={FALLBACK}");
    println!("cargo::rerun-if-changed=build.rs");
    let source = std::fs::read_to_string(FALLBACK).expect("the Cedinia translations are part of the repository");
    let code = zelazo_i18n::rust_constants(&source).expect("the English translations parse");
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    std::fs::write(std::path::Path::new(&out).join("ids.rs"), code).expect("OUT_DIR is writable");
}
