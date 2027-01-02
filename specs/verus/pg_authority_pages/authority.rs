use std::io::Write as _;
use vstd::prelude::*;

verus! {
pub fn receipt(a:bool,b:bool,p:bool,q:bool,unrelated:bool)->(r:(u8,u8,u8,u8,u8,u8,u8))
ensures
    r.0==if a && b && !unrelated {1u8} else {0u8},
    r.1==if a && b && p && q {2u8} else {1u8},
    r.2==r.1, r.3==r.1-1, r.4==r.3,
    r.5==if a && b {1u8} else {0u8},
    r.6==if p && q {1u8} else {0u8}
{
    let complete=if a && b {1} else {0};
    let prefix=if p && q {1} else {0};
    let mark=if complete==1 && !unrelated {1} else {0};
    let apply=if complete==1 && prefix==1 {1} else {0};
    let misses=1+apply;
    (mark,misses,misses,apply,apply,complete,prefix)
}
}
fn main() {
    for mask in 0_u8..32 {
        let r = receipt(
            mask & 1 != 0,
            mask & 2 != 0,
            mask & 4 != 0,
            mask & 8 != 0,
            mask & 16 != 0,
        );
        if let Err(error) = writeln!(
            std::io::stdout().lock(),
            "{mask},{},{},{},{},{},{},{}",
            r.0,
            r.1,
            r.2,
            r.3,
            r.4,
            r.5,
            r.6
        ) {
            panic!("failed printing to stdout: {error}");
        }
    }
}
