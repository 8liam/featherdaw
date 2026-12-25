//! Sets `cfg(optimised)` when the crate is compiled with optimisations.
//!
//! Tests that compare rendered audio bit for bit need it: LLVM fuses some
//! sine and cosine calls when it optimises, which rounds differently.
//! `debug_assertions` cannot tell, because CI turns both on.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(optimised)");
    if std::env::var("OPT_LEVEL").is_ok_and(|level| level != "0") {
        println!("cargo::rustc-cfg=optimised");
    }
}
