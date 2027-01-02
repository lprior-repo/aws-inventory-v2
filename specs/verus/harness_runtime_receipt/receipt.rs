use std::io::Write as _;
use vstd::prelude::*;

verus! {
enum Cause { ExitZero, ExitNonzero, TimeoutRelease, SpawnIo, WaitIo, KillIo }
enum Report { Ok, CommandFailed, Deadline, Io }
struct Receipt { report: Report, reaped: bool }

fn finish(cause: Cause) -> (result: Receipt)
    ensures
        (result.report is Ok) == (cause is ExitZero),
        (result.report is CommandFailed) == (cause is ExitNonzero),
        (result.report is Deadline) == (cause is TimeoutRelease),
        (result.report is Io) == (cause is SpawnIo || cause is WaitIo || cause is KillIo),
        result.reaped == (cause is ExitZero || cause is ExitNonzero || cause is TimeoutRelease),
        (result.report is Deadline) ==> result.reaped,
{
    match cause {
        Cause::ExitZero => Receipt { report: Report::Ok, reaped: true },
        Cause::ExitNonzero => Receipt { report: Report::CommandFailed, reaped: true },
        Cause::TimeoutRelease => Receipt { report: Report::Deadline, reaped: true },
        Cause::SpawnIo | Cause::WaitIo | Cause::KillIo =>
            Receipt { report: Report::Io, reaped: false },
    }
}

}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn main() {
    for (case, cause) in [
        ("ExitZero", Cause::ExitZero),
        ("ExitNonzero", Cause::ExitNonzero),
        ("TimeoutRelease", Cause::TimeoutRelease),
        ("SpawnIo", Cause::SpawnIo),
        ("WaitIo", Cause::WaitIo),
        ("KillIo", Cause::KillIo),
    ] {
        let result = finish(cause);
        let report = match result.report {
            Report::Ok => "Ok",
            Report::CommandFailed => "CommandFailed",
            Report::Deadline => "Deadline",
            Report::Io => "Io",
        };
        emit(format_args!("{case}\t{report}\t{}", result.reaped));
    }
}
