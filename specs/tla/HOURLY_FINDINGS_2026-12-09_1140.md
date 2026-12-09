# AWS Inventory formal audit: December 9, 11:40 UTC

Source pin: `83d21e3e7ab991a0cbb44912f26ee8482a15e60a`. Each model has a source map and deliberately failing controls. These are bounded checks, not a line-for-line Rust proof or a release result.

| Boundary | Result and disposition |
| --- | --- |
| [Region exclusions](memory_queue/RegionExclusionSummary.md) | Explicitly excluded Regions do not count as incomplete observations. Ordinary unobserved work does. Durable coverage is a separate write path, not proved by this model. |
| [Control retry budgets](control_retry_restart/README.md) | Restart can lower the retry budget. Exhausted queued work is retired without claiming a different job in that call; the next poll can progress. |
| [Scope retirement](retirement_scope_evidence/README.md) | An independent partial scope can keep the sweep out of successful history while a second complete miss retires a resource from another scope. Conversely, a success marker does not imply a complete prefix. Preserve the distinction pending a native regression for both terminal orders. |
| [Export checkpoints](export_checkpoint_receipt/README.md) | A successful rename can expose the new cursor before directory sync acknowledges completion. An ordinary error may therefore leave a usable new checkpoint, not necessarily the old one. Machine power-loss behavior is not modeled. |
| [Saved workspace edits](saved_workspace_receipt/README.md) | An ordinary persistence failure can leave a RAM-only edit with visible error. An identical repeat need not write; a later distinct successful edit can publish the full snapshot. The existing partial-load and concurrent-save guards are unchanged. |
| [Catalog bootstrap](catalog_bootstrap_receipt/README.md) | Cargo can embed an existing catalog before bootstrap publishes a coherent manifest. Presence alone is not a bootstrap success signal. No cross-writer or crash-persistence guarantee. |
