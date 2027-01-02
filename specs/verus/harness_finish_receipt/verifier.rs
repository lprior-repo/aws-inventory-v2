use std::io::Write as _;
use vstd::prelude::*;

verus! {
fn finish(result: u8, cleanup: u8) -> (out: (u8, u8))
    requires result <= 2, cleanup <= 2,
    ensures
        result == 0 && cleanup == 0 ==> out == (0u8, 0u8),
        result != 0 && cleanup == 0 ==> out == (result, 1u8),
        result == 0 && cleanup != 0 ==> out == (cleanup, 2u8),
        result != 0 && cleanup != 0 ==> out == (1u8, 3u8),
{
    if result == 0 {
        if cleanup == 0 { (0, 0) } else { (cleanup, 2) }
    } else if cleanup == 0 {
        (result, 1)
    } else {
        (1, 3)
    }
}

}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn main() {
    let inputs = ["ok", "invalid", "io"];
    let kinds = ["value", "invalid", "io"];
    let messages = [
        "payload",
        "operation",
        "cleanup",
        "operation; cleanup failed: cleanup",
    ];
    for r in 0..=2 {
        for c in 0..=2 {
            let (kind, message) = finish(r, c);
            emit(format_args!(
                "{}|{}|{}|{}",
                inputs[r as usize],
                inputs[c as usize],
                kinds[kind as usize],
                messages[message as usize]
            ));
        }
    }
}
