# Fleet lease expiry guard bridge

This is a drift gate for **one predicate**, not a refinement proof for fleet
leases. At source pin `4dab443bcd953d2a62a06a56b15ee74096411831` it binds:

- Actual imported TLA+ `Live == dbUntil > now` in
  `specs/tla/fleet_lease/FleetLease.tla:62–65`.
- The strict expiry term following `matches(current, expected)` in
  `crates/engine/src/inventory/postgres/fleet/state.rs:89–98`.
- The strict expiry term in the existing-row branch of
  `crates/engine/src/inventory/postgres/fleet/coordinate.rs:113–123`.

The runner reads and hashes the actual working-tree files, rather than a stale Git
revision or a second hand-written comparator. It requires one strict expression at
each enclosing source anchor; a changed or missing anchor fails closed. Native
Rust evaluates the extracted expressions over the Cartesian product of the
existing FleetLease config bounds (`now=0..8`, `dbUntil=0..14`). TLC imports the
**unmodified** FleetLease module and checks Boolean equality in both directions
against membership in the two Rust-generated tables. Other variables are fixed.
Verus independently proves both literal expressions equal positive mathematical
remaining time for arbitrary signed i64 operands. This is proof of the extracted
expression, not of calling the production functions.

Run from the Git checkout with Rust 1.100.0 for the native table, official
TLC 1.8.0 (`28db9aef…d6f1b`), and Verus 0.2026.12.06.d8ac11a
(`48b15010…156d0e`) running on Rust 1.100.1:

```sh
python3 specs/verus/fleet_lease_live_bridge/check_bridge.py --repo . \
  --jar /absolute/path/to/tla2tools.jar \
  --verus /absolute/path/to/pinned-verus
```

| Control | TLC | Verus |
| --- | --- | --- |
| Exact sources | 135 distinct states, both parity checks pass | 3 items verified, 0 errors (2 guards and entry point) |
| Fence comparator `>=` | `FenceGuardParity` fails on equality | Fence postcondition rejected |
| Claim comparator `>=` | `ClaimGuardParity` fails on equality | Claim postcondition rejected |

Negative controls mutate the scratch Rust expression only. They do not change
the repository tree, the imported TLA+ model, or running behavior. No
production functions, database transactions, credentials, leases, services,
or hosted jobs were run. The bridge does not cover owner, epoch, account or
contract matching, clock acquisition, transaction timing, renewal, expiry
addition, or other FleetLease transitions. The full existing FleetLease model is
not claimed to be in one-to-one correspondence with current Rust.

For the repository Moon entry point, set `TLA2TOOLS_JAR` and `VERUS_BIN` as
in the [TSV bridge](../loaded_tsv_byte_budget/README.md) and run
`moon run aws-inventory:formal-fleet-live-guard`.
