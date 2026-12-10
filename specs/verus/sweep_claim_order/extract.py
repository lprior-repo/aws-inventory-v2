from hashlib import sha1
from pathlib import Path
import sys
root=Path(sys.argv[1])/'crates/sweep/src/execution'
out=Path(sys.argv[2])
def blob(name, digest):
    raw=(root/name).read_bytes()
    d=sha1(f"blob {len(raw)}\0".encode()+raw).hexdigest()
    if d!=digest: raise SystemExit(f"{name} changed to {d}; revise scope")
    return raw.decode().splitlines(keepends=True)
def lines(raw,first,last):return ''.join(raw[first-1:last])
a=blob("draining/admission.rs","b996d5064f667adf819bb17bdccced5e06e76215")
d=blob("draining.rs","b6a489b27f55c80012c693ff8c7c9aaf142c3520")
s=blob("shared.rs","a2651bfef7943e4881828d9e9bdec7889ee75cc7")
scheduler=blob("scheduler.rs","7c9aa99966fdf817998a3e9051fd83464ad6291b")
admit=lines(a,37,42)+lines(a,66,78)+lines(a,305,308)
(out/'extract.rs').write_text(lines(s,371,380)+lines(d,225,240)+admit+
"fn stage_claim(owned: &Owned, mut reservation:Reservation, leases:Vec<WorkLease>) -> Result<Vec<Admitted>,SweepError> {assert!(leases.len() <= usize::from(reservation.count));let mut admitted=Vec::new();\n"+
lines(d,215,222)+"}\n")
(out/'execution'/'scheduler.rs').write_text(''.join(scheduler))
