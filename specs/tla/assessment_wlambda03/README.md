# aiwlambda03 TLA+ model

`AssessmentWlambda03.tla` models production `classify` behavior for low measured Lambda memory and overallocated ephemeral storage. Evidence uses the contracted 30-day lookback and 25% signal; storage pricing computes only the measured excess share from GB-seconds and a scoped positive rate.

Memory remains a recommendation, not a priced saving: the result is typed `MissingDurationArchitectureQuote` and lists `duration` and `architecture` under `missing_producers` until those quote inputs are available. Storage is priced only when its ephemeral-storage quote scope exists. Unpriced and incomplete results publish no savings.

Bounded scenarios cover memory, storage, missing evidence followed by recovery, incomplete sample counts across a full lookback, identity-keyed conflicting entries selected together in one batch, and zero/round-to-zero/positive storage savings. Safety configurations check type/evidence boundaries, memory's typed unpriced result, exact and adjacent thresholds, arithmetic, recovery history, check isolation, conflict selection, and publication safety. Expected and observed sample counts model coverage: equal positive counts indicate complete sampling; 719 observed of 720 expected across the full interval is NotAssessed. Expect-violation configs target each corresponding scenario witness; they demonstrate reachability, not Rust or verifier proof.

The model uses signed 32-bit TLC integers. Its storage rate values are scaled down by 100 (production scaled rate 10,000 becomes model rate 100), and the denominator 10,000 is scaled by the same factor to 100. This preserves the integer savings result exactly; the storage witness remains 200 billed GB-seconds × (10,240−2,560) MiB × 100 / (10,240 MiB × 100) = 150. The production rate scale is the quote's scaled USD units per GB-second; the TLA model uses one hundredth of that integer scale solely to keep intermediate products within TLC's integer range.

