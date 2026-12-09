# Emulator readiness owner

Source: main `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`, `crates/harness/src/emulator.rs`. This is the single emulator owner's startup contract, not the graph installer, PostgreSQL fixture owner, or head-to-head waiter/teardown machine.

| Transition | Exact source |
|---|---|
| Preflight failure or owned process creation | 48–56, 157–185, 255–270 |
| Wait budget check (iterator bound first; wall time before each poll) | 20–24, 272–290 |
| Child observation before reading readiness log | 62–71, 293–314 |
| Incomplete or irrelevant log entry leaves startup pending; bounded read error unwinds | 293–319 |
| Complete accepted endpoint line is a readiness receipt | 314–342, 188–212 |
| Existing OS owner attempts cleanup on error or explicit stop | 74–95, 122–127, 250–252 |

A valid receipt is a complete newline-delimited JSON line yielding a nonzero HTTPS loopback port, plus a preceding child observation without an exit. The child may exit between that observation and publication, so this is not a guarantee that the returned process is still alive. An ownership cleanup attempt also does not guarantee a reap: OS failures are abstracted as unconfirmed cleanup. Repeated cleanup/retry via Drop after explicit termination errors is collapsed, not claimed idempotent for all OS failure modes. Process IDs, signal delivery, readiness log size, version values, credentials contents/files, concurrent work-directory users, and parser/OS internals are outside the abstraction. The local attempt/time bounds are reduced independently to 2 (source has 150 attempts and 30 s, with 200 ms between unsuccessful polls); no wall-time or liveness claim follows from the model.

Pinned official TLC v1.8.0 SHA-256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`, `-workers 1 -Xmx192m`:

| Config | Expected result |
|---|---|
| EmulatorReadyOwner.cfg | 322 distinct / 655 generated, all normal invariants pass |
| PartialLineFault.cfg | Readiness witness fails at 38 distinct when a partial line may qualify |
| SkipExitCheckFault.cfg | Readiness witness fails at 63 distinct with no child-exit check |
| ReadyIsNotAlive.cfg | Overstrong liveness-at-publication assertion fails at 69 distinct: complete line → child check → child exits → readiness published |
| BudgetCleanupReach.cfg | Wall-budget failure followed by a reap is reachable at 103 distinct |
