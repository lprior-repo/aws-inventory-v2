# Topology impact delivery after returning to the neighborhood

Pinned main: 9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1. This bounded model separates the existing canvas visibility guarantee from whether an impact reply can re-enable evidence after the user explicitly invalidated it.

| Action | Source mapping |
| --- | --- |
| Launch with one pending receiver or start error | crates/cmdb-ui/src/topology_impact.rs:33–65,78–84 (blob 4b877b54b54ec91bac8d349821da1761b5d27f84); app clears overlay hiding on enabled impact run in app/workspace.rs:641–666 (blob 904ec3254f4c5ae36a111e395b95d665ab95f8ac). |
| Explore clears report, retains root and pending, hides canvas overlay | topology_impact.rs:72–76; app/actions.rs:94–108 (blob fbba3d6984f9a3384916486df98abcef66de18c2); app/workspace.rs:16–23,431–438. |
| Clear removes root and report, leaves receiver for retirement | topology_impact.rs:67–70; app/workspace.rs:646–647. Also relevant to database-change clearing in app/actions.rs:192–207; database identity is abstracted away here. |
| Worker sends one result; poll consumes reply and publishes if root remains | topology_impact.rs:45–59,86–102; app/workspace.rs:199–214. Timeout, disconnection and other failures are collapsed to an error result. |
| Evidence and status independent of hidden canvas | topology_impact.rs:104–129; copy action and enable/status in app/workspace.rs:641–644,679–691. |
| Contrast: path already invalidates pending delivery | topology_path.rs:63–89,135–156 (blob ff24f4c04be68bb982ade6dfdfe7568c32e829c5); explanatory, not a modeled parallel lane. |

In source mode, fresh and reportFresh are bookkeeping used only in the model. After Launch → Explore → FinishWorker(success) → Poll, the canvas still hides impact but the old report makes evidence eligible for copy again. Current status also treats a retained root without a report as “Tracing,” even with no valid worker. For example a completed report may be cleared by Explore, leaving an idle root where an explicit rerun is possible. The paired change in `topology_impact.rs` implements the candidate: invalidation marks `PendingImpact.valid` false without releasing its slot. Terminal poll consumes the receiver exactly once and only a current, active reply updates the report. The Ready status corresponds to the model's Idle, even while a stale worker is being retired; another launch still waits for the slot. This does not change ordinary row/graph selection.

TLC 1.8.0, one worker, official jar SHA-256 28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b:

| Config | Result | Distinct |
| --- | --- | ---: |
| SourceCanvas | Type/hidden canvas checks pass | 19 |
| SourceCopy | Expected old-reply copy witness | 19 |
| SourceStatus | Expected invalid/idle work shown as tracing witness | 5 |
| Candidate | Freshness, canvas, and status checks pass | 17 |
| CandidateSuccess | Normal success/copy remains reachable | 15 |
| CandidateIdle | Hidden retained-root idle state is reachable | 9 |

One inventory context and one impact request slot; atomic UI-thread actions. Models eligible launches and successful replies with copyable evidence. This is a source-aligned scheduling abstraction, not native GUI testing, delivery fairness, graph-query correctness, or a Rust refinement proof.
