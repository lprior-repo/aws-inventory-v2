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

fn main() {
    for writer in [2_u8, 3] {
        for snapshot in [0_u8, 1, 2, 3] {
            for destination in [0_u8, 1, 2, 3] {
                println!("RECEIPT {writer} {snapshot} {destination} {}", decide(writer, snapshot, destination));
            }
        }
    }
}
