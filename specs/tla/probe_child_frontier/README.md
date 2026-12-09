# Child-probe frontier versus partial evidence

Source pin: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. Backlog #32.
The bounded model describes the first-page **harness probe**, not native sweep
retirement or authoritative account/service coverage.

| Model action / state | Source correspondence |
| --- | --- |
| `Init.frontier` | Root probes start with empty ancestry (`crates/sweep/src/probe.rs:89–109`). The harness forwards only successful roots with nonzero item counts (`crates/harness/src/probe.rs:119–136`); unavailable and genuinely empty roots both leave no child page. |
| `Call` admission | `crates/sweep/src/probe/children.rs:100–110,154–164,176–218`: each wave prepares from preceding retained parents; for the single eligible parent/child edge modeled here, a bind admits one request. Samples push one ancestry frame at lines 347–358. |
| `Call` result | Lines 233–253 forward every admitted nonempty success; a zero-item success contributes no retained page, and an error is recorded on the called plan but supplies no downstream page. Lines 297–312 produce the probe outcome per plan. |
| `ExamineMaxDepth` | `DiscoveryContext::push` checks encoded length (`crates/core/src/inventory/discovery_context.rs:153–162`), rejecting an additional frame if count would exceed the limit (`discovery_context/codec.rs:118–128`). In the model’s matching eligible chain, the final prepare round records the sample error, admits no request, and reports `Unbound` for the next plan (children.rs:197–218,274–293,297–312). |
| `Stop` | The runtime loops over the inclusive frame bound (children.rs:100–112), exits early if no tasks exist, and returns a separate outcome for each requested child plan. |

Every successful modeled chain edge pushes one ancestry frame. The inclusive
loop leaves one final examination after the maximum permitted requests in this
chain; removing it can replace a known binding ceiling with generic missing
evidence. Ending still earlier can drop an otherwise bindable frontier.

Separately, `NoParentItems` on a descendant does not prove that upstream
resources are absent. In a one-parent chain a hard failure, unsupported or
modeled-absent response, or a successful empty first page all stop propagation;
the called ancestor retains its own result. The harness explicitly renders
`NoParentItems` as `SkippedChild` (`crates/harness/src/probe/outcome.rs:7–49`),
not an authoritative empty result. Do not surface the skip as evidence for
retirement or complete inventory.

This abstraction retains only one eligible row per parent, one plan per level,
and a resolved endpoint/root; it does not cover branching, cross-service
selection, alternative parent paths, clip-by-byte limit, bind failures other
than depth, sampling quotas, tags with dedicated bindings, run-level errors,
or ordering between concurrent calls. Calls expose only the first page
(`crates/sweep/src/probe.rs:112–153`), so diagnostics are not a proof of coverage
either at or below the depth bound. This model shows no unconditional frontier
loss in the modeled chain; it does not prove all production child transitions.

Official TLC 1.8.0 JAR SHA-256
`28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`;
run with one worker and the appropriate config:
`java -cp "$TLC_JAR" tlc2.TLC -workers 1 -config ProbeChildFrontier.cfg ProbeChildFrontier`.

| Configuration | Result |
| --- | --- |
| `ProbeChildFrontier.cfg` | 22 distinct states; safety invariants passed. |
| `short_loop.cfg` | Expected frontier invariant rejection at 18 distinct states: dropping the extra examination hides the depth limit. |
| `premature_loop.cfg` | Expected frontier invariant rejection at 9 distinct states: stopping still earlier leaves an admissible frontier. |
| `hard_ancestor_skip.cfg` | Expected reachability failure at 17 distinct states: a hard-failed ancestor and skipped descendant are compatible. |
| `depth_examination.cfg` | Expected reachability failure at 18 distinct states: the at-limit binding-error result occurs. |
