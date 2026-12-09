# CMDB data worker shutdown under output backpressure

Source pin 9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1. This is a bounded
ownership model, not Rust refinement or a runtime change. Rust paths below
are relative to crates/cmdb-ui/src.

| Action | Correspondence |
| --- | --- |
| SignalStop | worker.rs:275–277 and worker/lifecycle.rs:25–29 set the flag and wake watch-based cancellation. |
| WorkerReceive | worker/runner.rs:68–82: blocking_recv itself does not poll cancellation; a received message then exposes the stop flag. A nonempty command queue already suffices. |
| QuerySettles | worker/lifecycle.rs:37–50 and worker/runner.rs:95–123,155–190. Async work can be cancelled; synchronous preparation is abstracted as finite. |
| SendBuffered, UnbufferedRendezvous, SendDisconnected | worker.rs:188–190 and worker/runner.rs:31–52: synchronous output send is outside the cancellation select; it can block and must return an error on disconnection. |
| ReleaseOutput | worker.rs:278: drop output receiver to discard queued output and release an in-flight send. |
| WakeCommand | worker.rs:279–281: best-effort Stop releases idle blocking intake; a full queue already contains work, and closed intake is no longer live. |
| Join | worker.rs:282–286: owner waits on worker only after receiver release and command wake. App delegates shutdown here at app/actions.rs:184–190,327–333. |

One owner, one worker, one command slot representing nonempty/empty, and
bounded output. Actual command capacity is 32, actual output 64
(worker/protocol.rs:4–5). After shutdown starts the owner no longer drains
output. The model checks weakly fair eventual join only under finite
in-progress computation. No wall-time, Rust scheduling, startup-error priority,
or DB cleanup claim. The existing actual rendezvous test
(worker/tests/shutdown.rs:73–107) covers output unblock and PostgreSQL cleanup
with a zero-capacity channel, but was not rerun.

| TLC config | Result |
| --- | --- |
| normal.cfg | Pass, 57 distinct states with two slots. |
| rendezvous.cfg | Pass, 29 distinct states at zero slots. |
| production_capacity.cfg | Pass, 925 distinct states at 64 slots. |
| keep_receiver.cfg | Expected StopsJoin temporal failure, 87 distinct: full synchronous output queue blocks join despite cancellation and a queued Stop. |
| skip_wake.cfg | Expected StopsJoin temporal failure, 60 distinct: idle worker remains in empty blocking intake after receiver drop. |
| queue_reach.cfg | Expected NoFullQueueWitness diagnostic failure, 50 distinct: publishing against a full live queue is reachable. |

Official TLC 1.8.0, jar SHA-256 28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b.
Run: java -Xmx200m -cp "$TLC_JAR" tlc2.TLC -workers 1 -config normal.cfg WorkerShutdown.
