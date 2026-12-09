use vstd::prelude::*;

verus! {
fn evaluate(kind: u8, e: u8, k: u8, v: u8, bad_e: bool, bad_k: bool, bad_v: bool) -> (r: u8)
    requires kind < 3, e < 4, k < 4, v < 4
    ensures
        (e >= 2) ==> r == (if e == 2 { 1u8 } else { 4u8 }),
        (e < 2 && k >= 2) ==> r == (if k == 2 { 2u8 } else { 4u8 }),
        (e < 2 && k < 2 && v >= 2) ==> r == (if v == 2 { 3u8 } else { 4u8 }),
        (e < 2 && k < 2 && v < 2 && bad_e) ==> r == 5,
        (e < 2 && k < 2 && v < 2 && !bad_e && bad_k) ==> r == 6,
        (e < 2 && k < 2 && v < 2 && !bad_e && !bad_k && bad_v) ==> r == 7,
        (e < 2 && k < 2 && v < 2 && !bad_e && !bad_k && !bad_v) ==>
           r == (if (kind == 0 && e == 1 && k == 0 && v == 0)
                     || (kind == 1 && e == 0 && k == 1 && v == 1)
                     || (kind == 2 && e == 0 && k == 0 && v == 0) { 0u8 } else { 4u8 }),
{
    if e == 2 { return 1; }
    if e == 3 { return 4; }
    if k == 2 { return 2; }
    if k == 3 { return 4; }
    if v == 2 { return 3; }
    if v == 3 { return 4; }
    if bad_e { return 5; }
    if bad_k { return 6; }
    if bad_v { return 7; }
    if (e == 1) != (kind == 0)
        || (k == 1) != (kind == 1)
        || (v == 1) != (kind == 1)
    {
        return 4;
    }
    0
}
}
fn main() {
    let results = ["ok", "element", "key", "value", "ref", "wireelement", "wirekey", "wirevalue"];
    for (kind, tag) in (0..3).zip(["list", "map", "other"]) {
        for e in 0..4 {
            for k in 0..4 {
                for v in 0..4 {
                    for bad in 0..8 {
                        let r = evaluate(kind, e, k, v, bad & 1 != 0, bad & 2 != 0, bad & 4 != 0);
                        if let Some(result) = results.get(usize::from(r)) {
                            println!("REL|{tag}|{e}|{k}|{v}|{bad}|{result}");
                        }
                    }
                }
            }
        }
    }
}
