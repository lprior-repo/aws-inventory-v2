use std::io::Write as _;
use vstd::prelude::*;
verus! {
enum Failure { None, Signal, Children, Database }
struct Outcome { waited: bool, retain: bool, failure: Failure }

fn finish_decision(keep: bool, interrupted: bool, signal_ok: bool, children_ok: bool, database_ok: bool)
    -> (out: Outcome)
    ensures
        out.waited == (keep && !interrupted),
        out.retain == (keep && !interrupted && signal_ok),
        (out.failure is Signal) == (keep && !interrupted && !signal_ok),
        (out.failure is Children) == (!children_ok && !(keep && !interrupted && !signal_ok)),
        (out.failure is Database) == (!database_ok && children_ok
            && !(keep && !interrupted)),
        (out.failure is None) == (children_ok
            && ((keep && !interrupted && signal_ok) || (!(keep && !interrupted) && database_ok))),
{
    let waited = keep && !interrupted;
    let retain = waited && signal_ok;
    let failure = if waited && !signal_ok {
        Failure::Signal
    } else if !children_ok {
        Failure::Children
    } else if !retain && !database_ok {
        Failure::Database
    } else {
        Failure::None
    };
    Outcome { waited, retain, failure }
}
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn emit_case(keep: bool, interrupted: bool, signal: bool, children: bool, db: bool) {
    let out = finish_decision(keep, interrupted, signal, children, db);
    let failure = match out.failure {
        Failure::None => "ok",
        Failure::Signal => "signal",
        Failure::Children => "children",
        Failure::Database => "database",
    };
    emit(format_args!(
        "case,{keep},{interrupted},{},{},{},{failure}",
        if !out.waited {
            "none"
        } else if signal {
            "ok"
        } else {
            "error"
        },
        if children { "ok" } else { "error" },
        if out.retain {
            "retain-requested"
        } else if db {
            "finish-ok"
        } else {
            "finish-error"
        }
    ));
}

fn emit_signal(keep: bool, interrupted: bool, signal: bool) {
    for children in [false, true] {
        for db in [false, true] {
            emit_case(keep, interrupted, signal, children, db);
        }
    }
}

fn emit_interrupted(keep: bool, interrupted: bool) {
    for signal in [false, true] {
        emit_signal(keep, interrupted, signal);
    }
}

fn main() {
    for keep in [false, true] {
        for interrupted in [false, true] {
            emit_interrupted(keep, interrupted);
        }
    }
}
