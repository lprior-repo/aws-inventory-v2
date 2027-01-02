use std::io::Write as _;
use vstd::prelude::*;

verus! {
const CAP: usize = 33554432;
fn step(used: usize, bytes: usize) -> (out: (usize, u8))
    requires used <= CAP
    ensures
        out.0 <= CAP,
        out.1 == if used as int + bytes as int <= CAP as int { 1u8 } else { 0u8 },
        out.0 == if used as int + bytes as int <= CAP as int {
            used as int + bytes as int
        } else { used as int },
{
    if bytes <= CAP - used {
        (used + bytes, 1)
    } else {
        (used, 0)
    }
}

}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn main() {
    let table = [0, 1, CAP - 1, CAP, CAP + 1, usize::MAX];
    for (a, first_bytes) in table.into_iter().enumerate() {
        for (b, second_bytes) in table.into_iter().enumerate() {
            let (u1, r1) = step(0, first_bytes);
            let (u2, r2) = step(u1, second_bytes);
            emit(format_args!("{a},{b},{u1},{r1},{u2},{r2}"));
        }
    }
}
