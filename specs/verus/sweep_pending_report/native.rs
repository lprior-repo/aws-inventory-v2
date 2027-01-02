use std::io::Write as _;

struct SweepSummary {
    work_remaining: u64,
}

enum SweepError {
    Operation(&'static str),
}

include!("record_pending.rs");

fn emit_pending(input: u8, pending: u64, exhausted: bool) -> Result<(), &'static str> {
    for prior in [0, 7] {
        let mut summary = SweepSummary {
            work_remaining: prior,
        };
        let result = match record_pending(&mut summary, pending, exhausted) {
            Ok(()) => 0,
            Err(SweepError::Operation(
                "sweep ended with active work; incomplete completion is not reportable",
            )) => 1,
            Err(SweepError::Operation(other)) => return Err(other),
        };
        let remaining = match summary.work_remaining {
            u64::MAX => 2,
            count => count,
        };
        if let Err(error) = writeln!(
            std::io::stdout().lock(),
            "{input} {} {prior} {result} {remaining}",
            u8::from(exhausted)
        ) {
            panic!("failed printing to stdout: {error}");
        }
    }
    Ok(())
}

fn main() -> Result<(), &'static str> {
    for (input, pending) in [(0, 0), (1, 1), (2, u64::MAX)] {
        for exhausted in [false, true] {
            emit_pending(input, pending, exhausted)?;
        }
    }
    Ok(())
}
