---- MODULE RdsWaste ----
EXTENDS Naturals, FiniteSets
Ids == {"wrds05.excess_throughput", "wrds05.underused_storage"}
Inputs == {"throughput-valid", "storage-valid", "missing-observation", "short-lookback", "missing-scope", "active-counterexample", "threshold-below", "threshold-equal", "throughput-floor", "duplicate", "recovery-throughput", "recovery-storage"}
AdverseInputs == {"missing-observation", "short-lookback", "missing-scope", "active-counterexample", "throughput-floor", "duplicate"}
VARIABLES phase, input, previousInput, finding, savings, evidence, count
vars == <<phase, input, previousInput, finding, savings, evidence, count>>
Init == /\ phase = "ready" /\ input = "none" /\ previousInput = "none" /\ finding = "none"
       /\ savings = 0 /\ evidence = "none" /\ count = 0
Submit(i) == /\ phase = "ready" /\ i \in Inputs \ {"recovery-throughput", "recovery-storage"}
            /\ input' = i /\ previousInput' = i /\ phase' = "assessed"
            /\ finding' = (IF i = "throughput-valid" THEN "wrds05.excess_throughput"
                ELSE IF i = "storage-valid" THEN "wrds05.underused_storage"
                ELSE "none")
            /\ savings' = (IF i = "throughput-valid" THEN 984
                ELSE IF i = "storage-valid" THEN 300 ELSE 0)
            /\ evidence' = (IF i \in {"throughput-valid", "storage-valid", "threshold-equal", "threshold-below", "throughput-floor", "duplicate"} THEN "complete" ELSE "unknown")
            /\ count' = 1
Recover(i) == /\ phase = "ready" /\ i \in {"recovery-throughput", "recovery-storage"}
             /\ previousInput \in AdverseInputs
             /\ input' = i /\ previousInput' = previousInput /\ phase' = "assessed"
             /\ finding' = (IF i = "recovery-throughput" THEN "wrds05.excess_throughput" ELSE "wrds05.underused_storage")
             /\ savings' = (IF i = "recovery-throughput" THEN 984 ELSE 300)
             /\ evidence' = "complete" /\ count' = 1
Reset == /\ phase = "assessed" /\ phase' = "ready" /\ previousInput' = input
         /\ input' = "none" /\ finding' = "none" /\ savings' = 0 /\ evidence' = "none" /\ count' = 0
Next == Submit("throughput-valid") \/ Submit("storage-valid") \/ Submit("missing-observation")
      \/ Submit("short-lookback") \/ Submit("missing-scope") \/ Submit("active-counterexample")
      \/ Submit("threshold-below") \/ Submit("threshold-equal") \/ Submit("throughput-floor") \/ Submit("duplicate")
      \/ Recover("recovery-throughput") \/ Recover("recovery-storage") \/ Reset
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"ready", "assessed"} /\ input \in Inputs \cup {"none"}
          /\ previousInput \in Inputs \cup {"none"}
          /\ finding \in Ids \cup {"none"} /\ savings \in 0..984
          /\ evidence \in {"complete", "unknown", "none"} /\ count \in 0..1
NoUnverifiedSuccess == savings > 0 => evidence = "complete" /\ finding \in Ids
OneRowPerId == count <= 1
NoStaleAfterReset == phase = "ready" => finding = "none" /\ savings = 0
HappyThroughput == input \in {"throughput-valid", "recovery-throughput"} /\ finding = "wrds05.excess_throughput" /\ savings = 984
HappyStorage == input \in {"storage-valid", "recovery-storage"} /\ finding = "wrds05.underused_storage" /\ savings = 300
AdverseUnknown == input \in AdverseInputs /\ finding = "none" /\ savings = 0 /\ evidence = "unknown"
BoundaryEqual == input = "threshold-equal" /\ savings = 0 /\ finding = "none" /\ evidence = "complete"
BoundaryBelow == input = "threshold-below" /\ savings = 0
ThroughputFloorUnknown == input = "throughput-floor" /\ finding = "none" /\ savings = 0 /\ evidence = "complete"
DuplicateOnce == input = "duplicate" /\ count = 1
RecoveryThroughput == input = "recovery-throughput" /\ previousInput \in AdverseInputs /\ finding = "wrds05.excess_throughput" /\ savings = 984 /\ evidence = "complete"
RecoveryStorage == input = "recovery-storage" /\ previousInput \in AdverseInputs /\ finding = "wrds05.underused_storage" /\ savings = 300 /\ evidence = "complete"
RecoveryRequiresAdverse == input \in {"recovery-throughput", "recovery-storage"} => previousInput \in AdverseInputs
SubmissionRefreshesRecoveryHistory ==
    phase = "assessed" /\ input \notin {"recovery-throughput", "recovery-storage"}
        => previousInput = input
NotReachedHappy == ~HappyThroughput
NotReachedAdverse == ~AdverseUnknown
NotReachedBoundary == ~BoundaryEqual
NotReachedBoundaryBelow == ~BoundaryBelow
NotReachedRecoveryThroughput == ~RecoveryThroughput
NotReachedRecoveryStorage == ~RecoveryStorage
NotReachedStorage == ~(input = "storage-valid" /\ finding = "wrds05.underused_storage" /\ savings = 300)
NotReachedThroughputFloor == ~ThroughputFloorUnknown
====
