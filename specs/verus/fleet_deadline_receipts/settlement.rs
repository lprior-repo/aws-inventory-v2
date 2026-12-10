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
fn main() {
    for i in 0..=7 {
        for j in 0..=4 {
            if (i==0) != (j==0) { continue; }
            for c in [false,true] { for e in [false,true] {
                let (o,k) = settlement(i,j,c,e);
                println!("<< <<{}, {}>>, {}, {}, <<{}, {}>> >>",i,j,c as u8,e as u8,o,k);
            }}
        }
    }
}
