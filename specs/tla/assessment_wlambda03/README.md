# aiwlambda03 TLA+ model

`AssessmentWlambda03.tla` models production `classify` behavior for low measured Lambda memory and overallocated ephemeral storage. Evidence uses the contracted 30-day lookback and 25% signal; storage pricing computes only the measured excess share from GB-seconds and a scoped positive rate.

Memory remains a recommendation, not a priced saving: the result is typed `MissingDurationArchitectureQuote` and lists `duration` and `architecture` under `missing_producers` until those quote inputs are available. Storage is priced only when its ephemeral-storage quote scope exists. Unpriced and incomplete results publish no savings.

Bounded scenarios cover memory, storage, missing evidence followed by recovery, and zero/round-to-zero/positive storage savings. Safety configurations check type/evidence boundaries, memory's typed unpriced result, exact and adjacent thresholds, arithmetic, recovery history, check isolation, and publication safety. Expect-violation configs target each corresponding scenario witness; they demonstrate reachability, not Rust or verifier proof.

The validation lane must run the four safety and four witness TLC configurations, Rust's focused unit/integration tests, and production-bound Verus and Flux checks. No such checks have been run in this candidate work.

