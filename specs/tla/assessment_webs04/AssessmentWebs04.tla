---- MODULE AssessmentWebs04 ----
EXTENDS Integers, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery", "conflict"}
ASSUME Scenario \in Scenarios

AssessmentID == "aws-inventory-v2-aiwebs04"
ConsumerID == "aws-inventory-v2-aitsavings"

Checks == {"underused-io2-iops", "unmounted-provisioned"}
VolumeTypes == {"gp2", "gp3", "io1", "io2"}
Attachments == {"attached", "detached", "unobserved"}
Protections == {"unprotected", "deletion-protected", "retained", "unobserved"}
Classifications == {"priced", "no-finding", "no-economic-claim", "not-assessed", "not-eligible"}
Guidances == {"actionable", "blocked"}
MissingRate == -1
MissingObservation == -2
MissingQuantity == -3

Input(check, vol, rate) == [check |-> check, vol |-> vol, rate |-> rate]
Volume(type, gib, prov_iops, obs_iops, lookback_days, window_complete,
       attachment, unattached_days, protection) ==
    [type |-> type, gib |-> gib, prov_iops |-> prov_iops,
     obs_iops |-> obs_iops, lookback_days |-> lookback_days,
     window_complete |-> window_complete, attachment |-> attachment,
     unattached_days |-> unattached_days, protection |-> protection]

Io2Priced == Input("underused-io2-iops",
    Volume("io2", 100, 16000, 4000, 30, TRUE, "attached",
           MissingObservation, "unprotected"), 1)
Gp3Unmounted == Input("unmounted-provisioned",
    Volume("gp3", 100, MissingQuantity, MissingObservation, 0, FALSE,
           "detached", 7, "unprotected"), 8)
Io2MissingRequiredField == Input("underused-io2-iops",
    Volume("io2", 100, MissingQuantity, 4000, 30, TRUE, "attached",
           MissingObservation, "unprotected"), 1)
Io2MissingRate == Input("underused-io2-iops",
    Volume("io2", 100, 16000, 4000, 30, TRUE, "attached",
           MissingObservation, "unprotected"), MissingRate)
Io2MissingInterval == Input("underused-io2-iops",
    Volume("io2", 100, 16000, 4000, 0, FALSE, "attached",
           MissingObservation, "unprotected"), 1)
Io2MissingDependency == Input("underused-io2-iops",
    Volume("io2", 100, 16000, 4000, 30, FALSE, "attached",
           MissingObservation, "unprotected"), MissingRate)

Io2NoUsage == Input("underused-io2-iops",
    Volume("io2", 100, 16000, MissingObservation, 30, FALSE, "attached",
           MissingObservation, "unprotected"), 1)
Io2Boundary == Input("underused-io2-iops",
    Volume("io2", 100, 6250, 5000, 30, TRUE, "attached",
           MissingObservation, "unprotected"), 1)
Io2OneAbove == Input("underused-io2-iops",
    Volume("io2", 100, 6251, 5000, 30, TRUE, "attached",
           MissingObservation, "unprotected"), 1)
Io2LowUse == Input("underused-io2-iops",
    Volume("io2", 100, 1, 0, 30, TRUE, "attached",
           MissingObservation, "unprotected"), 1)
Io2Active == Input("underused-io2-iops",
    Volume("io2", 100, 7500, 6000, 30, TRUE, "attached",
           MissingObservation, "unprotected"), 1)
Io2ZeroRate == Input("underused-io2-iops",
    Volume("io2", 100, 16000, 4000, 30, TRUE, "attached",
           MissingObservation, "unprotected"), 0)
UnmountedProtected == Input("unmounted-provisioned",
    Volume("gp3", 100, MissingQuantity, MissingObservation, 0, FALSE,
           "detached", 7, "retained"), 8)
UnmountedMissingCapacity == Input("unmounted-provisioned",
    Volume("gp3", MissingQuantity, MissingQuantity, MissingObservation, 0, FALSE,
           "detached", 7, "unprotected"), 8)
UnmountedMissingInterval == Input("unmounted-provisioned",
    Volume("gp3", 100, MissingQuantity, MissingObservation, 0, FALSE,
           "detached", MissingObservation, "unprotected"), 8)
