mod build_identity;
use std::env;

fn main() {
    const VERSION: &str = "SERVICE_LASSO_TUI_BUILD_VERSION";
    const REVISION: &str = "SERVICE_LASSO_TUI_BUILD_REVISION";
    println!("cargo:rerun-if-env-changed={VERSION}");
    println!("cargo:rerun-if-env-changed={REVISION}");
    println!("cargo:rerun-if-changed=build_identity.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let read = |key| {
        env::var_os(key).map(|value| value.into_string().expect("Build metadata must be Unicode"))
    };
    let (version, revision) = build_identity::metadata(read(VERSION), read(REVISION))
        .expect("Product build identity rejected");
    println!("cargo:rustc-env={VERSION}={version}");
    println!("cargo:rustc-env={REVISION}={revision}");
}
