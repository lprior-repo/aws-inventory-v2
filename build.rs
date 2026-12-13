use std::path::Path;

const REQUIRED: &str = "catalog/aws-api.catalog";

fn main() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(REQUIRED);
    println!("cargo:rerun-if-changed={}", path.display());
    if path.is_file() {
        return Ok(());
    }
    Err(format!(
        "missing generated catalog file {}; run `moon run aws-inventory:catalog-bootstrap` to prepare the reviewed inputs, pinned models and catalog",
        path.display()
    ))
}
