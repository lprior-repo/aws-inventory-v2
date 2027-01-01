# TigerStyle for AWS Inventory

**Safety first, performance second, developer experience third.** A faster collector that
silently loses a page is a regression. A smaller function that hides a resource limit is not
an improvement. Apply the strongest rules to parsing, admission, retries, settlement and
persistence, where one mistake can affect many accounts.

## Fast local feedback

With a release of `titania-check` that supports `tiger`, run `moon run :titania-staged`
or call `titania-check tiger --staged` directly before committing. This uncached local
check reads the Git index, not unstaged edits. It rejects new production shortcuts
such as `unwrap`, explicit clones and selected copy substitutes. Existing test and
policy changes require review. Use `titania-check tiger path/to/file.rs` for a strict
file check without a baseline. Neither command runs Cargo or a hosted workflow.

This syntax check does not prove type resolution, allocation behavior or performance.
Keep running the workspace checks below. A clean index does not mean the repository
is free of older findings.

## What runs today

Use the pinned toolchain in `rust-toolchain.toml`. Bootstrap the pinned catalog first on a
fresh checkout, following the [repository instructions](../README.md). Then run:

```sh
cargo fetch --locked
moon run :tiger
moon run :test
```

`moon run :tiger` runs formatting, workspace Clippy, the gate's own tests and a second
Clippy pass for the migration rules. It does **not** run the application test suite.
`moon run :test` uses the PostgreSQL fixture. Run the feature-specific and native suites
separately when their paths change. Do not count ignored tests as passes.

The sweep dependency check resolves Cargo metadata offline. Fetch once per lockfile
to cache dependencies for other platforms too. The disposable PostgreSQL fixture uses
the same limits as Compose: 200 connections and 1,024 locks per transaction. It leaves
test parallelism unchanged. If a high-concurrency host still exhausts connections
(`53300`), rerun the entire sweep target with fewer test threads:

```sh
cargo run --locked -p inventory-harness --bin inventory-harness -- postgres fixture -- \
  cargo test --locked -p inventory-sweep --lib -- --test-threads=4
```

| Layer | Scope | Failure condition |
| --- | --- | --- |
| Release profile | Root workspace release and inherited fast profile | Integer overflow checks remain active. Invalid inputs must be handled before an overflow trap. |
| `cargo fmt --all --check` | Rust 2024, four spaces, 100-column target | Rustfmt changes. It does not enforce a hard width on every literal. |
| `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings` | Libraries, bins, examples, benchmarks and tests | Any unsuppressed warning or error. Workspace denies include unchecked arithmetic, indexing, casts, panic shortcuts, lock or `RefCell` borrows across await and large stack allocations. |
| `scripts/lint-max/tiger/check.py` | Extra checks including private code and existing test exemptions | An incomplete build or a crate/rule count above its reviewed ceiling. Unlisted pairs have zero budget. |
| Review and testing | State transitions, resource bounds, allocation, determinism and failure recovery | Missing invariant, unsupported performance claim or untested failure path. |

### Read the migration report

```sh
python3 -B scripts/lint-max/tiger/test_check.py
python3 scripts/lint-max/tiger/check.py --report
python3 scripts/lint-max/tiger/check.py --strict
```

`--report` prints counts without rewriting the budget. `--strict` uses zero for **every**
ceiling and prints locations. The initial snapshot contains 22,668 distinct rule/location
pairs. These are lint findings, not 22,668 confirmed bugs. A passing regression check is
not a clean strict run. The broader `scripts/lint-max/clippy-max.sh` is a separate audit.

The first reduction removed 3,054 findings, leaving a ceiling of 19,614. The core now
has zero budget for oversized functions, excessive cognitive complexity, wildcard imports
and the configured clock, environment and randomized collection checks. Workspace Clippy
denies `must_use_candidate`, `cast_possible_wrap` and `mem_forget`. The only local
`mem_forget` expectation encloses the `self_cell` expansion in the sweep backend. That
dependency disarms a temporary cleanup guard after transferring ownership. Tests check
the original allocation survives the last worker handoff and can be recovered on error.

