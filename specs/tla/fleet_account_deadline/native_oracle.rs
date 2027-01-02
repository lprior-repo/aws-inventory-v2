use std::{env, fs, io, io::Write, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or(io::Error::other("expected repository root"))?,
    );
    let outcomes = fs::read_to_string(root.join("crates/fleet-core/src/outcome.rs"))?;
    let body = fs::read_to_string(root.join("crates/fleet/src/orchestration.rs"))?;
    let outcome_text = slice(&outcomes, "pub enum Outcome {", "\n}")?;
    let decision = slice(&body, "fn observed_result(", "\nasync fn drain")?;
    let mut output = io::stdout().lock();
    writeln!(
        output,
        "#[derive(Copy,Clone,PartialEq)] enum Outcome {{{outcome_text}\n}}"
    )?;
    writeln!(
        output,
        "struct AccountReport;\nstruct RunFailure {{ outcome: Outcome, code: &'static str }}"
    )?;
    writeln!(output, "fn observed_result({decision}")?;
    write!(output, "{HARNESS}")?;
    Ok(())
}

fn slice<'a>(input: &'a str, start: &str, end: &str) -> io::Result<&'a str> {
    input
        .split_once(start)
        .and_then(|(_, tail)| tail.split_once(end))
        .map(|(source, _)| source)
        .ok_or_else(|| io::Error::other(format!("source markers not found: {start} / {end}")))
}

const HARNESS: &str = r#"
use std::io::Write;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let outcomes = [Outcome::Complete, Outcome::Partial, Outcome::Failed,
        Outcome::Cancelled, Outcome::TimedOut, Outcome::Busy, Outcome::ContractMismatch];
    let codes = ["cancelled", "account_deadline", "shutdown_deadline_leases_may_remain", "other"];
    for (i, outcome) in std::iter::once(None).chain(outcomes.into_iter().map(Some)).enumerate() {
        for (j, code) in std::iter::once(None).chain(codes.into_iter().map(Some)).enumerate() {
            for c in [false,true] { for e in [false,true] {
                let input = match (outcome, code) {
                    (None, None) => Ok(AccountReport),
                    (Some(outcome), Some(code)) => Err(RunFailure { outcome, code }),
                    _ => continue,
                };
                let (o,k) = match observed_result(input, c, e) {
                    Ok(_) => (0,0),
                    Err(f) => (
                        outcomes.iter().position(|x| *x == f.outcome).ok_or("unexpected outcome")? + 1,
                        codes.iter().position(|x| *x == f.code).ok_or("unexpected receipt code")? + 1,
                    ),
                };
                writeln!(std::io::stdout().lock(), "<< <<{}, {}>>, {}, {}, <<{}, {}>> >>",i,j,c as u8,e as u8,o,k)?;
            }}
        }
    }
    Ok(())
}
"#;
