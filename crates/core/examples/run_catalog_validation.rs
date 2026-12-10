//! Run alternating, fresh-process catalog-validation probes with child CPU receipts.

#[cfg(unix)]
#[path = "catalog_validation/runner.rs"]
mod runner;

#[cfg(unix)]
#[path = "catalog_validation/mod.rs"]
mod catalog_validation;

#[cfg(unix)]
fn main() -> std::process::ExitCode {
    runner::main()
}

#[cfg(not(unix))]
fn main() -> std::process::ExitCode {
    eprintln!("catalog validation process CPU measurement requires Unix getrusage");
    std::process::ExitCode::from(2)
}
