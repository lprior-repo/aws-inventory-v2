---- MODULE RdsWaste ----
EXTENDS Naturals, FiniteSets
Ids == {"wrds05.excess_throughput", "wrds05.underused_storage"}
Inputs == {"throughput-valid", "storage-valid", "missing-observation", "short-lookback", "missing-scope", "active-counterexample", "threshold-below", "threshold-equal", "throughput-floor", "duplicate"}
VARIABLES phase, input, finding, savings, evidence, count
vars == <<phase, input, finding, savings, evidence, count>>
Init == /\ phase = "ready" /\ input = "none" /\ finding = "none"
       /\ savings = 0 /\ evidence = "none" /\ count = 0
Submit(i) == /\ phase = "ready" /\ i \in Inputs
            /\ input' = i /\ phase' = "assessed"
            /\ finding' = IF i = "throughput-valid" THEN "wrds05.excess_throughput"
                ELSE IF i = "storage-valid" THEN "wrds05.underused_storage"
                ELSE "none"
            /\ savings' = IF i = "throughput-valid" THEN 984
                ELSE IF i = "storage-valid" THEN 300
                ELSE IF i = "threshold-equal" THEN 100 ELSE 0
            /\ evidence' = IF i \in {"throughput-valid", "storage-valid", "threshold-equal", "threshold-below", "throughput-floor", "duplicate"} THEN "complete" ELSE "unknown"
            /\ count' = 1
Reset == /\ phase = "assessed" /\ phase' = "ready" /\ input' = "none"
         /\ finding' = "none" /\ savings' = 0 /\ evidence' = "none" /\ count' = 0
Next == Submit("throughput-valid") \/ Submit("storage-valid") \/ Submit("missing-observation")
      \/ Submit("short-lookback") \/ Submit("missing-scope") \/ Submit("active-counterexample")
      \/ Submit("threshold-below") \/ Submit("threshold-equal") \/ Submit("throughput-floor") \/ Submit("duplicate") \/ Reset
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"ready", "assessed"} /\ input \in Inputs \cup {"none"}
          /\ finding \in Ids \cup {"none"} /\ savings \in 0..984
          /\ evidence \in {"complete", "unknown", "none"} /\ count \in 0..1
NoUnverifiedSuccess == savings > 0 => evidence = "complete" /\ finding \in Ids
OneRowPerId == count <= 1
NoStaleAfterReset == phase = "ready" => finding = "none" /\ savings = 0
HappyThroughput == input = "throughput-valid" /\ finding = "wrds05.excess_throughput" /\ savings = 984
HappyStorage == input = "storage-valid" /\ finding = "wrds05.underused_storage" /\ savings = 300
NotReachedStorage == ~HappyStorage
AdverseUnknown == input \in {"missing-observation", "short-lookback", "missing-scope", "active-counterexample"} /\ finding = "none" /\ savings = 0 /\ evidence = "unknown"
BoundaryEqual == input = "threshold-equal" /\ savings = 100
BoundaryBelow == input = "threshold-below" /\ savings = 0
ThroughputFloorUnknown == input = "throughput-floor" /\ finding = "none" /\ savings = 0 /\ evidence = "complete"
NotReachedThroughputFloor == ~ThroughputFloorUnknown
DuplicateOnce == input = "duplicate" /\ count = 1
NotReachedHappy == ~HappyThroughput
NotReachedAdverse == ~AdverseUnknown
NotReachedBoundary == ~BoundaryEqual
====
