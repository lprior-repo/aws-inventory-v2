use std::io::Write as _;
use vstd::prelude::*;
verus! {
pub open spec fn classification(o:u8,k:u8,c:bool,e:bool) -> (u8,u8) {
    if !c && !e { (o,k) }
    else if c && k == 3 { (4,3) }
    else if e && !c && k == 3 { (5,3) }
    else if c && o != 4 { (4,1) }
    else if e && !c && o != 5 { (5,2) }
    else { (o,k) }
}
pub fn settlement(o:u8,k:u8,c:bool,e:bool) -> (r:(u8,u8))
    ensures r == classification(o,k,c,e),
            k == 3 ==> r.1 == 3,
            c ==> r.0 == 4,
            !c && e ==> r.0 == 5,
            !c && !e ==> r == (o,k),
{
    if !c && !e { return (o,k); }
    let (expected,code) = if c { (4,1) } else { (5,2) };
    if k == 3 { (expected,k) }
    else if o == expected { (o,k) }
    else { (expected,code) }
}
}
fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn emit_flags(i: u8, j: u8, c: bool) {
    for e in [false, true] {
        let (o, k) = settlement(i, j, c, e);
        emit(format_args!(
            "<< <<{i}, {j}>>, {}, {}, <<{o}, {k}>> >>",
            c as u8, e as u8
        ));
    }
}

fn emit_column(i: u8, j: u8) {
    if (i == 0) != (j == 0) {
        return;
    }
    for c in [false, true] {
        emit_flags(i, j, c);
    }
}

fn emit_row(i: u8) {
    for j in 0..=4 {
        emit_column(i, j);
    }
}

fn main() {
    for i in 0..=7 {
        emit_row(i);
    }
}
