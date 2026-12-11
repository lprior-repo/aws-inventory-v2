# Fleet coordinator deadline arithmetic

The standalone check models the still-inline `now.checked_add(lease_ms)`
in `crates/engine/src/inventory/postgres/fleet/coordinate.rs`. It returns
Some exactly when the mathematical sum is representable as an i64. Production
maps None to a typed error; that mapping is outside this proof.

The strict expiry comparison is no longer duplicated here. The actual production
helper carries its contract in source and is verified by
[`formal-fleet-live-guard`](../fleet_lease_live_bridge/README.md).

Use [Verus 0.2026.12.06.d8ac11a](https://github.com/verus-lang/verus/releases/tag/release/0.2026.12.06.d8ac11a),
Linux x86-64 archive SHA-256
`48b15010f46aa5a8f9bf3452dd8729643db2b99bd536dc74367310e15a156d0e`,
and Rust 1.100.1:

    verus specs/verus/fleet_coordinator_deadline/fleet_deadline.rs

Use an independent negative control such as `now.checked_add(0)`; the
postcondition must reject it. This is expression-level arithmetic only, not a
proof of clock/lock ordering, guarded commit, renewal maximum, transaction
durability, retained ownership during async drain, or the sweep slice latch.
