# Fleet coordinator deadline arithmetic

This checks two executable Rust expressions already used by the coordinator,
with no production changes. At source pin
`4dab443bcd953d2a62a06a56b15ee74096411831`:

- The strict test `current.lease_until_ms > state.now` is verbatim from
  `crates/engine/src/inventory/postgres/fleet/state.rs:93` (used after
  the owner/account/epoch/contract match) and
  `crates/engine/src/inventory/postgres/fleet/coordinate.rs:114` (live
  coordinator branch). For all signed 64-bit inputs, it implements
  strictly positive remaining time over mathematical integers, so
  equality is expired. Unlike subtracting in an i64, the actual
  comparison cannot overflow at the extremes.
- The expression `now.checked_add(lease_ms)` is verbatim from
  `coordinate.rs:138`. It returns Some of the mathematical sum exactly
  when it is representable as an i64. Production line 139 maps None to
  a typed error; that mapping is not part of this proof.

Use [Verus 0.2026.12.06.d8ac11a](https://github.com/verus-lang/verus/releases/tag/release/0.2026.12.06.d8ac11a),
Linux x86-64 archive SHA-256
`48b15010f46aa5a8f9bf3452dd8729643db2b99bd536dc74367310e15a156d0e`,
and Rust 1.100.1:

    verus specs/verus/fleet_coordinator_deadline/fleet_deadline.rs

Verus reported three verified and zero errors (the two expressions plus
the empty entry point). As negative controls, change only the executable
strict comparison to `>=`, or use `now.checked_add(0)`; each independent
mutant failed its postcondition. Rust 1.100.0 also checked each verbatim
expression on 100 ordered boundary pairs against widened i128 arithmetic.

This is an expression-level proof: the proof type only carries the two
time fields, not the owner identity or production state layout. It does
not verify the PostgreSQL clock/lock ordering, guarded commit, renewal
maximum, transaction durability, retained ownership during asynchronous
drain, or the unrelated sticky sweep slice latch.
