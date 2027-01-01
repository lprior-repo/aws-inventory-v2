use std::{io::Write, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let result = match (args.next(), args.next(), args.next()) {
        (Some(flag), Some(root), None) if flag == "--root" => {
            inventory_harness::catalog::bootstrap(Path::new(&root))
        }
        _ => Err(inventory_harness::HarnessError::invalid(
            "usage: inventory-catalog-bootstrap --root <repository>",
        )),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _diagnostic = writeln!(std::io::stderr().lock(), "{error}");
            ExitCode::FAILURE
        }
    }
}
