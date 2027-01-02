use std::io::Write as _;
use vstd::prelude::*;

verus! {
    fn outcome(is_release: bool, present: bool, a: bool, o: bool, e: bool, c: bool, until: i64, now: i64, proposed: i64, _cached: i64)
        -> (result: (u8,i64))
        ensures
            (!present || !(a && o && e && c)) ==> result == (0u8,until),
            (present && (a && o && e && c) && is_release && until == 0) ==> result == (1u8,0i64),
            (present && (a && o && e && c) && is_release && until != 0) ==> result == (2u8,0i64),
            (present && (a && o && e && c) && !is_release && until <= now) ==> result == (0u8,until),
            (present && (a && o && e && c) && !is_release && until > now) ==> (
                result.0 == 3u8 &&
                result.1 >= until && result.1 >= proposed &&
                (result.1 == until || result.1 == proposed)
            ),
    {
        if !present || !(a && o && e && c) {
            return (0,until);
        }
        if is_release {
            if until == 0 { (1,0) } else { (2,0) }
        } else if until <= now {
            (0,until)
        } else {
            (3,if proposed > until { proposed } else { until })
        }
    }
}

#[derive(Clone, Copy)]
struct LeaseCase {
    action: u8,
    phase: usize,
    until: i64,
    a: bool,
    o: bool,
    e: bool,
    c: bool,
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn emit_cached(case: LeaseCase, cached: i64) {
    let (code, deadline) = outcome(
        case.action == 0,
        case.phase != 0,
        case.a,
        case.o,
        case.e,
        case.c,
        case.until,
        70000,
        100000,
        cached,
    );
    emit(format_args!(
        "{},{},{},{},{},{},{},{cached},{code},{deadline}",
        case.action, case.phase, case.a, case.o, case.e, case.c
    ));
}

fn emit_epoch(case: LeaseCase, e: bool) {
    for c in [false, true] {
        for cached in [69999, 110001] {
            emit_cached(LeaseCase { e, c, ..case }, cached);
        }
    }
}

fn emit_flags(case: LeaseCase) {
    for e in [false, true] {
        emit_epoch(case, e);
    }
}

fn emit_access(case: LeaseCase) {
    for a in [false, true] {
        for o in [false, true] {
            emit_flags(LeaseCase { a, o, ..case });
        }
    }
}

fn main() {
    for action in 0..2 {
        for (phase, until) in [0, 0, 69999, 70000, 70001, 110000].into_iter().enumerate() {
            emit_access(LeaseCase {
                action,
                phase,
                until,
                a: false,
                o: false,
                e: false,
                c: false,
            });
        }
    }
}