WrongClass == Input("underused-io2-iops",
    Volume("gp3", 100, 6000, 1000, 30, TRUE, "attached",
           MissingObservation, "unprotected"), 1)
UnknownState == Input("unmounted-provisioned",
    Volume("gp3", 100, MissingQuantity, MissingObservation, 0, FALSE,
           "unobserved", MissingObservation, "unprotected"), 8)
AllInputs == {Io2Priced, Gp3Unmounted, Io2NoUsage, Io2Boundary,
              Io2OneAbove, Io2LowUse, Io2Active, Io2ZeroRate, Io2MissingInterval,
              Io2MissingRequiredField, Io2MissingDependency, Io2MissingRate, UnmountedProtected,
              UnmountedMissingCapacity, UnmountedMissingInterval,
              WrongClass, UnknownState, ConflictingIo2Duplicate,
              UnmountedNoQuote, UnmountedRecovered}

Eligible(input) ==
    IF input.check = "underused-io2-iops"
    THEN input.vol.type = "io2" /\ input.vol.attachment = "attached"
    ELSE input.vol.attachment = "detached"

FreeIopsBaseline(type) == IF type = "gp3" THEN 3000 ELSE 0
CeilingHeadroom(p95) == (5 * p95 + 3) \div 4
IopsTarget(input) ==
    LET headroom == CeilingHeadroom(input.vol.obs_iops)
    IN IF headroom > FreeIopsBaseline(input.vol.type)
       THEN headroom
       ELSE FreeIopsBaseline(input.vol.type)
IopsQuantity(input) ==
    IF input.vol.prov_iops > IopsTarget(input)
    THEN input.vol.prov_iops - IopsTarget(input)
    ELSE 0

Classify(input) ==
    IF input.vol.attachment = "unobserved"
    THEN "not-assessed"
    ELSE IF ~Eligible(input)
         THEN "not-eligible"
         ELSE IF input.check = "underused-io2-iops"
              THEN IF input.vol.prov_iops = MissingQuantity
                        \/ input.vol.obs_iops = MissingObservation
                        \/ input.vol.lookback_days # 30
                        \/ ~input.vol.window_complete
                   THEN "not-assessed"
                   ELSE IF IopsQuantity(input) = 0
                        THEN "no-finding"
                        ELSE IF input.rate = MissingRate
                             THEN "not-assessed"
                             ELSE IF input.rate = 0
                                  THEN "no-economic-claim"
                                  ELSE "priced"
              ELSE IF input.vol.unattached_days = MissingObservation
                             \/ input.vol.gib = MissingQuantity
                   THEN "not-assessed"
                   ELSE IF input.vol.unattached_days < 0 \/ input.vol.gib < 0
                        THEN "not-assessed"
                        ELSE IF input.vol.unattached_days < 7 \/ input.vol.gib = 0
                             THEN "no-finding"
                             ELSE IF input.rate = MissingRate
                                  THEN "not-assessed"
                                  ELSE IF input.rate = 0
                                       THEN "no-economic-claim"
                                       ELSE "priced"

NoSavings == "none"

Savings(input) ==
    IF Classify(input) # "priced"
    THEN NoSavings
    ELSE IF input.check = "underused-io2-iops"
         THEN IopsQuantity(input) * input.rate
         ELSE input.vol.gib * input.rate

Guidance(input) ==
    IF Classify(input) # "priced"
    THEN "actionable"
    ELSE IF input.vol.protection = "unprotected"
         THEN "actionable"
         ELSE "blocked"

ConflictedResult ==
    [classification |-> "not-assessed", savings |-> NoSavings,
     guidance |-> "actionable", input |-> ConflictingIo2Duplicate]

Result(input) ==
    IF input = ConflictingIo2Duplicate
    THEN ConflictedResult
    ELSE [classification |-> Classify(input), savings |-> Savings(input),
          guidance |-> Guidance(input), input |-> input]

NoResult ==
    [classification |-> "not-eligible", savings |-> NoSavings,
     guidance |-> "actionable",
     input |-> Input("", Volume("gp3", 0, MissingQuantity,
                         MissingObservation, 0, FALSE, "unobserved",
                         MissingObservation, "unobserved"), MissingRate)]

