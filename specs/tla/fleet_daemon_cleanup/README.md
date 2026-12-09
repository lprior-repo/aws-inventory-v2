# Warm fleet daemon cleanup and result publication

Exact source: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. This caller model begins
after the warm worker has a bound endpoint and has started its background
tasks. The job ledger and internal execution represented by the opaque
`Jobs` result are separate protocols. A failed join or pool close is an
observed error, not evidence that resources stopped or remained live.

| Step | Pinned source and behavior |
|---|---|
| Jobs, Join, Release | `crates/fleet/src/service.rs:96–112`: run active work, signal draining/stop, await return from background task join, then attempt bounded ownership release even if joining or processing failed. Join error outranks release error, which outranks job-loop error. |
| Control | `service.rs:33–52`: bounded control-pool close attempted on both results; an existing service error wins. |
| Drain, Watcher | `src/fleet_command/enabled/daemon.rs:63–96`: drain optional writer after service returns, then join watcher; watcher join error outranks service and writer errors. `enabled.rs:175–190` no writer means success/no drain request; otherwise wait for bounded drain. |
| ObserveSignal | `src/signal_watcher.rs:17–35`: listener completion also requests abort on an I/O listener error, whereas owner finish selects its own cancellation first if both branches are ready. The model abstracts this race by allowing an observed abort earlier or no observed abort. |
| EmitSummary | `daemon.rs:94–102` publishes summary only after successful watcher join, service result and writer drain; then chooses 130 if abort is observed, otherwise success. |
| Pool, Exit | `daemon.rs:22–29` closes inventory pool before returning either command result; existing serve failure outranks a close error. `enabled.rs:155–162` needs sole Arc ownership and applies a timeout. The summary can already have been emitted if the close subsequently errors. |

Pinned blobs: `service.rs` `c3dec06c3d64587cfa712af629298694b655238c`; `daemon.rs`
`29ee0a601e8ab4cb7060beb4c77c28b668168a90`; fleet `enabled.rs`
`e4d765e461a65239c8e523c89a1589505e143bb0`; `signal_watcher.rs`
`7815240361e18d01fc0ca0baa2d3d5a09e47ff43`.

TLC 1.8.0 results (single worker, bounded one daemon, two writer options):

| Config | Result |
|---|---|
| Good | All four safety invariants pass; 1,204 distinct states. |
| EarlyRelease | Moving lease release before task join violates `ReleaseAfterJoin` (9 distinct). |
| SkipDrain | Skipping outer writer drain when the inner service fails violates `CleanupAttempted` (93 distinct). |
| ErrorPrecedence | Letting pool-close error mask an earlier error violates `ExitMatches` (605 distinct). |
| PublishedPoolFailure | Intentional reachability control: an emitted summary followed by inventory pool close failure falsifies `NoPublishedThenPoolFailure` (1,055 distinct). No runtime defect claimed; readers of the CLI should honor exit status as well as parse stdout. |

No startup failures, preemption within an individual action, detailed timeout clock,
partial stdout write, task panic, or process kill is represented. Modeled stdout
means a successful summary write; observing it is not an end-to-end guarantee
of process success. This is a finite call-order abstraction, not a Rust refinement
proof or an emulator run. Deadlock checking is disabled because terminal states
have no modeled progress. No liveness claim.
