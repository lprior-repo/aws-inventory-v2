use vstd::prelude::*;

verus! {
enum Phase { Idle, Check, Sample, Publish, Stop, Allow }

struct View { phase: Phase, observed_cancel: bool, samples: nat }

spec fn inv(s: View) -> bool {
    (s.observed_cancel ==> (s.samples == 0 && s.phase is Stop))
        && ((s.phase is Idle || s.phase is Check || s.phase is Sample) ==> s.samples == 0)
}

spec fn read(s: View, latched: bool) -> View {
    if s.phase is Idle {
        View { phase: if latched { Phase::Stop } else { Phase::Check }, ..s }
    } else { s }
}

spec fn check(s: View, cancelled: bool) -> View {
    if s.phase is Check {
        View { phase: if cancelled { Phase::Stop } else { Phase::Sample },
               observed_cancel: cancelled, samples: s.samples }
    } else { s }
}

spec fn sample(s: View, expired: bool, cancelled_after_check: bool) -> View {
    if s.phase is Sample {
        View { phase: if expired {
                  Phase::Publish
              } else if cancelled_after_check {
                  Phase::Stop
              } else {
                  Phase::Allow
              },
               observed_cancel: s.observed_cancel, samples: s.samples + 1 }
    } else { s }
}

spec fn publish(s: View) -> View {
    if s.phase is Publish { View { phase: Phase::Stop, ..s } } else { s }
}

proof fn local_projection(s: View, latched: bool, cancelled: bool, expired: bool, cancelled_after_check: bool)
    requires inv(s)
    ensures inv(read(s, latched)), inv(check(s, cancelled)),
            inv(sample(s, expired, cancelled_after_check)), inv(publish(s)),
            ((s.phase is Check) && cancelled) ==> (check(s, cancelled).phase is Stop)
{}

proof fn late_cancel_during_clear_sample_stops_authorization()
    ensures sample(check(View { phase: Phase::Check, observed_cancel: false, samples: 0 },
                         false), false, true).phase is Stop
{}
}

fn main() {}
