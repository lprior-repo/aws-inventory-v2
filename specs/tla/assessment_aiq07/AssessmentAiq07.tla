---- MODULE AssessmentAiq07 ----
EXTENDS Naturals, FiniteSets

\* Abstract transition model only: this module has no executable refinement map to q07.rs.
\* Action coverage: ValidateUnique / Reject* correspond to validate_named_query and
\* its consumer error checks in tests/aiq07.rs; BindTyped / BindRecovery correspond to
\* bind_named_query and consumer tests for typed/missing/recovered inputs; Execute* maps
\* to run_named_query -> q03::execute_snapshot and the row-budget/filter test assertions.
\* TLC proves properties of these abstract transitions; it does not prove Rust behavior.

CONSTANT Scenario
Scenarios == {"success", "missing", "missing-recovery", "duplicate", "unsupported", "unknown", "wrong-type", "boundary", "over-limit"}
Phases == {"loaded", "validated", "bound", "rejected", "complete", "truncated"}
Reasons == {"none", "duplicate", "unsupported", "unknown", "missing", "wrong-type"}
Results == {"none", "complete", "truncated"}
Regions == {"none", "us-east-1", "us-west-2"}
Values == {"none", "region", "other", "wrong-type"}

VARIABLES phase, reason, supplied, bound, region, result, inputRows, outputRows, recovered
vars == <<phase, reason, supplied, bound, region, result, inputRows, outputRows, recovered>>

ExpectedRegion == IF Scenario = "missing-recovery" THEN "us-west-2" ELSE "us-east-1"
ExpectedValue == IF Scenario = "duplicate" THEN "other" ELSE IF Scenario = "wrong-type" THEN "wrong-type" ELSE "region"
ExpectedInputRows == IF Scenario = "over-limit" THEN 3 ELSE 2
RowLimit == 2

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "loaded"
    /\ reason = "none"
    /\ supplied = IF Scenario \in {"success", "boundary", "over-limit"} THEN "region" ELSE IF Scenario = "wrong-type" THEN "wrong-type" ELSE IF Scenario = "duplicate" THEN "other" ELSE "none"
    /\ bound = FALSE
    /\ region = "none"
    /\ result = "none"
    /\ inputRows = ExpectedInputRows
    /\ outputRows = 0
    /\ recovered = FALSE

ValidateUnique ==
    /\ phase = "loaded"
    /\ Scenario \notin {"duplicate", "unsupported", "unknown"}
    /\ phase' = "validated"
    /\ UNCHANGED <<reason, supplied, bound, region, result, inputRows, outputRows, recovered>>

RejectDuplicate ==
    /\ phase = "loaded" /\ supplied = ExpectedValue /\ Scenario = "duplicate"
    /\ phase' = "rejected" /\ reason' = "duplicate"
    /\ bound' = FALSE /\ region' = "none" /\ result' = "none" /\ outputRows' = 0
    /\ UNCHANGED <<supplied, inputRows, recovered>>

RejectUnsupported ==
    /\ phase = "loaded" /\ Scenario = "unsupported"
    /\ phase' = "rejected" /\ reason' = "unsupported"
    /\ bound' = FALSE /\ region' = "none" /\ result' = "none" /\ outputRows' = 0
    /\ UNCHANGED <<supplied, inputRows, recovered>>

RejectUnknown ==
    /\ phase = "loaded" /\ Scenario = "unknown"
    /\ phase' = "rejected" /\ reason' = "unknown"
    /\ bound' = FALSE /\ region' = "none" /\ result' = "none" /\ outputRows' = 0
    /\ UNCHANGED <<supplied, inputRows, recovered>>

RejectMissing ==
    /\ phase = "validated"
    /\ Scenario \in {"missing", "missing-recovery"}
    /\ phase' = "rejected" /\ reason' = "missing"
    /\ bound' = FALSE /\ supplied' = "none" /\ region' = "none" /\ result' = "none" /\ outputRows' = 0
    /\ UNCHANGED <<inputRows, recovered>>

