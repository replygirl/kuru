use std::env;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    // The CLI has no dynamic plugin ABI. On macOS the debug linker otherwise
    // keeps a large export trie of Rust names even after stripping a private
    // packaging copy. Keep local debug symbols and LLVM coverage data intact.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && env::var("PROFILE").as_deref() == Ok("debug")
    {
        println!("cargo::rustc-link-arg-bin=kuru=-Wl,-exported_symbol,_main");
    }
}
