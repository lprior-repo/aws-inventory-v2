use std::io::Write as _;
use vstd::prelude::*;

verus! {

fn observe(budget: usize, full: usize, kind: usize) -> (receipt: (usize,usize,usize,usize,usize))
    requires
        0 < budget, budget <= 10_000,
        full <= budget, kind <= 3, full == budget ==> kind <= 2,
    ensures
        receipt.0 as int == full as int + 1,
        receipt.1 as int == (if full == budget { 1int } else { 0int }),
        receipt.2 as int == full as int + if full < budget && kind != 2 { 1int } else { 0int },
        receipt.3 as int == 2 * full as int + if full < budget && kind == 1 { 1int } else { 0int },
        receipt.4 as int == (if full < budget && kind < 2 { 0int } else { kind as int }),
{
    let mut calls = 0usize;
    let mut rows = 0usize;
    while let Some(next) = if calls < full { Some(calls + 1) } else { None }
        invariant calls <= full <= budget <= 10_000, rows == 2 * calls as int,
        decreases full - calls,
    {
        calls = next;
        rows += 2;
    }
    let attempts = calls;
    calls += 1;
    if full == budget {
        (calls,1,attempts,rows,kind)
    } else if kind == 2 {
        (calls,0,attempts,rows,2)
    } else if kind == 3 {
        (calls,0,attempts+1,rows,3)
    } else {
        (calls,0,attempts+1,rows+kind,0)
    }
}

}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn emit_full(budget: usize, full: usize) {
    for kind in 0..(if full == budget { 3 } else { 4 }) {
        let (calls, probes, attempts, rows, outcome) = observe(budget, full, kind);
        emit(format_args!(
            "{budget},{full},{kind},{calls},{probes},{attempts},{rows},{outcome}"
        ));
    }
}

fn emit_starts(budget: usize, starts: Vec<usize>) {
    for full in starts {
        emit_full(budget, full);
    }
}

fn main() {
    for (budget, starts) in [(2usize, vec![0, 1, 2]), (10_000usize, vec![9_999, 10_000])] {
        emit_starts(budget, starts);
    }
}
