// Link the demo executable without CRT startup objects. The module is no_std,
// so we provide our own entry point `mainCRTStartup`.

use std::env;

fn main() {
    if env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }

    println!("cargo:rustc-link-arg=-nostartfiles");
    println!("cargo:rustc-link-arg=-Wl,--entry,mainCRTStartup");
}