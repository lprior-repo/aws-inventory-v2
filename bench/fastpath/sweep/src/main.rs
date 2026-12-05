//! `fastsweep`: inventory one AWS account across all enabled regions into PostgreSQL.

use clap::Parser;
use std::process::ExitCode;
use sweep::config::{Cli, Config};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let json_path = cli.json_report.clone();
    let fd_soft = sweep::limits::raise_open_file_limit();
    let cfg = match Config::from_cli(cli, fd_soft) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("fastsweep: {e}");
            return ExitCode::from(2);
        }
    };
    for warning in &cfg.warnings {
        eprintln!("fastsweep: warning: {warning}");
    }
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            eprintln!("fastsweep: cannot start the runtime: {}", e.kind());
            return ExitCode::from(1);
        }
    };
    let report = match runtime.block_on(sweep::sweep::run(cfg)) {
        Ok(report) => report,
        Err(e) => {
            eprintln!("fastsweep: {e}");
            return ExitCode::from(1);
        }
    };
    print!("{}", report.render());
    if let Some(path) = json_path {
        let text =
            serde_json::to_string_pretty(&report.to_json()).unwrap_or_else(|_| "{}".to_owned());
        if let Err(e) = std::fs::write(&path, text + "\n") {
            eprintln!("fastsweep: cannot write {}: {}", path.display(), e.kind());
            return ExitCode::from(1);
        }
    }
    match report.status {
        "complete" => ExitCode::SUCCESS,
        _ => ExitCode::from(3),
    }
}
