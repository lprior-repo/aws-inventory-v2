# Active fleet job cancellation monitor receipt bridge

`python3 specs/verus/control_job_monitor/check.py` checks an exact bounded
bridge on the eight schedules documented in
[ControlJobMonitor](../../tla/control_job_monitor/README.md). It requires the
checked TLC 1.8.0 JAR (`TLA2TOOLS_JAR`), checked Verus release
0.2026.12.06.d8ac11a (`VERUS_BIN`, with Rust 1.100.1 selectable via
`VERUS_RUSTUP_HOME`), and native Rust 1.100.0 with the locked offline
Tokio and Tokio-util closure.

The actual native schedule compiles the extracted production `guarded`,
`job` and `bounded` implementations with pinned Tokio 1.54.1 and Tokio-util
0.7.20. The injected store yields and can signal done during the selected
await; the timeout case uses Tokio's paused clock. Receipt columns are
scenario, database poll calls, daemon abort, dependent job cancellation,
and outcome code (0 success, 1 scripted store error, 2 actual Tokio deadline).
The checker compares unique keyed receipts from native execution, TLC's
printed terminal states, and the compiled independently specified Verus
projection. It also requires each deliberate control to change exactly the
corresponding native rows, violate the named TLC invariant, and fail a
Verus postcondition.

Verus proves a finite receipt projection, **not** the async Rust body,
Tokio's scheduler, production PostgreSQL, or whole-daemon refinement.
