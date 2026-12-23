---- MODULE RdsWaste ----
EXTENDS Naturals, FiniteSets
Ids == {"wrds05.excess_throughput", "wrds05.underused_storage"}
Inputs == {"throughput-valid", "storage-valid", "missing-observation", "short-lookback", "missing-scope", "active-counterexample", "threshold-below", "threshold-equal", "throughput-floor", "duplicate", "recovery-throughput", "recovery-storage"}
AdverseInputs == {"missing-observation", "short-lookback", "missing-scope", "active-counterexample", "duplicate"}
FindingFor(i) == CASE i = "throughput-valid" -> "wrds05.excess_throughput"
                 [] i = "storage-valid" -> "wrds05.underused_storage"
                 [] i = "threshold-equal" -> "wrds05.excess_throughput"
                 [] i = "recovery-throughput" -> "wrds05.excess_throughput"
                 [] i = "recovery-storage" -> "wrds05.underused_storage"
                 [] OTHER -> "none"
SavingsFor(i) == CASE i = "throughput-valid" -> 984
                 [] i = "storage-valid" -> 300
                 [] i = "threshold-equal" -> 100
                 [] i = "recovery-throughput" -> 984
                 [] i = "recovery-storage" -> 300
                 [] OTHER -> 0
EvidenceFor(i) == CASE i \in {"throughput-valid", "storage-valid", "active-counterexample", "threshold-equal", "threshold-below", "throughput-floor"} -> "complete"
                  [] OTHER -> "unknown"
RecoveryEvidenceFor(i, prior) == IF i \in {"recovery-throughput", "recovery-storage"} /\ prior \in AdverseInputs THEN "complete" ELSE "unknown"
RowCountFor(i) == CASE FindingFor(i) = "none" -> 0 [] OTHER -> 1
PreviousInputFor(i) == i
VARIABLES phase, input, previousInput, finding, savings, evidence, count
vars == <<phase, input, previousInput, finding, savings, evidence, count>>
Init == /\ phase = "ready" /\ input = "none" /\ previousInput = "none" /\ finding = "none"
       /\ savings = 0 /\ evidence = "none" /\ count = 0
Submit(i) == /\ phase = "ready" /\ i \in Inputs \ {"recovery-throughput", "recovery-storage"}
            /\ input' = i /\ previousInput' = PreviousInputFor(i) /\ phase' = "assessed"
            /\ finding' = FindingFor(i)
            /\ savings' = (SavingsFor(i))
            /\ evidence' = (EvidenceFor(i))
            /\ count' = RowCountFor(i)
Recover(i) == /\ phase = "ready" /\ i \in {"recovery-throughput", "recovery-storage"}
             /\ previousInput \in AdverseInputs
             /\ input' = i /\ phase' = "assessed"
             /\ finding' = FindingFor(i)
             /\ savings' = (SavingsFor(i))
             /\ evidence' = RecoveryEvidenceFor(i, previousInput) /\ count' = 1
             /\ UNCHANGED previousInput
Reset == /\ phase = "assessed" /\ phase' = "ready" /\ previousInput' = (IF input \in AdverseInputs THEN input ELSE "none")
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
NoStaleAfterReset == phase = "ready" => finding = "none" /\ savings = 0 /\ evidence = "none" /\ count = 0
EvidenceMatchesInput ==
    /\ (input \in {"missing-observation", "short-lookback", "missing-scope", "duplicate"} => evidence = "unknown")
    /\ (input \in {"active-counterexample", "threshold-below", "threshold-equal", "throughput-floor"} => evidence = "complete")
    /\ (input \in {"recovery-throughput", "recovery-storage"} /\ previousInput \in AdverseInputs => evidence = "complete")
HappyThroughput == input \in {"throughput-valid", "recovery-throughput"} /\ finding = "wrds05.excess_throughput" /\ savings = 984 /\ evidence = "complete"
HappyStorage == input \in {"storage-valid", "recovery-storage"} /\ finding = "wrds05.underused_storage" /\ savings = 300 /\ evidence = "complete"
AdverseUnknown == input \in {"missing-observation", "short-lookback", "missing-scope", "duplicate"} /\ finding = "none" /\ savings = 0 /\ evidence = "unknown"
BoundaryEqual == input = "threshold-equal" /\ finding = "wrds05.excess_throughput" /\ savings = 100 /\ evidence = "complete"
BoundaryBelow == phase = "assessed" /\ input = "threshold-below" /\ finding = "none" /\ savings = 0 /\ evidence = "complete"
ThroughputFloorUnknown == phase = "assessed" /\ input = "throughput-floor" /\ finding = "none" /\ savings = 0 /\ evidence = "complete"
DuplicateOnce == input = "duplicate" /\ finding = "none" /\ savings = 0 /\ evidence = "unknown" /\ count = 0
RecoveryThroughput == phase = "assessed" /\ input = "recovery-throughput" /\ previousInput \in AdverseInputs /\ finding = "wrds05.excess_throughput" /\ savings = 984 /\ evidence = "complete"
RecoveryStorage == phase = "assessed" /\ input = "recovery-storage" /\ previousInput \in AdverseInputs /\ finding = "wrds05.underused_storage" /\ savings = 300 /\ evidence = "complete"
RecoveryRequiresAdverse == input \in {"recovery-throughput", "recovery-storage"} => previousInput \in AdverseInputs
SubmissionRefreshesRecoveryHistory ==
    phase = "assessed" /\ input \notin {"recovery-throughput", "recovery-storage"}
        => previousInput = input
NotReachedHappy == ~HappyThroughput
NotReachedAdverse == ~AdverseUnknown
NotReachedActive == ~(input = "active-counterexample" /\ finding = "none" /\ savings = 0 /\ evidence = "complete")
NotReachedDuplicate == ~DuplicateOnce
NotReachedBoundary == ~BoundaryEqual
NotReachedBoundaryBelow == ~BoundaryBelow
NotReachedStorage == ~HappyStorage
NotReachedThroughputFloor == ~ThroughputFloorUnknown
NotReachedRecoveryThroughput == ~RecoveryThroughput
NotReachedRecoveryStorage == ~RecoveryStorage
====