The next reduction removed 7,788 more findings, bringing the ceiling to 11,826 without
increasing any individual crate or rule limit. This includes resolving shadowed names,
spelling out known match arms, splitting large functions and borrowing large arguments.
The limit counts compiler diagnostics, not the number of tests or verified properties.

The catalog, CloudFormation and credential changes reduced the measured count by 69 to
11,757. The core accounts for 52 fewer findings, assessment for 12 and AWS for five.
This is a `--report` measurement, not a change to the approved ceiling.

The second Clippy pass uses a dedicated configuration and `--force-warn` to see findings
inside existing exemptions. It never replaces the ordinary warnings-as-errors pass. Count
one primary span per crate directory, rule, path, line and column, even if Cargo builds the
same source in several targets. Clock, environment and hash restrictions are scoped to
`crates/core/src/`. A count cannot detect one violation replacing another in the same
bucket. Check the diff as well. Get policy-owner approval to lower `limits.json` as
sites disappear. Never regenerate it to make a failing change pass. Review toolchain
changes and target-dependent counts separately. Do not add blanket `allow` blocks.
A necessary exception must be local,
specific, justified and tested, preferably with a checked `#[expect]`.

## Errors, invariants and ownership

1. Parse once at the I/O boundary. Treat AWS responses, SQL rows, timestamps, CLI options,
   file contents and remote messages as untrusted. Return a typed error with the cause.
   Missing evidence is not proof of absence. An incomplete scan must not report a complete
   empty inventory.
2. Give invalid states distinct types. Keep raw identifiers separate from validated ones.
   Represent pending, complete, partial and failed states explicitly. Only one component
   owns each mutable counter, lease or checkpoint. Derive secondary views.
3. Aim for two independent checks in nontrivial functions: an entry condition and a result
   invariant. Prefer a type or a typed guard for recoverable input. Reserve a release-active
   assertion for an impossible internal state where continuing would be unsafe. Keep each
   predicate separate. Never hide mutation, cleanup or required checks in `debug_assert!`.
   Do not manufacture tautologies to meet a quota.
4. Check the other side of the boundary independently. Before encoding, check that the frame
   fits. Before allocating on decode, validate the declared length again. Test the exact
   maximum and the first rejected length. Use compile-time assertions for relationships
   among constants, not as substitutes for validation of external bytes.
5. Handle every fallible result. `Result` is already must-use. Mark state-producing APIs
   `#[must_use]` when discarding the value silently loses work. Never hide an error with
   an empty default. Explicitly join workers and report cleanup failures.

The release profile keeps unwinding. The [parallel drain](../crates/sweep/src/execution/draining/parallel.rs)
contains worker failures and settles owned work. Switching the whole process to abort would
bypass recovery. Revisit that choice only with process-level crash and restart evidence.

## Bounded work and memory

- Give each request, page, batch, queue, retry sequence and shutdown phase a numerical
  budget. Validate before reserving or starting work. Charge outgoing bytes as well as
  item counts. Exhaustion is an explicit outcome, never a successful truncated result.
- Bound loops by a validated length, attempt count or remaining budget. Detect repeated
  continuation tokens. Replace input-dependent recursion with a bounded work stack and
  depth limit. Long-lived event loops need cancellation, bounded individual turns and a
  drain deadline. A timeout alone does not bound memory.
- Do not carry locks or mutable borrows across suspension. After an await, revalidate
  cancellation, lease identity and the remaining budget before committing side effects.
  Test delayed, duplicated and reordered responses and cancellation during settlement.
- Prefer fixed capacity or reusable buffers in hot loops. Compute capacity once with
  checked arithmetic and use fallible reservation for input-sized data. A `Vec` capacity
  is not a maximum. Reject excess before pushing. Move large scratch buffers off the
  stack once, not once per item. Avoid a second mutable copy for caching.
- The ordinary Clippy configuration sets 16 KiB for arrays and 256 KiB for stack frames,
  including test frames. Those are per-site thresholds, not a proof of total stack use.
  Review large futures and pass large read-only values by reference. The extra pass flags
  eligible by-value copies over 16 bytes. Preserve ownership transfers where needed.
