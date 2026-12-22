# AIB24 GPU spend publication recovery

`GpuSagemakerSpend.tla` models batched spend publication. Its `Recovery` case runs accepted, adverse, then accepted batches; `Publish` atomically replaces the visible totals with each staged batch. `RecoveryReplacesPrevious` requires the second publication to contain only the adverse 4-unit row and the third publication to contain only the accepted 10-unit row after observing the adverse state. The registered recovery witness checks `TypeOK`, `Conservation`, `NoPartialPublication`, and `RecoveryReplacesPrevious` before probing reachability with `NotReachedRecovery`.

The model's consumer trace maps to `recognized_then_unrecognized_product_replaces_consumer_publication` in `crates/assessment/tests/aib24/consumer.rs`: `accepted_json`, `adverse_json`, `accepted_json` are republished in order. That executable test additionally checks a rejected zero-line publication and a subsequent accepted publication. The finite model abstracts parsing, product recognition, currency and signed money arithmetic; it is not a proof of those operations.

`specs/verus/assessment_aib24.rs` and `specs/flux/proofAib24.rs` include the production `crates/assessment/src/finance/gpu_sagemaker_spend/decision.rs` directly. They check EC2 and SageMaker GPU classification plus wrong-product and unknown-service near misses. They do not claim to prove publication orchestration; the Rust consumer test covers the concrete publication/recovery path.

Run the model with `scripts/verify-tla.sh specs/tla/assessment_aib24`. Run the Verus proof with `VERUS_BIN=/path/to/verus specs/verus/assessment_aib24/run.sh`. Run Flux with `FLUX_SYSROOT=/path/to/flux-sysroot specs/flux/assessment_aib24/run.sh`.
