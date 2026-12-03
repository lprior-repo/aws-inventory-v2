//! Generate decoders from the pinned Smithy models at build time.
//!
//! Models default to the repository's `.local/aws-models` submodule; set
//! `FASTPATH_MODELS` to another checkout of aws/api-models-aws `models/`.

use std::path::PathBuf;

/// (model path under `models/`, Rust module, operations)
const SERVICES: &[(&str, &str, &[&str])] = &[
    (
        "resource-explorer-2/service/2022-07-28/resource-explorer-2-2022-07-28.json",
        "resource_explorer_2",
        &["ListViews", "ListResources"],
    ),
    (
        "iam/service/2010-05-08/iam-2010-05-08.json",
        "iam",
        &["ListRoles"],
    ),
    (
        "ec2/service/2016-11-15/ec2-2016-11-15.json",
        "ec2",
        &["DescribeInstances"],
    ),
];

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let models = std::env::var_os("FASTPATH_MODELS")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("../../../.local/aws-models/models"));
    println!("cargo:rerun-if-env-changed=FASTPATH_MODELS");
    let mut code = String::new();
    for (path, module, ops) in SERVICES {
        let file = models.join(path);
        println!("cargo:rerun-if-changed={}", file.display());
        let json = std::fs::read_to_string(&file)
            .unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
        code.push_str(
            &fastpath_codegen::generate(&json, module, ops)
                .unwrap_or_else(|e| panic!("{path}: {e}")),
        );
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("generated.rs");
    std::fs::write(out, code).unwrap();
}
