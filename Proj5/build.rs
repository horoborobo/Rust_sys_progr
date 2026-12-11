// Link the shipped DLL without the C runtime startup objects.
//
// The module is `no_std`, so the only startup work it needs is the system
// entry point `DllMain`. Pointing the PE entry at `DllMain` directly removes
// the UCRT dependency that `DllMainCRTStartup` would otherwise add.
//
// Only the release library is linked this way. Debug/test targets keep the
// regular Rust startup so that `cargo test` can link its std-based harness.
//
// `GetInterface` is a normal `#[no_mangle] pub extern` export; `--entry`
// only controls the PE entry point and does not remove other exports.

use std::env;

fn main() {
    if env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }

    println!("cargo:rustc-link-arg=-nostartfiles");
    println!("cargo:rustc-link-arg=-Wl,--entry,DllMain");
}
