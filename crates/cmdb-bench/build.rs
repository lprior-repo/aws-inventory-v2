use std::path::Path;

const REQUIRED: &[&str] = &["../../catalog/aws-api.catalog"];

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for relative in REQUIRED {
        let path = root.join(relative);
        println!("cargo:rerun-if-changed={}", path.display());
        assert!(
            path.is_file(),
            "missing generated catalog file {}; run `cargo run --locked -p inventory-harness -- catalog bootstrap --root .` from the repository root",
            path.display()
        );
    }
}
