use std::path::Path;

const REQUIRED: &str = "catalog/aws-api.catalog";

fn main() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(REQUIRED);
    println!("cargo:rerun-if-changed={}", path.display());
    if path.is_file() {
        return Ok(());
    }
    Err(format!(
        "missing generated catalog file {}; run `cargo run --locked -p inventory-harness --no-default-features --bin inventory-catalog-bootstrap -- --root .`",
        path.display()
    ))
}
