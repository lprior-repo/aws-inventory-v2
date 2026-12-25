---- MODULE RdsWaste ----
EXTENDS Integers, FiniteSets

Max2(a, b) == IF a >= b THEN a ELSE b
Ids == {"wrds05.excess_throughput", "wrds05.underused_storage"}
Inputs == {"throughput-valid", "storage-valid", "missing-observation", "short-lookback", "missing-scope", "active-counterexample", "threshold-below", "threshold-equal", "throughput-floor", "duplicate", "recovery-throughput", "recovery-storage"}
AdverseInputs == {"missing-observation", "short-lookback", "missing-scope", "active-counterexample", "duplicate"}
ContractProvisioned == 1000
MaxP95 == 250
ContractAllocated == 1000
MaxUsed == 200

EvidenceRecord(kind, provisioned, p95, allocated, maxUsed, scope, lookback, priceOk, integrity, threshold) ==
    [kind |-> kind, provisioned |-> provisioned, p95 |-> p95, allocated |-> allocated,
     maxUsed |-> maxUsed, scope |-> scope, lookback |-> lookback, priceOk |-> priceOk,
     integrity |-> integrity, threshold |-> threshold]

ThroughputEvidence(p95) == EvidenceRecord("throughput", ContractProvisioned, p95, 0, 0, TRUE, 720, TRUE, "ok", 0)
StorageEvidence(maxUsed) == EvidenceRecord("storage", 0, 0, ContractAllocated, maxUsed, TRUE, 720, TRUE, "ok", 0)

Evidence(i) ==
    CASE i = "throughput-valid" -> ThroughputEvidence(250)
         [] i = "recovery-throughput" -> ThroughputEvidence(250)
         [] i = "storage-valid" -> StorageEvidence(200)
         [] i = "recovery-storage" -> StorageEvidence(200)
         [] i = "threshold-equal" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "ok", 1500)
         [] i = "threshold-below" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "ok", 1501)
         [] i = "active-counterexample" -> ThroughputEvidence(251)
         [] i = "throughput-floor" -> EvidenceRecord("throughput", 999, 0, 0, 0, TRUE, 720, TRUE, "ok", 0)
         [] i = "missing-observation" -> EvidenceRecord("throughput", ContractProvisioned, -1, 0, 0, TRUE, 720, TRUE, "ok", 0)
         [] i = "short-lookback" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 719, TRUE, "ok", 0)
         [] i = "missing-scope" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, FALSE, 720, TRUE, "ok", 0)
         [] i = "duplicate" -> EvidenceRecord("throughput", ContractProvisioned, 250, 0, 0, TRUE, 720, TRUE, "duplicate", 0)
         [] OTHER -> EvidenceRecord("throughput", ContractProvisioned, -1, 0, 0, TRUE, 720, TRUE, "ok", 0)

ThroughputSavings(ev) == (ContractProvisioned - ev.p95) * 2
StorageSavings(ev) == (ContractAllocated - Max2(ev.maxUsed + 20, 100)) * 1

DerivedFinding(ev) ==
    IF ev.integrity # "ok" \/ ev.lookback < 720 \/ ~ev.scope \/ ~ev.priceOk THEN "none"
    ELSE IF ev.kind = "throughput" THEN
        IF ev.p95 = -1 \/ ev.provisioned # ContractProvisioned \/ ev.p95 > MaxP95 \/ ThroughputSavings(ev) < ev.threshold THEN "none"
        ELSE "wrds05.excess_throughput"
    ELSE IF ev.maxUsed = -1 \/ ev.allocated # ContractAllocated \/ ev.maxUsed > MaxUsed \/ StorageSavings(ev) < ev.threshold THEN "none"
    ELSE "wrds05.underused_storage"

DerivedSavings(ev) ==
    IF DerivedFinding(ev) = "wrds05.excess_throughput" THEN ThroughputSavings(ev)
    ELSE IF DerivedFinding(ev) = "wrds05.underused_storage" THEN StorageSavings(ev)
    ELSE 0

