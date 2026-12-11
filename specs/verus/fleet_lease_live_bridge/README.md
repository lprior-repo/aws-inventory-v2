# Fleet lease expiry in production Rust

The shared executable expiry comparison is in
`crates/engine/src/inventory/postgres/fleet/lease_expiry.rs`, beside its Verus
postcondition. Both the persisted-state fence and the coordinator claim decision
call it. Ordinary Rust compiles the same body with no verifier dependency. The
Verus runner enables the `inventory_verus` cfg only for its separate toolchain.

The Moon task checks both production call sites, 49 signed native boundary pairs,
all 135 bounded `FleetLease!Live` pairs in TLC, and the mathematical comparison
for every signed 64-bit input in Verus. The test changes only `>` to `>=` in a
temporary copy of the full actual file. Both TLA+ projections must report an
equality counterexample and Verus must reject the in-source postcondition.

With native Rust 1.100.0, pinned Moon 2.6.6, TLC 1.8.0
(`TLA2TOOLS_JAR`), Verus 0.2026.12.06.d8ac11a (`VERUS_BIN`), and its
separate Rust 1.100.1 home (`VERUS_RUSTUP_HOME`), run:

    PYTHONOPTIMIZE=2 moon run :formal-fleet-live-guard --force

This does not verify the database clock/lock ordering, other owner predicates,
claim and renewal transactions, async cancellation, or transaction durability.

The same executable body also carries its Flux refinement. With the official
[Flux Linux x86-64 prebuilt archive](https://github.com/flux-rs/flux/releases/tag/nightly)
pinned to commit `6f28665babc3ee1b37868e40e410e635985060ba` and SHA-256
`535326fa79a56de829225cb5c44456d82cde39279e6ce2734e6553400aca41f7`,
set `FLUX_SYSROOT` to its extracted sysroot and `FLUX_RUSTUP_HOME` to a
separate rustup home with `nightly-2026-11-23` and its official components.
The task checks the pinned verifier and solver binaries, checks the actual
function without trust/ignore, and requires the equality mutant to fail with a
refinement postcondition error.

    PYTHONOPTIMIZE=2 moon run :formal-fleet-flux-guard --force
