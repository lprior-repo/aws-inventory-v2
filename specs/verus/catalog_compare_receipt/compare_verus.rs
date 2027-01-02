use std::io::Write as _;
use vstd::prelude::*;

verus! {
fn decide(writer: u8, snapshot: u8, destination: u8) -> (out: u8)
    ensures
        (out == 0) <==> (snapshot != destination),
        (out == 1) <==> (snapshot == destination && snapshot == writer),
        (out == 2) <==> (snapshot == destination && snapshot != writer),
{
    if snapshot != destination { 0 }
    else if snapshot == writer { 1 }
    else { 2 }
}
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn emit_snapshot(writer: u8, snapshot: u8) {
    for destination in [0_u8, 1, 2, 3] {
        emit(format_args!(
            "RECEIPT {writer} {snapshot} {destination} {}",
            decide(writer, snapshot, destination)
        ));
    }
}

fn main() {
    for writer in [2_u8, 3] {
        for snapshot in [0_u8, 1, 2, 3] {
            emit_snapshot(writer, snapshot);
        }
    }
}