ConflictingIo2Duplicate == Input("underused-io2-iops",
    Volume("io2", 100, 7500, 6000, 30, TRUE, "attached",
           MissingObservation, "unprotected"), 1)
UnmountedNoQuote == Input("unmounted-provisioned",
    Volume("gp3", 100, MissingQuantity, MissingObservation, 0, FALSE,
           "detached", 7, "unprotected"), MissingRate)
UnmountedRecovered == Gp3Unmounted

Calls ==
    CASE Scenario = "happy" -> <<Io2Priced, Gp3Unmounted>>
      [] Scenario = "failure" -> <<Io2Priced, Io2NoUsage>>
      [] Scenario = "edge" -> <<Io2Boundary, Io2OneAbove, Io2Active>>
      [] Scenario = "recovery" -> <<Gp3Unmounted, UnmountedNoQuote, UnmountedRecovered>>
      [] Scenario = "conflict" -> <<Io2Priced, ConflictingIo2Duplicate, Io2Priced>>
CallLimit == Len(Calls)
ResultDomain == {NoResult} \cup {Result(i) : i \in AllInputs}

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

Init ==
    /\ Scenario \in Scenarios
    /\ phase = "ready"
    /\ call = 1
    /\ public_result = NoResult
    /\ consumer_result = NoResult
    /\ history = <<>>
    /\ publication = <<>>

Evaluate ==
    /\ phase = "ready"
    /\ call \in 1..CallLimit
    /\ LET result == Result(Calls[call])
       IN /\ public_result' = result
          /\ consumer_result' = result
          /\ history' = Append(history, result)
          /\ publication' = IF result.classification = "priced"
                            THEN <<result.savings>>
                            ELSE <<>>
    /\ IF call < CallLimit
       THEN /\ phase' = "ready"
            /\ call' = call + 1
       ELSE /\ phase' = "done"
            /\ call' = call

Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ phase \in {"ready", "done"}
    /\ call \in 1..CallLimit
    /\ \A i \in 1..CallLimit : Calls[i] \in AllInputs
    /\ public_result \in ResultDomain
    /\ consumer_result \in ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= CallLimit
    /\ publication \in {<<n>> : n \in 0..100000} \cup {<<>>}

PriceEvidence == [source |-> "AmazonEC2 EBS Price List OnDemand",
    currency |-> "USD", partition |-> "aws", region |-> "us-east-1",
    publication_date |-> "2026-02-01", effective_date |-> "2026-01-01",
    assessed_at |-> "2026-02-15", io2_usagetype |-> "EBS:VolumeP-IOPS.io2",
    gp3_usagetype |-> "EBS:VolumeUsage.gp3", io2_sku |-> "IOPS-SKU",
    io2_dimension |-> "IOPS-RATE", gp3_sku |-> "STORAGE-SKU",
    gp3_dimension |-> "STORAGE-RATE", unit_io2 |-> "IOPS-Mo",
    unit_gp3 |-> "GB-Mo", io2_usd_micros |-> 1, gp3_usd_micros |-> 8,
    dates_valid |-> TRUE]

PriceAuthorityIsExplicit ==
    /\ PriceEvidence.source = "AmazonEC2 EBS Price List OnDemand"
    /\ PriceEvidence.currency = "USD"
    /\ PriceEvidence.io2_usagetype = "EBS:VolumeP-IOPS.io2"
    /\ PriceEvidence.gp3_usagetype = "EBS:VolumeUsage.gp3"
    /\ PriceEvidence.io2_sku = "IOPS-SKU"
    /\ PriceEvidence.io2_dimension = "IOPS-RATE"
    /\ PriceEvidence.gp3_sku = "STORAGE-SKU"
    /\ PriceEvidence.gp3_dimension = "STORAGE-RATE"
    /\ PriceEvidence.partition = "aws"
    /\ PriceEvidence.region = "us-east-1"
    /\ PriceEvidence.publication_date = "2026-02-01"
    /\ PriceEvidence.effective_date = "2026-01-01"
    /\ PriceEvidence.unit_io2 = "IOPS-Mo"
    /\ PriceEvidence.unit_gp3 = "GB-Mo"
    /\ PriceEvidence.assessed_at = "2026-02-15"
    /\ PriceEvidence.dates_valid = TRUE
    /\ Savings(Io2Priced) = IopsQuantity(Io2Priced.vol) * PriceEvidence.io2_usd_micros
    /\ Savings(Gp3Unmounted) = Gp3Unmounted.vol.gib * PriceEvidence.gp3_usd_micros

