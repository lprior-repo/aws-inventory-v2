use vstd::prelude::*;

verus! {
spec fn eligible_for_read(o:u8,b:u8,i:u8)->bool { o==0 && b==0 && i==0 }
spec fn eligible_for_finish(o:u8,b:u8,i:u8,r:u8,n:u8)->bool {
    eligible_for_read(o,b,i) && r==0 && n==0
}

spec fn label(o:u8,b:u8,i:u8,r:u8,n:u8,f:u8)->u8 {
    if o==1 { 4 }
    else if o!=0 { 1 }
    else if b==1 { 2 }
    else if i==1 { 3 }
    else if r==1 { 5 }
    else if r!=0 { 1 }
    else if n==1 { 6 }
    else if f==1 { 7 }
    else if f==4 { 8 }
    else if f!=0 { 1 }
    else { 0 }
}

fn receipt(o:u8,b:u8,i:u8,r:u8,n:u8,f:u8)-> (ret:(u8,u8))
    requires o<=3,b<=1,i<=1,r<=3,n<=1,f<=4,
    ensures
        ret.0 == label(o,b,i,r,n,f),
        (ret.0 == 0) <==> (eligible_for_finish(o,b,i,r,n) && f==0),
        (ret.1 >= 1) <==> (o!=3),
        (ret.1 >= 2) <==> (eligible_for_read(o,b,i) && r!=3),
        (ret.1 == 3) <==> (eligible_for_finish(o,b,i,r,n) && f!=3),
        0<=ret.1<=3,
{
    match o {
        0=>{},
        1=>return (4,1),
        2=>return (1,1),
        _=>return (1,0),
    }
    if b!=0 { return (2,1); }
    if i!=0 { return (3,1); }
    match r {
        0=>{},
        1=>return (5,2),
        2=>return (1,2),
        _=>return (1,1),
    }
    if n!=0 { return (6,2); }
    match f {
        0=>(0,3),
        1=>(7,3),
        2=>(1,3),
        3=>(1,2),
        _=>(8,3),
    }
}

#[verifier::external_body]
fn main() {
    let labels=["page","cancel","budget","input","openerr","readerr","output","finisherr","timeout"];
    let ports=["","O","OR","ORF"];
    for o in 0..4{for b in 0..2{for i in 0..2{for r in 0..4{for n in 0..2{for f in 0..5{
        let (label,log)=receipt(o,b,i,r,n,f);
        println!("{o}{b}{i}{r}{n}{f}|{}|{}",labels[usize::from(label)],ports[usize::from(log)]);
    }}}}}}
}
}
