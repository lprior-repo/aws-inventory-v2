# Sweep cancellation and lease-release receipts

Source pin: `4dab443bcd953d2a62a06a56b15ee74096411831`,
`crates/sweep/src/execution/draining/settlement.rs`.

| Model | Production source |
| --- | --- |
| `Drain`, non-cancelled branch | Lines 11–14, 28–39. Resolve work or its post-cancellation drain timeout. At the subsequent cancellation check, return the work result directly if cancellation is not set. |
| `Release` | Lines 43–56. Sequentially release each acquired lease. A stale lease is settled for this purpose, and the fold retains the first non-stale error without skipping subsequent releases. |
| `Timeout` | Lines 15–19. The outer release deadline can interrupt the release stream; its error takes precedence over the drained work result. |
| `Finish` | Lines 15–25. First release error wins. If release succeeded, both completed work and an already-cancelled result become cancelled; any other existing work error is returned. |

The generic helper configuration is separate from the production caller configuration. The wrapper at `execution/draining.rs:149–160` cancels before returning a work error; only the generic helper explores uncancelled work errors. Both configurations sample cancellation after drain.

The model uses exactly two distinct bounded lease attempts and distinguishes two
storage errors. The cancellation check is sampled after draining. It records
completed **release replies**, not whether an unacknowledged release affected
durable state. It does not model database behavior, zero or more-than-two lease
lists, timing ties, receipt loss, wall-clock liveness, or caller drop. It does not
suggest changing this result precedence.

TLC 1.8.0 (one worker); run each `*.cfg` against `SweepReleaseReceipt`:

| Configuration | Distinct states | Expected and observed |
| --- | ---: | --- |
| `None` | 448 | Safety passes |
| `Production` | 416 | Production caller safety passes |
| `DroppedCallerCancel` | 19 | `CallerCancelsOnError` rejects the wrapper skipping cancellation |
| `PriorErrorBeatsTimeout` | 258 | `ReceiptExact` rejects an earlier storage error masking the release timeout |
| `DropReleaseError` | 385 | `ReceiptExact` rejects masking the release error |
| `EraseWorkError` | 427 | `ReceiptExact` rejects losing a non-cancel work error |
| `StopOnError` | 259 | `ReceiptExact` rejects omitting a later release |
| `SwapFirst` | 389 | `ReceiptExact` rejects returning the second storage error |
| `LaterAfterError` | 393 | `NoLaterAfterError` is intentionally false; a later lease is released after the first fails |
