use std::path::Path;

const REQUIRED: &str = "catalog/aws-api.catalog";

fn main() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(REQUIRED);
    println!("cargo:rerun-if-changed={}", path.display());
    // Windows reserves 1 MiB for the main thread and Linux 8 MiB; command
    // futures are sized for the latter.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let flag = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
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