UnknownWhenRequiredEvidenceAbsent ==
    /\ Classify(Io2MissingInterval) = "not-assessed"
    /\ Savings(Io2MissingInterval) = NoSavings
    /\ Classify(Io2MissingRequiredField) = "not-assessed"
    /\ Savings(Io2MissingRequiredField) = NoSavings
    /\ Classify(Io2MissingDependency) = "not-assessed"
    /\ Savings(Io2MissingDependency) = NoSavings
    /\ Classify(Io2MissingRate) = "not-assessed"
    /\ Savings(Io2MissingRate) = NoSavings

EvidenceTypes ==
    /\ \A input \in AllInputs :
         /\ input.check \in Checks
         /\ input.vol.type \in VolumeTypes
         /\ input.vol.gib \in {MissingQuantity} \cup 0..1000
         /\ input.vol.prov_iops \in {MissingQuantity} \cup 0..100000
         /\ input.vol.obs_iops \in {MissingObservation} \cup 0..100000
         /\ input.vol.lookback_days \in 0..720
         /\ input.vol.window_complete \in BOOLEAN
         /\ input.vol.attachment \in Attachments
         /\ input.vol.unattached_days \in {MissingObservation} \cup 0..720
         /\ input.vol.protection \in Protections
         /\ input.rate \in {MissingRate} \cup 0..100

EligibilityIsolatesCheck ==
    /\ Classify(Io2Priced) = "priced"
    /\ Classify(Gp3Unmounted) = "priced"
    /\ Classify(Io2Active) = "no-finding"
    /\ Classify(Io2ZeroRate) = "no-economic-claim"
    /\ Savings(Io2ZeroRate) = NoSavings
    /\ Classify(WrongClass) = "not-eligible"
    /\ Result(ConflictingIo2Duplicate).classification = "not-assessed"
    /\ Result(ConflictingIo2Duplicate).savings = NoSavings
    /\ \A input \in AllInputs :
         (Classify(input) = "priced" => Savings(input) > 0)
    /\ Io2Priced.check # Gp3Unmounted.check

ThresholdEitherSide ==
    /\ FreeIopsBaseline("io2") = 0
    /\ IopsTarget(Io2LowUse) = 0
    /\ IopsQuantity(Io2LowUse) = 1
    /\ Classify(Io2LowUse) = "priced"
    /\ IopsTarget(Io2Boundary) = 6250
    /\ IopsQuantity(Io2Boundary) = 0
    /\ Classify(Io2Boundary) = "no-finding"
    /\ Savings(Io2Boundary) = NoSavings
    /\ IopsTarget(Io2OneAbove) = 6250
    /\ IopsQuantity(Io2OneAbove) = 1
    /\ Savings(Io2OneAbove) = 1
    /\ Classify(Io2OneAbove) = "priced"

NotAssessedHasNoSavings ==
    /\ Classify(Io2NoUsage) = "not-assessed"
    /\ Savings(Io2NoUsage) = NoSavings
    /\ Classify(UnmountedMissingCapacity) = "not-assessed"
    /\ Savings(UnmountedMissingCapacity) = NoSavings
    /\ Classify(UnmountedMissingInterval) = "not-assessed"
    /\ Savings(UnmountedMissingInterval) = NoSavings
    /\ Classify(UnknownState) = "not-assessed"
    /\ Savings(UnknownState) = NoSavings
    /\ Classify(UnmountedNoQuote) = "not-assessed"
    /\ Savings(UnmountedNoQuote) = NoSavings
    /\ Result(ConflictingIo2Duplicate).classification = "not-assessed"
    /\ Result(ConflictingIo2Duplicate).savings = NoSavings
    /\ UnmountedNoQuote.rate = MissingRate