- Target zero steady-state allocations in measured inner loops. The async runtime, SQL,
  SDK, rendering and serialization layers allocate. This workspace does not guarantee
  heap-free operation after startup. Do not introduce an unsafe allocator or uninitialized
  memory to simulate that guarantee. Workspace code forbids unsafe Rust.

### Pagination and credential publication

CloudFormation [live capture](../crates/assessment/src/iac/cloudformation_coverage/publication.rs)
and [snapshot replay](../crates/assessment/src/iac/cloudformation_ingest.rs) use the same
cursor parser. Missing and null tokens end pagination. A present token must contain 1 to
1,024 Unicode scalar values, with a 4,096-byte precheck before counting. Compare validated
tokens exactly. A repeated malformed token is a page error, not a cycle. Live capture
publishes no records on failure. Replay can retain successful pages as evidence without
claiming complete coverage.

The [credential cache](../crates/aws/src/model_credentials/cache.rs) samples both
clocks after taking the state lock, on reads and at publication. Waiting for the lock
can consume the last of a credential's lifetime. Reaching either the monotonic deadline
or the wall-clock refresh cutoff rejects publication. A test clock checks lock ownership
without sleeping. A cached overload remains retryable until the backoff expires, when
the next caller can try again.

### Record and catalog invariants

The [canonical reader](../crates/core/src/record/extract.rs) holds at most `MAX_DEPTH`
frames. Each step consumes at least one input byte or pops a container opened by an
earlier byte. Twice the available bytes therefore bounds the work even for malformed
declared lengths. Each map keeps its own previous key across nested values.

The [record builder](../crates/core/src/record/builder.rs) rejects duplicate keys at
insertion, not just at serialization. A dense field prefix contains exactly IDs `1..=n`.
On the first gap or name, the old prefix is already sorted. For general maps below
32 entries, scan directly. At 32 entries sort the first run. Thereafter each set bit
of the entry count represents one sorted run, largest first. Appending an item merges
only the suffix whose length is the lowest set bit of the new count. For example, 45
items form runs of 32, 8, 4 and 1. The next insert sorts the last two. Search each run
once by binary search, with no auxiliary key allocation. Final canonical sorting still
applies to maps only. Lists retain insertion order.

The [link index](../crates/core/src/catalog/runtime/decode/plans/model_links/index.rs)
sorts schema references, never the externally visible schemas. Every mapped kind must
resolve and every schema must be mapped. Repeated coverage cannot substitute for a
missing kind. Emitters retain their catalog order. The parent operation index uses the
original position as a tie-breaker so duplicate keys retain first-match behavior.
Catalog tests compare inline and concurrent extension decoding on the same pinned bytes.

## Arithmetic, persistence and layout

Use fixed-width integers for domain and encoded quantities. Keep `SlotIndex`, `ItemCount`
and `ByteSize` distinct. A valid nonempty index satisfies `index < count`, not `<=`.
Convert to `usize` with a checked conversion at a slice or allocation boundary. Check
`offset + length` before using the range and use fallible accessors. Test zero, one,
maximum minus one, maximum, first overflow and truncation.

Use `checked_*` when overflow invalidates a result. Saturate only when clamping is the
specified behavior. Use `div_ceil` for pages needed, floor for complete pages available,
and reject a remainder for exact division. Validate the divisor. Use checked elapsed-time
operations. Specify rounding and non-finite value handling when floats are unavoidable.

Encode fields explicitly with a version, fixed widths, declared byte order and validated
reserved bytes. Do not dump Rust memory into a record. `repr(C)` alone does not define a
portable wire format or initialize padding. Test golden bytes, round trips, invalid lengths,
unknown versions and compatibility with previously persisted data.

## Structure and naming

The migration thresholds are **70 lines, five arguments, four nesting levels and cognitive
complexity 15**. Keep modules under 1,000 lines by extracting coherent private submodules.
Do not split a function into meaningless forwarders. Put the public decision and state
transition first, with pure calculations and tight loops below. Keep visibility private or
`pub(crate)` until callers require a public contract.

