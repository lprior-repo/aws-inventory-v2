use std::io::Write as _;
use vstd::prelude::*;
verus! {
pub open spec fn receipt(len:u8,a:u8,b:u8,c:u8) -> (u8,u8) {
    (if len >= 1 && a != 0 { a }
     else if len >= 2 && b != 0 { b }
     else if len >= 3 && c != 0 { c } else { 0 }, len)
}

pub fn join(len:u8,a:u8,b:u8,c:u8) -> (out:(u8,u8))
    requires len <= 3, a <= 3, b <= 3, c <= 3,
    ensures out == receipt(len,a,b,c),
{
    let mut result = 0;
    if len >= 1 && a != 0 { result = a; }
    if len >= 2 && b != 0 && result == 0 { result = b; }
    if len >= 3 && c != 0 && result == 0 { result = c; }
    (result, len)
}
}

fn record(len: u8, a: u8, b: u8, c: u8, out: &mut impl std::io::Write) -> std::io::Result<()> {
    let (result, joined) = join(len, a, b, c);
    writeln!(
        out,
        "<<{}, {}, {}, {}, {}, {}>>",
        len, a, b, c, result, joined
    )
}

fn main() -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    record(0, 0, 0, 0, &mut out)?;
    for a in 0..=3 {
        record(1, a, 0, 0, &mut out)?;
        join_rows(a, &mut out)?;
    }
    Ok(())
}

fn join_rows(a: u8, out: &mut impl std::io::Write) -> std::io::Result<()> {
    for b in 0..=3 {
        record(2, a, b, 0, out)?;
        for c in 0..=3 {
            record(3, a, b, c, out)?;
        }
    }
    Ok(())
}
