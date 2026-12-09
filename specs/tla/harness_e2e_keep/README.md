# Harness E2E explicit retention decision

Bounded slice of main `4dab443bcd953d2a62a06a56b15ee74096411831`.
The stage workflow remains in `../pipeline_stages/HarnessWorkflow.tla`.
This model expands its finalization into the production `--keep` decision
and its ordered cleanup outcomes.

| Model | Production correspondence |
| --- | --- |
| `Begin` | `crates/harness/src/e2e.rs:71–75`: only `keep && !interrupted` waits for a second Ctrl-C; otherwise children shutdown begins immediately. |
| `SecondSignal` | `e2e.rs:75`: the second Ctrl-C can return either Ok or Err. |
| `StopChildren` | `e2e.rs:76,84`: await stack shutdown before making the DB decision. `e2e/stack.rs:84–88` attempts emulator and graph shutdown independently and combines their results. |
| `Retain` | `e2e.rs:77–79`: successful second signal requests retention even if stack shutdown failed; return stack shutdown's result. |
| `Release` | `e2e.rs:81–86`: await DB finish and select first error in signal, children, DB order. |

`retain-requested` is a call to `keep()`, not a guarantee that the DB survives.
`children = "ok"` is the returned aggregate, not a descendant-process census.
`finish-ok` and `finish-error` denote the database finish result, not actual
database existence. Outer workflow failure combination, OS signal delivery,
pending wait liveness, process reaping, database operations, and stdout
failures are outside the model. TLC can stutter while awaiting a signal; no
eventual second signal is asserted.

## Receipt

Official TLC 1.8.0 SHA-256
`28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`,
one worker. Verus 0.2026.12.06.d8ac11a, Rust 1.100.1, proved
`../../verus/harness_e2e_keep/e2e_keep.rs` (1 verified, 0 errors).
Verus verifies a pure decision helper, not the async production body.
Changing its retain decision to ignore the second signal fails its postcondition.

| Config | Result |
| --- | --- |
| Normal.cfg | 56 generated / 38 distinct, no errors, 18 terminal projections. |
| Enter.cfg | Expected failure: workflow interruption nonetheless enters keep, 39 distinct. |
| SignalError.cfg | Expected failure: failed signal allows retain, 35 distinct. |
| Reach.cfg | Reachability control, expected failure: database retention is requested after reported child shutdown failure, 34 distinct. |

The local Rust fixture compiles the current `Run::finish` body verbatim
(SHA-256 `68e57c7eb4f0f566a5d69821924b1301c1c5b97956c0e487e009ca841f079926` at the pin)
with ready, controlled collaborators. It asserts ordered calls and results
for all 32 input assignments using Rust 1.100.0. Its result set equals the
TLC state dump's complete set of 18 terminal projections. This is a direct
behavioral correspondence check for the bounded control-flow decision, not
a full native harness test or machine-checked refinement of async effects.

Run `moon run :formal-harness-keep-receipts` with pinned native Rust 1.100.0,
`TLA2TOOLS_JAR`, `VERUS_BIN`, and `VERUS_RUSTUP_HOME` for the isolated verifier.
The runner compares all 32 ordered native and compiled Verus case receipts
before comparing the unique 18 receipts with TLC, checks the expected failures,
and runs in a disposable local directory.