Prefer positive predicates and short error guards. Separate independent conditions. Match
enum variants explicitly so a new state forces a decision. Avoid shadowing and wildcard
imports. Pass limits and options explicitly on critical paths. Use paired names such as
`source_offset` and `target_offset`, and specify units as in `timeout_ms` and `size_bytes`.
This repository keeps code comment-free. Put rationale, edge cases and trade-offs in tests,
issue records and design documents, not untracked TODOs.

## Deterministic replay

Move clocks, random seeds, environment, sockets and scheduling into the shell. Drive pure
state transitions with explicit events and time. Use ordered collections for observable
traversal. If an index is only used for lookup, keep output order in a separate canonical
sequence and test that iteration order cannot affect admission, encoding or persistence.

A replay test must compare the same seed twice **and** check an independent oracle. Identical
wrong traces are still wrong. Vary seeds when the schedule should differ. Save any failing
seed, minimal event sequence and expected outcome as a regression test. Examples:

- [Retry replay](../crates/engine/src/limiter/retry/replay.rs): paused time, transient faults,
  exact attempt timing, terminal errors and statistics.
- [Control simulation](../crates/control/src/sim_tests.rs): seeded virtual network, frame
  failures and recovery on a subsequent connection.
- [Scheduler tests](../crates/sweep/src/execution/scheduler/tests.rs): a bounded fake queue,
  admission caps and work conservation at concurrency boundaries.

These are targeted simulations, not a whole-system proof. Keep PostgreSQL and native graph
integration checks for behavior a simulator cannot establish.

## Performance and delivery evidence

Estimate calls per operation and bytes per call for network, disk, memory and CPU, in that
order. Measure the dominant cost. Batch control decisions outside the data loop. Pass narrow
slices and scalars to hot helpers rather than the entire mutable object. Compare cold setup
and warm throughput separately. Alternate baseline and candidate runs on the same host,
inputs, profile and concurrency. Verify equal output and check tail latency, peak memory
and allocations, not just a single mean. See the [benchmark procedure](PERFORMANCE_SUITE.md).

### Record construction measurements

Run `cargo run --locked --release -p inventory-core --example record_throughput`.
Each row reports the value class, fields per map, iterations, encoded bytes per map and
elapsed nanoseconds. The benchmark builds 262,144 fields per row and checks repeated
encoding against a reference outside the timed region. Differential tests separately
check canonical bytes, duplicate rejection, size limits and sibling frame isolation.

The builder appends encoded values to one arena per frame. Sorting entries moves ranges,
not individual payload buffers. An entry must stay inside its owning frame and respect
both the per-value and aggregate byte limits. This reduces allocations, but it does not
make the builder allocation-free.

On the development host, four baseline/candidate/candidate/baseline rounds gave these
reductions in median elapsed time versus the pre-arena builder. These are local CPU and
memory measurements, not end-to-end collection speedups or CI thresholds.

| Value | 16 fields | 256 fields | 4,096 fields |
| --- | ---: | ---: | ---: |
| Integer 65,536 | 11.1% | 16.4% | 7.9% |
| Nine-byte text | 25.9% | 27.4% | 30.3% |
| 128-byte payload | 28.4% | 27.3% | 17.4% |

### Supply chain and verification

Keep dependencies minimal. Justify the feature set, license, maintenance cost and build-time
code execution of any addition. Commit the lockfile and pin model inputs. Use `cargo deny
check` and `cargo audit --deny warnings` with current databases where configured. Review
unsafe dependencies separately. Do not infer their safety from the workspace forbid lint.

For each risky change, record the affected contract, failing regression case, fixed result,
commands, target, ignored tests and remaining limits. Use property tests for boundaries,
mutation tests for oracle strength, and targeted Miri, Kani or formal checks for appropriate
slices. State the inputs and bounds each proof covers. A missing tool, absent Dylint library,
empty mutation selection or skipped fixture is not a pass. Titania's compiler rules are a
separate gate, not an implicit part of `moon run :tiger`.
