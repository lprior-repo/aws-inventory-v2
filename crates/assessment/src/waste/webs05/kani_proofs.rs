// Kani harnesses for the webs05 EBS-retention checks.
//
// Kani is PAUSED for this bead: no `#[kani::proof]` harnesses are active.
// When resumed, add bounded harnesses here covering:
// - `classify` totality per ID over bounded Evidence (no panics, no arithmetic
//   overflow reaching the caller) with loop/solve bounds and
//   `#[kani::unwind]`-style limits on the checked-mul join.
// - The exclusion short-circuit law: any of protected/retained/wrong-kind
//   produces `NoMatch` regardless of pricing evidence (witnessed in
//   specs/verus/proofAiwebs05.rs).
// - The threshold exactness law at the 30/14-day boundaries.
// - Cover properties: a priced match and an explicit unpriced match are both
//   reachable per ID.
