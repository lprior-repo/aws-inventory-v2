use std::{env, path::Path};

fn main() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("catalog/aws-api.catalog");
    println!("cargo:rerun-if-changed={}", path.display());
    if env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let flag = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            "/STACK:8388608"
        } else {
            "-Wl,--stack,8388608"
        };
        println!("cargo:rustc-link-arg-bins={flag}");
    }
    if path.is_file() {
        return Ok(());
    }
    Err(format!(
        "missing generated catalog file {}; run `moon run aws-inventory:catalog-bootstrap` to prepare the reviewed inputs, pinned models and catalog",
        path.display()
    ))
}
