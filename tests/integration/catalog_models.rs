#[test]
fn catalog_models_reports_embedded_bytes_without_json() -> Result<(), Box<dyn std::error::Error>> {
    check!(
        !include_bytes!("../../catalog/aws-api.catalog").is_empty(),
        "generate catalog first: moon run aws-inventory:catalog-bootstrap"
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["catalog", "--models"])
        .env("TOKIO_WORKER_THREADS", "0")
        .output()?;
    check!(
        output.status.code() == Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    check!(
        output.stderr.is_empty(),
        "stderr was not empty: {:?}",
        output.stderr
    );
    check!(
        output.stdout == include_bytes!("../../catalog/aws-models.report"),
        "catalog models output differs from report"
    );
    Ok(())
}
