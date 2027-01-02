use vstd::prelude::*;
verus! {
pub open spec fn authority(state: u8) -> bool { state == 2 }
pub open spec fn present(state: u8, outcome: u8) -> bool { state != 0 && outcome != 0 }
pub open spec fn veto(state: u8, outcome: u8) -> bool { authority(state) && outcome != 1 }
pub fn joined(w: u8, o: u8, t: i64) -> (r: Option<i64>)
    ensures
        present(w,o) ==> r == Some(t),
        !present(w,o) ==> r == None,
{
    if w != 0 && o != 0 { Some(t) } else { None }
}
pub fn maximum(x: Option<i64>, y: Option<i64>, missing: i64) -> (r: i64)
    ensures
        x is None && y is None ==> r == missing,
        x is Some ==> r >= x->Some_0,
        y is Some ==> r >= y->Some_0,
        x is Some || y is Some ==> (x is Some && r == x->Some_0) || (y is Some && r == y->Some_0),
{
    match (x,y) {
        (Some(a),Some(b)) => if a >= b { a } else { b },
        (Some(a),None) | (None,Some(a)) => a,
        (None,None) => missing,
    }
}
pub fn project(w: (u8,u8), o: (u8,u8), t: (i64,i64), prior: (i64,i64), fallback: i64) -> (r: (i64,i64))
    ensures
        prior.0 != 0 || veto(w.0,o.0) || veto(w.1,o.1) ==> r == prior,
        prior.0 == 0 && !veto(w.0,o.0) && !veto(w.1,o.1) ==> {
            &&& r.0 == 1
            &&& !present(w.0,o.0) && !present(w.1,o.1) ==> r.1 == fallback
            &&& present(w.0,o.0) ==> r.1 >= t.0
            &&& present(w.1,o.1) ==> r.1 >= t.1
            &&& present(w.0,o.0) || present(w.1,o.1) ==>
                (present(w.0,o.0) && r.1 == t.0) || (present(w.1,o.1) && r.1 == t.1)
        },
{
    if prior.0 != 0 || w.0 == 2 && o.0 != 1 || w.1 == 2 && o.1 != 1 {
        prior
    } else {
        (1, maximum(joined(w.0,o.0,t.0),joined(w.1,o.1,t.1),fallback))
    }
}
}

#[verifier::external]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::BufRead;
    for line in std::io::stdin().lock().lines() {
        let l = line?;
        let mut fields = l.split(',');
        let id = fields.next().ok_or("missing id")?;
        let a = fields.next().ok_or("first state")?.parse()?;
        let b = fields.next().ok_or("second state")?.parse()?;
        let c = fields.next().ok_or("first outcome")?.parse()?;
        let d = fields.next().ok_or("second outcome")?.parse()?;
        let e = fields.next().ok_or("first time")?.parse()?;
        let f = fields.next().ok_or("second time")?.parse()?;
        let g = fields.next().ok_or("prior flag")?.parse()?;
        let h = fields.next().ok_or("prior time")?.parse()?;
        if fields.next().is_some() {
            return Err("extra fields".into());
        }
        let (completed, ended_at) = project((a, b), (c, d), (e, f), (g, h), 7);
        use std::io::Write as _;
        if let Err(error) = writeln!(std::io::stdout().lock(), "{id},{completed},{ended_at}") {
            panic!("failed printing to stdout: {error}");
        }
    }
    Ok(())
}