RejectWrongType ==
    /\ phase = "validated" /\ supplied = ExpectedValue /\ Scenario = "wrong-type"
    /\ phase' = "rejected" /\ reason' = "wrong-type"
    /\ bound' = FALSE /\ region' = "none" /\ result' = "none" /\ outputRows' = 0
    /\ UNCHANGED <<supplied, inputRows, recovered>>

BindTyped ==
    /\ phase = "validated"
    /\ Scenario \in {"success", "boundary", "over-limit"} /\ supplied = ExpectedValue
    /\ bound' = TRUE /\ region' = ExpectedRegion
    /\ phase' = "bound" /\ reason' = "none" /\ recovered' = FALSE
    /\ UNCHANGED <<supplied, result, inputRows, outputRows>>

BindRecovery ==
    /\ phase = "rejected" /\ reason = "missing" /\ Scenario = "missing-recovery" /\ supplied = "none"
    /\ bound' = TRUE /\ region' = ExpectedRegion /\ supplied' = "region"
    /\ phase' = "bound" /\ reason' = "none" /\ recovered' = TRUE
    /\ UNCHANGED <<result, inputRows, outputRows>>

ExecuteComplete ==
    /\ phase = "bound" /\ inputRows <= RowLimit
    /\ phase' = "complete" /\ result' = "complete" /\ outputRows' = inputRows
    /\ UNCHANGED <<reason, supplied, bound, region, inputRows, recovered>>

ExecuteTruncated ==
    /\ phase = "bound" /\ inputRows > RowLimit
    /\ phase' = "truncated" /\ result' = "truncated" /\ outputRows' = RowLimit
    /\ UNCHANGED <<reason, supplied, bound, region, inputRows, recovered>>

Finished == phase \in {"rejected", "complete", "truncated"} /\ UNCHANGED vars
Next == ValidateUnique \/ RejectDuplicate \/ RejectUnsupported \/ RejectUnknown \/ RejectMissing \/ RejectWrongType \/ BindTyped \/ BindRecovery \/ ExecuteComplete \/ ExecuteTruncated \/ Finished
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ reason \in Reasons
    /\ supplied \in Values
    /\ bound \in BOOLEAN
    /\ region \in Regions
    /\ result \in Results
    /\ inputRows \in 0..3
    /\ outputRows \in 0..2
    /\ recovered \in BOOLEAN

NoExecutionWithoutBinding == (phase \in {"complete", "truncated"}) => bound
RejectedHasNoPublication == (phase = "rejected") => (result = "none" /\ outputRows = 0 /\ ~bound /\ region = "none")
TypedRegionBoundExactly == bound => (supplied = "region" /\ region = ExpectedRegion)
CompleteNeverTruncatedAtEquality == (phase = "complete" /\ inputRows = RowLimit) => outputRows = RowLimit
CompleteRowsRespectLimit == (phase = "complete") => outputRows = inputRows /\ outputRows <= RowLimit
TruncationIsExplicitAndBounded == (phase = "truncated") => (inputRows > RowLimit /\ outputRows = RowLimit /\ result = "truncated")
RecoveryFollowsMissing == recovered => (Scenario = "missing-recovery" /\ phase \in {"bound", "complete"} /\ supplied = "region" /\ region = "us-west-2")

NotReachedSuccess == phase # "complete"
NotReachedMissing == ~(phase = "rejected" /\ reason = "missing" /\ result = "none")
NotReachedRecovery == ~(recovered /\ phase = "complete" /\ result = "complete")
NotReachedDuplicate == ~(phase = "rejected" /\ reason = "duplicate")
NotReachedUnsupported == ~(phase = "rejected" /\ reason = "unsupported")
NotReachedUnknown == ~(phase = "rejected" /\ reason = "unknown")
NotReachedWrongType == ~(phase = "rejected" /\ reason = "wrong-type")
NotReachedBoundary == ~(phase = "complete" /\ inputRows = RowLimit /\ outputRows = RowLimit)
NotReachedOverLimit == ~(phase = "truncated" /\ inputRows = 3 /\ outputRows = RowLimit)
====