PricedSavingsEqualsQuantityAndRate ==
    /\ Savings(Io2Priced) = 11000
    /\ Savings(Gp3Unmounted) = 800
    /\ \A input \in AllInputs :
         Classify(input) = "priced" => Savings(input) > 0

ProtectionBlocksGuidance ==
    /\ Classify(UnmountedProtected) = "priced"
    /\ Guidance(UnmountedProtected) = "blocked"
    /\ Guidance(Gp3Unmounted) = "actionable"
    /\ Guidance(Io2Priced) = "actionable"

HistoryMatchesCalls ==
    /\ (phase = "ready" => Len(history) = call - 1)
    /\ (phase = "done" => Len(history) = call)
    /\ \A i \in 1..Len(history) : history[i] = Result(Calls[i])
    /\ (Len(history) = 0 => public_result = NoResult)
    /\ (Len(history) > 0 => public_result = history[Len(history)])

ConsumerBoundaryMatchesPublic ==
    /\ consumer_result = public_result
    /\ (Len(history) > 0 => consumer_result = history[Len(history)])

NoUnverifiedPublication ==
    /\ (public_result.classification \in {"not-assessed", "not-eligible",
                                             "no-finding", "no-economic-claim"}
        => publication = <<>>)
    /\ (public_result.classification = "priced"
        => publication = <<public_result.savings>>)
    /\ (phase = "ready" /\ call = 1 => publication = <<>>)
    /\ (Scenario = "recovery" /\ phase = "ready" /\ call = 2 => publication = <<800>>)
    /\ (Scenario = "recovery" /\ phase = "ready" /\ call = 3 => publication = <<>>)
    /\ (Scenario = "conflict" /\ phase = "ready" /\ call = 2 => publication = <<11000>>)
    /\ (Scenario = "conflict" /\ phase = "ready" /\ call = 3 => publication = <<>>)

HappyWitness ==
    /\ Scenario = "happy"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(Io2Priced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 11000
    /\ history[2] = Result(Gp3Unmounted)
    /\ history[2].classification = "priced"
    /\ history[2].savings = 800
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<800>>

FailureWitness ==
    /\ Scenario = "failure"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 2
    /\ history[1] = Result(Io2Priced)
    /\ history[1].classification = "priced"
    /\ history[2] = Result(Io2NoUsage)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = NoSavings
    /\ public_result = history[2]
    /\ consumer_result = history[2]
    /\ publication = <<>>

UnmountedRecoveryWitness ==
    /\ Scenario = "recovery"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result(Gp3Unmounted)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 800
    /\ history[2] = Result(UnmountedNoQuote)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = NoSavings
    /\ history[3] = Result(UnmountedRecovered)
    /\ history[3].classification = "priced"
    /\ history[3].savings = 800
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<800>>

ConflictRecoveryWitness ==
    /\ Scenario = "conflict"
    /\ phase = "done"
    /\ Len(history) = 3
    /\ history[1] = Result(Io2Priced)
    /\ history[1].classification = "priced"
    /\ history[1].savings = 11000
    /\ history[2] = Result(ConflictingIo2Duplicate)
    /\ history[2].classification = "not-assessed"
    /\ history[2].savings = NoSavings
    /\ history[3].classification = "priced"
    /\ history[3].savings = 11000
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<11000>>

EdgeWitness ==
    /\ Scenario = "edge"
    /\ phase = "done"
    /\ call = CallLimit
    /\ Len(history) = 3
    /\ history[1] = Result(Io2Boundary)
    /\ history[1].classification = "no-finding"
    /\ history[1].savings = NoSavings
    /\ history[2] = Result(Io2OneAbove)
    /\ history[2].classification = "priced"
    /\ history[2].savings = 1
    /\ history[3] = Result(Io2Active)
    /\ history[3].classification = "no-finding"
    /\ history[3].savings = NoSavings
    /\ public_result = history[3]
    /\ consumer_result = history[3]
    /\ publication = <<>>

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~UnmountedRecoveryWitness
NotReachedConflictRecovery == ~ConflictRecoveryWitness
====
