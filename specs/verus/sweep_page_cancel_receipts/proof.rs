use std::io::Write as _;
use vstd::prelude::*;
verus! {
fn settle(reply: u8) -> (out: (u8, bool))
    requires reply <= 3
    ensures out.0 == if reply < 2 { 1u8 } else { reply },
            out.1 <==> reply == 0,
{
    match reply {
        0 => (1, true),
        1 => (1, false),
        _ => (reply, false),
    }
}
}
fn main() {
    for reply in 0..=3 {
        let (out, requeued) = settle(reply);
        if let Err(error) = writeln!(
            std::io::stdout().lock(),
            "<<{}, {}, {}>>",
            reply,
            out,
            u8::from(requeued)
        ) {
            panic!("failed printing to stdout: {error}");
        }
    }
}
