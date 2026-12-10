# Active fleet job cancellation monitor

Scoped to the guarded per-job poller on main
`81e736a3376f11e06fa77967969cee9bdac4772c`. This is not the daemon
lease monitor, job store's finish CAS, or retry/recovery model.

| Model action | Production behavior |
|---|---|
| Start | `crates/fleet/src/service/execution.rs:75–89` creates fresh job-cancel and done tokens; it spawns `monitor::job` inside the failure-propagating guard. The daemon abort token is shared. |
| Select | `crates/fleet/src/service/monitor.rs:60–67` uses a biased select: done wins abort if both are already ready; when abort alone wins, it cancels the job token and exits successfully. Otherwise the first interval tick is ready. |
| Query and Reselect | `monitor.rs:67–73,77–87` awaits the selected bounded cancellation request inside its branch. An already selected query is not raced again against done. A true result cancels the job and returns; a false result returns to select. A store error is propagated; the elapsed timeout maps to `Error::Deadline`. |
| Guard and terminal receipt | `monitor.rs:29–39` disarms both drop guards on success, but error signals both the job and daemon. The fixture samples poll count and both signals after completion, not the scheduling order of individual drop calls. |
| Caller boundary | `execution.rs:94–102` flushes the writer, signals done, and joins the monitoring task; monitor failure takes precedence over an observed writer flush failure. Report encoding and fenced finish (`103–146`) follow only if allowed by these checks; those call-order and persistence transitions are not modeled here. |

Eight finite schedules exercise initially-ready done/abort, a preselected query
with true/false/store failure/timeout, and done racing an in-flight request.
The native bridge compiles byte-identical guarded/poller/timeout functions and
uses pinned real Tokio/cancellation tokens. Its deterministic store double
drives just the response await and instruments the receipt boundary. It does
not model database behavior, later ticks, other cancellation races, a guard
future dropped before its first poll, or overall daemon liveness.

Rerun through `specs/verus/control_job_monitor/check.py` with the tools and
dependencies in its README. Neither negative control is a production change.
