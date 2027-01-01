use std::{io::Write, process::ExitCode};

#[cfg(unix)]
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("postgres") {
        let _diagnostic = writeln!(
            std::io::stderr().lock(),
            "usage: inventory-postgres-harness postgres COMMAND [ARG ...]"
        );
        return ExitCode::from(2);
    }
    inventory_harness::postgres::command::run(&args.collect::<Vec<_>>()).await
}

#[cfg(not(unix))]
fn main() -> ExitCode {
    let _diagnostic = writeln!(
        std::io::stderr().lock(),
        "The PostgreSQL harness requires Unix."
    );
    ExitCode::from(2)
}
