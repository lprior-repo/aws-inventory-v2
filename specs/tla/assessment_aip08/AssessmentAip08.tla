---- MODULE AssessmentAip08 ----
EXTENDS Naturals

CONSTANT Mode
Modes == {"happy", "failure", "edge", "recovery", "requests", "threshold", "conversion", "cache", "inference", "database", "zero-factor", "positive"}
Phases == {"ready", "priced", "rejected", "recovered", "request-rejected", "overlap", "threshold", "converted", "factor-rejected", "database-priced"}
Statuses == {"pending", "priced", "unpriced"}
Dimensions == {"concurrency", "cache", "inference", "database-throughput", "requests", "unknown"}

VARIABLES phase, status, dimension, units, total, previous, intervalSeconds, convertedUnits, halfHourIntervals, conversionFactor
vars == <<phase, status, dimension, units, total, previous, intervalSeconds, convertedUnits, halfHourIntervals, conversionFactor>>

Init ==
    /\ Mode \in Modes
    /\ phase = "ready"
    /\ IF Mode \in {"happy", "requests", "zero-factor", "positive"} THEN status = "pending" ELSE status = "unpriced"
    /\ dimension = "concurrency"
    /\ units = 0
    /\ total = 0
    /\ previous = 0
    /\ intervalSeconds = 0
    /\ convertedUnits = 0
    /\ halfHourIntervals = 0
    /\ conversionFactor = 0

PriceTwoProvisioned ==
    /\ phase = "ready"
    /\ Mode \in {"happy", "failure", "recovery", "positive"}
    /\ phase' = "priced"
    /\ status' = "priced"
    /\ dimension' = "concurrency"
    /\ units' = 2
    /\ total' = 2
    /\ previous' = 2
    /\ intervalSeconds' = 3600
    /\ convertedUnits' = 2
    /\ conversionFactor' = 1
    /\ UNCHANGED halfHourIntervals

RejectUnknownDimension ==
    /\ phase = "priced"
    /\ Mode \in {"failure", "recovery", "positive"}
    /\ phase' = "rejected"
    /\ status' = "unpriced"
    /\ dimension' = "unknown"
    /\ units' = 2
    /\ total' = 0
    /\ UNCHANGED <<previous, intervalSeconds, convertedUnits, halfHourIntervals, conversionFactor>>

PriceForRequestAdverse ==
    /\ phase = "ready"
    /\ Mode = "requests"
    /\ phase' = "priced"
    /\ status' = "priced"
    /\ dimension' = "concurrency"
    /\ units' = 2
    /\ total' = 2
    /\ previous' = 2
    /\ intervalSeconds' = 3600
    /\ convertedUnits' = 2
    /\ conversionFactor' = 1
    /\ UNCHANGED halfHourIntervals

RejectRequestDimension ==
    /\ ((Mode = "requests" /\ phase = "priced")
        \/ (Mode = "positive" /\ phase = "recovered"))
    /\ phase' = "request-rejected"
    /\ status' = "unpriced"
    /\ dimension' = "requests"
    /\ units' = 2
    /\ total' = 0
    /\ UNCHANGED <<previous, intervalSeconds, convertedUnits, halfHourIntervals, conversionFactor>>

PriceDatabaseThroughput ==
    /\ ((Mode = "database" /\ phase = "ready")
        \/ (Mode = "positive" /\ phase = "factor-rejected"))
    /\ phase' = "database-priced"
    /\ status' = "priced"
    /\ dimension' = "database-throughput"
    /\ units' = 2
    /\ total' = 2
    /\ previous' = 2
    /\ intervalSeconds' = 3600
    /\ convertedUnits' = 2
    /\ conversionFactor' = 1
    /\ UNCHANGED halfHourIntervals

RejectZeroConversionFactor ==
    /\ ((Mode = "zero-factor" /\ phase = "ready" /\ status = "pending")
        \/ (Mode = "positive" /\ phase = "overlap" /\ status = "priced"))
    /\ phase' = "factor-rejected"
    /\ status' = "unpriced"
    /\ dimension' = "concurrency"
    /\ units' = 0
    /\ total' = 0
    /\ previous' = 0
    /\ intervalSeconds' = 3600
    /\ convertedUnits' = 0
    /\ halfHourIntervals' = 0
    /\ conversionFactor' = 0

ExactConversionThreshold ==
    /\ ((Mode \in {"threshold", "inference"} /\ phase = "ready")
        \/ (Mode = "positive" /\ phase = "request-rejected"))
    /\ status = "unpriced"
    /\ phase' = "threshold"
    /\ status' = "priced"
    /\ dimension' = "inference"
    /\ units' = 1
    /\ total' = 1
    /\ previous' = 1
    /\ intervalSeconds' = 3600
    /\ convertedUnits' = 1
    /\ conversionFactor' = 1
    /\ UNCHANGED halfHourIntervals

ExactHalfHourBoundary ==
    /\ ((Mode \in {"conversion", "cache"} /\ phase = "ready" /\ status = "unpriced")
        \/ (Mode = "positive" /\ phase = "threshold" /\ status = "priced"))
    /\ phase' = "converted"
    /\ status' = "priced"
    /\ dimension' = "cache"
    /\ units' = 1
    /\ total' = 1
    /\ previous' = 1
    /\ intervalSeconds' = 1800
    /\ convertedUnits' = 1
    /\ halfHourIntervals' = 1
    /\ conversionFactor' = 2

