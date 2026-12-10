# Harness container-command terminal receipts

Source basis: main `81e736a3376f11e06fa77967969cee9bdac4772c`,
`crates/harness/src/postgres/runtime.rs`. This checks the direct CLI child
result at the shared Podman/Docker command boundary only. It does not run
Podman, Docker, Compose, PostgreSQL, or AWS.

| Phase | Rust correspondence | Assumptions and limits |
| --- | --- | --- |
| Choose | Fixture classifies the externally selected cause. | Not a Rust decision; supplies one finite OS/timeout outcome. |
| Starting | Lines 101–102 set null stdin and kill-on-drop, then spawn via `?`. | Failure returns the underlying I/O result with no started child or reap receipt. Successful spawn enables one wait. |
| Waiting | Lines 103–105 and 112–115. | Successful wait acknowledges one reaped child, then a nonzero exit returns `CommandFailed`; failed wait returns I/O without a reap receipt. |
| Reaping | Lines 105–109 call and await `child.kill()` before returning Deadline. | Locked Tokio 1.54.1 `process/mod.rs:1326–1329` calls `start_kill()?` and `wait().await?`; a failed kill or failed kill-time wait returns I/O instead of Deadline. False reap means no successful completion receipt, **not** proof that a process remains alive. |
| Done | Return via `?`, explicit invalid errors or `Ok(())`, exclusively. | Final model self-loop is only for model stuttering, not a Rust retry. |

The operation is used for 10-second runtime probes (`available_in`,
lines 65–79) and for the 120-second Compose command (`compose_at`,
lines 81–99); tests use 200 ms for one controlled local timeout.
`detect_in` chooses Podman before Docker unless the caller requested
one runtime, but this is not a probe selection proof. A failed wait or
deadline does not establish daemon/container/Compose side-effect rollback.
The model excludes overlapping timeout/poll ordering, caller drop/signal,
descendants, exact OS errors, actual runtime fallback/restart, crash
durability, and every execution with more than one child.

`moon run aws-inventory:formal-harness-runtime-receipts --force` requires
`TLA2TOOLS_JAR`, `VERUS_BIN`, `VERUS_RUSTUP_HOME`, a prehydrated compatible
Cargo cache and the repository's Rust 1.100.0. TLC 1.8.0 exhausts 26
generated / 20 distinct states and emits six unique projected terminal
receipts. Its skip-reap negative fails `DeadlineAfterReap` at 16 distinct.
Compiled Verus independently enumerates all six rows and its false-reap
negative fails postconditions. The Verus classifier models the result,
not the operating system or async source implementation.

The native reduced fixture includes the exact SHA-checked Rust module
with a scoped `HarnessError` adapter; it executes four real local child
cases (successful exit, nonzero exit, deadline, spawn I/O) and compares
the actual result projection to TLC/Verus. Returning success after the
timeout kill makes the native timeout test fail. Kill and wait I/O
causes are modeled/proved only, not induced in native. Reap is a modeled
receipt based on the pinned Tokio source, not a /proc or daemon check.