DerivedEvidence(ev) ==
    IF ev.integrity = "ok" /\ ev.lookback >= 720 /\ ev.scope /\ ev.priceOk
       /\ ((ev.kind = "throughput" /\ ev.p95 # -1) \/ (ev.kind = "storage" /\ ev.maxUsed # -1)) THEN "complete"
    ELSE "unknown"

PreviousInputFor(i) == i
VARIABLES phase, input, previousInput, finding, savings, evidence, count, snapshot
vars == <<phase, input, previousInput, finding, savings, evidence, count, snapshot>>
Init == /\ phase = "ready" /\ input = "none" /\ previousInput = "none" /\ finding = "none"
       /\ savings = 0 /\ evidence = "none" /\ count = 0
       /\ snapshot = EvidenceRecord("throughput", 0, -1, 0, -1, FALSE, 0, FALSE, "ok", 0)
Submit(i) == /\ phase = "ready" /\ i \in Inputs \ {"recovery-throughput", "recovery-storage"}
            /\ input' = i /\ previousInput' = PreviousInputFor(i) /\ phase' = "assessed"
            /\ snapshot' = Evidence(i)
            /\ finding' = DerivedFinding(Evidence(i))
            /\ savings' = DerivedSavings(Evidence(i))
            /\ evidence' = DerivedEvidence(Evidence(i))
            /\ count' = IF DerivedFinding(Evidence(i)) = "none" THEN 0 ELSE 1
Recover(i) == /\ phase = "ready" /\ i \in {"recovery-throughput", "recovery-storage"}
             /\ previousInput \in AdverseInputs
             /\ input' = i /\ phase' = "assessed"
             /\ snapshot' = Evidence(i)
             /\ finding' = DerivedFinding(Evidence(i))
             /\ savings' = DerivedSavings(Evidence(i))
             /\ evidence' = DerivedEvidence(Evidence(i)) /\ count' = 1
             /\ UNCHANGED previousInput
Reset == /\ phase = "assessed" /\ phase' = "ready" /\ previousInput' = (IF input \in AdverseInputs THEN input ELSE "none")
         /\ input' = "none" /\ finding' = "none" /\ savings' = 0 /\ evidence' = "none" /\ count' = 0
         /\ snapshot' = EvidenceRecord("throughput", 0, -1, 0, -1, FALSE, 0, FALSE, "ok", 0)
Next == Submit("throughput-valid") \/ Submit("storage-valid") \/ Submit("missing-observation")
      \/ Submit("short-lookback") \/ Submit("missing-scope") \/ Submit("active-counterexample")
      \/ Submit("threshold-below") \/ Submit("threshold-equal") \/ Submit("throughput-floor") \/ Submit("duplicate")
      \/ Recover("recovery-throughput") \/ Recover("recovery-storage") \/ Reset
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in {"ready", "assessed"} /\ input \in Inputs \cup {"none"}
          /\ previousInput \in Inputs \cup {"none"}
          /\ finding \in Ids \cup {"none"} /\ savings \in 0..1500
          /\ evidence \in {"complete", "unknown", "none"} /\ count \in 0..1
NoUnverifiedSuccess == savings > 0 => evidence = "complete" /\ finding \in Ids
OneRowPerId == count <= 1
NoStaleAfterReset == phase = "ready" => finding = "none" /\ savings = 0 /\ evidence = "none" /\ count = 0
EvidenceMatchesInput ==
    /\ (input \in {"missing-observation", "short-lookback", "missing-scope", "duplicate"} => evidence = "unknown")
    /\ (input \in {"active-counterexample", "threshold-below", "threshold-equal", "throughput-floor"} => evidence = "complete")
    /\ (input \in {"recovery-throughput", "recovery-storage"} /\ previousInput \in AdverseInputs => evidence = "complete")
HappyThroughput == input \in {"throughput-valid", "recovery-throughput"} /\ finding = "wrds05.excess_throughput" /\ savings = 1500 /\ evidence = "complete"
HappyStorage == input \in {"storage-valid", "recovery-storage"} /\ finding = "wrds05.underused_storage" /\ savings = 780 /\ evidence = "complete"
AdverseUnknown == input \in {"missing-observation", "short-lookback", "missing-scope", "duplicate"} /\ finding = "none" /\ savings = 0 /\ evidence = "unknown"
BoundaryEqual == input = "threshold-equal" /\ finding = "wrds05.excess_throughput" /\ savings = 1500 /\ evidence = "complete"
BoundaryBelow == phase = "assessed" /\ input = "threshold-below" /\ finding = "none" /\ savings = 0 /\ evidence = "complete"
ThroughputFloorUnknown == phase = "assessed" /\ input = "throughput-floor" /\ finding = "none" /\ savings = 0 /\ evidence = "complete"
DuplicateOnce == input = "duplicate" /\ finding = "none" /\ savings = 0 /\ evidence = "unknown" /\ count = 0
RecoveryThroughput == phase = "assessed" /\ input = "recovery-throughput" /\ previousInput \in AdverseInputs /\ finding = "wrds05.excess_throughput" /\ savings = 1500 /\ evidence = "complete"
RecoveryStorage == phase = "assessed" /\ input = "recovery-storage" /\ previousInput \in AdverseInputs /\ finding = "wrds05.underused_storage" /\ savings = 780 /\ evidence = "complete"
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
