# Ordered sweep claim ownership after an observed page error

This is bounded correspondence for the ignored successful reply of an already-outstanding claim. Exact blobs are checked against main `4dab443bcd953d2a62a06a56b15ee74096411831`. It supplements the first-error/no-new-admission scheduler check: sets of lease identities cannot represent batch order or repeated payloads.

`scheduler.rs:67–92` runs unmodified under Tokio: two fixture pages finish, another fails after starting the second claim, and the pending reply waits until that failure is recorded. `draining.rs:215–229` constructs the real admission container shape from opaque two-symbol fixture payloads; the synchronized production `Owned` type and exact methods (`draining/admission.rs:37–42, 66–78, 305–308`) allocate local ordered keys and take the owned entries. Exact `shared.rs:371–380` splits real semaphore permits reserved by a fixture adapter. The capacity before returning from claim observes any unused reservation slots returned; capacity after rejecting the claim is 2. No rejected page starts. Taking the ledger returns the same ordered payload sequence and a second take is empty.

TLC checks all six one-/two-item sequences in its two-symbol domain. Its terminal projection matches the native tuple set in both directions (30 generated, 24 distinct). Native and TLC catch corresponding deliberate candidates that start discarded work, reorder a reversed batch, or collapse a duplicate. Duplicate labels are abstract payload equality, not a claim that PostgreSQL issues a duplicate WorkLease. Claim issuance before the recorded error, store eligibility/reservation overflow, wrapped local IDs, external cancellation, release ordering and durability are beyond this check. The concrete fixture's three preexisting pages gate scheduler readiness but carry no tracked ownership from the tested pending claim. The separately written executable Verus scalar adapter proves the ordered response, spare and returned permits, no start and an empty second take on this domain, and its six receipts agree with native/TLC. It is not a proof of Tokio, BTreeMap, resource identity generation, DB durability, or runtime scheduling. The three Verus mutants fail their corresponding proof obligations.

From the checkout root, run `moon run :formal-sweep-claim-order` with Rust
1.100.0, cached locked dependencies, official TLC 1.8.0, and official Verus
0.2026.12.06.d8ac11a with Rust 1.100.1 in its own Rustup home. Set
`TLA2TOOLS_JAR`, `VERUS_BIN` (actual executable beside `rust_verify`), and
`VERUS_RUSTUP_HOME`. The standalone Rust checker also uses Git and the
`sha256sum` and `timeout` coreutils.

The checker uses a disposable workspace, compares each selected registry
identity against the root Cargo.lock, pins the exact production Git blobs,
and requires the named TLC failure and corresponding native receipt for each
mutant. These remain bounded receipt checks using a native extraction and a
separate Verus projection, not direct verification of production scheduling.