RecoverAfterUnknown ==
    /\ phase = "rejected"
    /\ Mode \in {"failure", "recovery", "positive"}
    /\ phase' = "recovered"
    /\ status' = "priced"
    /\ dimension' = "concurrency"
    /\ units' = 2
    /\ total' = previous
    /\ UNCHANGED <<previous, intervalSeconds, convertedUnits, halfHourIntervals, conversionFactor>>

UnionOverlappingHours ==
    /\ ((Mode = "edge" /\ phase = "ready")
        \/ (Mode = "positive" /\ phase = "converted"))
    /\ phase' = "overlap"
    /\ status' = "priced"
    /\ dimension' = "cache"
    /\ units' = 1
    /\ total' = 3
    /\ previous' = 3
    /\ intervalSeconds' = 10800
    /\ convertedUnits' = 3
    /\ conversionFactor' = 1
    /\ UNCHANGED halfHourIntervals

TerminalStutter ==
    /\ phase \in {"priced", "rejected", "recovered", "request-rejected", "overlap", "threshold", "converted", "factor-rejected", "database-priced"}
    /\ UNCHANGED vars

Next == PriceTwoProvisioned \/ RejectUnknownDimension \/ PriceForRequestAdverse
    \/ RejectRequestDimension \/ RecoverAfterUnknown \/ UnionOverlappingHours
    \/ RejectZeroConversionFactor \/ PriceDatabaseThroughput \/ ExactConversionThreshold
    \/ ExactHalfHourBoundary \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ status \in Statuses
    /\ dimension \in Dimensions
    /\ units \in 0..3600
    /\ total \in 0..3600
    /\ previous \in 0..3600
    /\ intervalSeconds \in 0..10800
    /\ convertedUnits \in 0..3600
    /\ halfHourIntervals \in 0..2
    /\ conversionFactor \in 0..2

UnknownIsNotPriced == dimension = "unknown" => status = "unpriced"
RequestDimensionIsNotPriced == dimension = "requests" => status = "unpriced"
PricedDimensionIsCapacity == status = "priced" => dimension \in {"concurrency", "cache", "inference", "database-throughput"}
DoubledCapacityConservesPrice == phase = "priced" /\ Mode \in {"happy", "positive"} => units = 2 /\ total = 2
RejectedRequestHasNoStalePrice == phase \in {"rejected", "request-rejected"} => status = "unpriced" /\ total = 0
RecoveryRestoresExactPrice == phase = "recovered" => status = "priced" /\ dimension = "concurrency" /\ total = previous /\ total = 2
OverlapHoursAreUnioned == phase = "overlap" => intervalSeconds = 10800 /\ convertedUnits = 3 /\ total = 3
ExactHalfHourConversion == phase \in {"priced", "recovered"} => intervalSeconds = 3600 /\ convertedUnits = 2
ZeroFactorIsNotPriced == phase = "factor-rejected" => conversionFactor = 0 /\ status = "unpriced" /\ total = 0
PricedConversionFactorIsPositive == status = "priced" => conversionFactor > 0
DatabaseThroughputUsesIndependentCapacity == phase = "database-priced" => dimension = "database-throughput" /\ units = 2 /\ total = 2 /\ status = "priced"
ExactConversionThresholdIsPriced == phase = "threshold" => intervalSeconds = 3600 /\ convertedUnits = 1 /\ total = 1
ExactHalfHourConversionIsPriced == phase = "converted" =>
    /\ status = "priced" /\ dimension = "cache"
    /\ halfHourIntervals = 1 /\ intervalSeconds = 1800 * halfHourIntervals
    /\ conversionFactor = 2 /\ convertedUnits = 1 /\ total = 1
PricedQuantityConservesExactHours == status = "priced" =>
    /\ convertedUnits * 3600 = units * intervalSeconds * conversionFactor
    /\ total = convertedUnits


NotReachedHappy == ~(Mode = "happy" /\ phase = "priced" /\ total = 2 /\ units = 2)
NotReachedFailure == ~(Mode = "failure" /\ phase = "rejected" /\ status = "unpriced" /\ total = 0)
NotReachedRequests == ~(Mode = "requests" /\ phase = "request-rejected" /\ status = "unpriced" /\ dimension = "requests" /\ total = 0)
NotReachedThreshold == ~(Mode = "threshold" /\ phase = "threshold" /\ convertedUnits = 1 /\ total = 1)
NotReachedConversion == ~(Mode = "conversion" /\ phase = "converted" /\ status = "priced" /\ intervalSeconds = 1800 /\ halfHourIntervals = 1 /\ conversionFactor = 2 /\ convertedUnits = 1 /\ total = 1)
NotReachedCache == ~(Mode = "cache" /\ phase = "converted" /\ status = "priced" /\ dimension = "cache" /\ intervalSeconds = 1800 /\ halfHourIntervals = 1 /\ conversionFactor = 2 /\ convertedUnits = 1 /\ total = 1)
NotReachedInference == ~(Mode = "inference" /\ phase = "threshold" /\ dimension = "inference" /\ intervalSeconds = 3600 /\ convertedUnits = 1 /\ total = 1)
NotReachedZeroFactor == ~(Mode \in {"zero-factor", "positive"} /\ phase = "factor-rejected" /\ conversionFactor = 0 /\ status = "unpriced" /\ total = 0)
NotReachedDatabaseThroughput == ~(Mode = "database" /\ phase = "database-priced" /\ dimension = "database-throughput" /\ units = 2 /\ total = 2 /\ status = "priced")
NotReachedEdge == ~(Mode = "edge" /\ phase = "overlap" /\ intervalSeconds = 10800 /\ total = 3)
NotReachedRecovery == ~(Mode \in {"recovery", "positive"} /\ phase = "recovered" /\ total = 2 /\ status = "priced")
====
