---- MODULE AssessmentBackup06 ----
EXTENDS Integers, Sequences, FiniteSets

\* Bounded transition model of the temporary migration backup and expired
\* AMI archive policies, the pure classifier, and its publication boundary.
CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "recovery"}
ASSUME Scenario \in Scenarios
Checks == {"temporary-migration-backup", "expired-ami-archive"}
Kinds == {"ebs-snapshot", "ami-archive"}
Outcomes == {"not-assessed", "not-eligible", "excluded-dependency", "excluded-protection", "priced", "below-threshold"}
ReasonDomain == {"missing-evidence", "missing-price", "insufficient-lookback", "invalid-quantity", "invalid-rate", "none"}
Missing == -1
Lookback == 30
AgeDomain == {Missing, -2, 29, 30, 89, 90, 91}
DaysDomain == {Missing, -2, 10, 30, 45}
GibDomain == {Missing, -2, 0, 9, 10, 500}
RateDomain == {Missing, -2, 10, 25, 100001}

Evidence(kind, migration, completed, expired, dependent, age, gib, days, rate) ==
    [kind |-> kind, migration |-> migration, completed |-> completed,
     expired |-> expired, dependent |-> dependent, protection |-> FALSE, age |-> age, gib |-> gib, days |-> days, rate |-> rate, point |-> 1, scope |-> 7]

Migration == Evidence("ebs-snapshot", TRUE, TRUE, FALSE, FALSE, 30, 500, 45, 25)
Archive == Evidence("ami-archive", FALSE, FALSE, TRUE, FALSE, 90, 500, 45, 25)
MigrationWrongPurpose == Evidence("ebs-snapshot", FALSE, TRUE, FALSE, FALSE, 30, 500, 45, 25)
MigrationIncomplete == Evidence("ebs-snapshot", TRUE, FALSE, FALSE, FALSE, 30, 500, 45, 25)
ArchiveNotExpired == Evidence("ami-archive", FALSE, FALSE, FALSE, FALSE, 90, 500, 45, 25)
MissingInterval == Evidence("ami-archive", FALSE, FALSE, TRUE, FALSE, 90, 500, Missing, 25)
MissingRate == [Archive EXCEPT !.rate = Missing]
MissingMigrationRate == [Migration EXCEPT !.rate = Missing]
HighMigrationRate == [Migration EXCEPT !.rate = 100001]
NegativeMigrationRate == [Migration EXCEPT !.rate = -2]
MissingSubject == [Archive EXCEPT !.point = Missing]
NegativeRate == [Archive EXCEPT !.rate = -2]
NegativeQuantity == [Archive EXCEPT !.gib = -2]
HighRate == [Archive EXCEPT !.gib = 1, !.rate = 100001]
NegativeInterval == [Archive EXCEPT !.days = -2]
ShortInterval == [Archive EXCEPT !.days = 10]
MissingArchiveExpiry == [Archive EXCEPT !.expired = Missing]
MissingMigrationCompletion == [Migration EXCEPT !.completed = Missing]
LiveDependent == Evidence("ami-archive", FALSE, FALSE, TRUE, TRUE, 90, 500, 45, 25)
ProtectedArchive == [Archive EXCEPT !.protection = TRUE]
MissingProtection == [Archive EXCEPT !.protection = Missing]
CandidateQuantity == Evidence("ami-archive", FALSE, FALSE, TRUE, FALSE, 90, 10, 45, 10)
SmallerCandidateQuantity == Evidence("ami-archive", FALSE, FALSE, TRUE, FALSE, 90, 9, 45, 10)

CheckKind(c) == IF c = "temporary-migration-backup" THEN "ebs-snapshot" ELSE "ami-archive"
AgeThreshold(c) == IF c = "temporary-migration-backup" THEN 30 ELSE 90
RequiredLookback(c) == 30
RequiredSignal(c, e) == IF c = "temporary-migration-backup"
                         THEN e.migration = TRUE /\ e.completed = TRUE
                         ELSE e.expired = TRUE
\* Boolean evidence fields are tri-state: FALSE/TRUE are real observations and
\* Missing (-1) is the explicit "no evidence" tag, so a Boolean field never
\* mixes with a number in one comparison.
BoolEvidenceDomain == {FALSE, TRUE, Missing}
Common(e) == e.kind \in Kinds /\ e.dependent \in BoolEvidenceDomain
            /\ e.point # Missing /\ e.scope # Missing
            /\ e.age \in AgeDomain \ {Missing}
            /\ e.gib \in GibDomain \ {Missing} /\ e.days \in DaysDomain \ {Missing}
MissingEvidence(c, e) == e.point = Missing \/ e.scope = Missing
                       \/ e.age = Missing \/ e.gib = Missing \/ e.days = Missing
                       \/ ~e.dependent \in BoolEvidenceDomain \/ ~e.protection \in BoolEvidenceDomain
                       \/ e.kind = Missing
                       \/ (c = "temporary-migration-backup" /\ (~e.migration \in BoolEvidenceDomain \/ ~e.completed \in BoolEvidenceDomain))
                       \/ (c = "expired-ami-archive" /\ ~e.expired \in BoolEvidenceDomain)
AssessmentReason(c, e) ==
    IF ~Common(e) \/ MissingEvidence(c, e)
    THEN "missing-evidence"
    ELSE IF e.days < 0 \/ e.age < 0 \/ e.gib < 0
    THEN "invalid-quantity"
    ELSE IF e.rate # Missing /\ e.rate < 0
    THEN "invalid-rate"
    ELSE IF e.days < MAX(Lookback, RequiredLookback(c))
    THEN "insufficient-lookback"
    ELSE IF e.kind # CheckKind(c) \/ e.age < AgeThreshold(c) \/ ~RequiredSignal(c, e)
    THEN "none"
    ELSE IF e.dependent \/ e.protection
    THEN "none"
    ELSE "missing-price"
Classify(c, e) ==
    IF ~Common(e) \/ MissingEvidence(c, e)
    THEN "not-assessed"
    ELSE IF e.days < 0 \/ e.age < 0 \/ e.gib < 0 THEN "not-assessed"
    ELSE IF e.rate # Missing /\ e.rate < 0 THEN "not-assessed"
    ELSE IF e.days < MAX(Lookback, RequiredLookback(c)) THEN "not-assessed"
    ELSE IF e.kind # CheckKind(c) \/ e.age < AgeThreshold(c) \/ ~RequiredSignal(c,e)
         THEN "not-eligible"
    ELSE IF e.dependent THEN "excluded-dependency"
    ELSE IF e.protection THEN "excluded-protection"
    ELSE "not-assessed"
Finding(c,e) == [id |-> c, subject |-> e.point, scope |-> e.scope,
                 outcome |-> Classify(c,e), reason |-> AssessmentReason(c,e),
                 savings |-> 0, price_source |-> "none", amount_basis |-> "absent"]

HappyCalls == <<[check |-> "temporary-migration-backup", evidence |-> Migration],
                [check |-> "expired-ami-archive", evidence |-> Archive]>>
FailureCalls == <<[check |-> "expired-ami-archive", evidence |-> Archive],
                  [check |-> "temporary-migration-backup", evidence |-> HighMigrationRate],
                  [check |-> "temporary-migration-backup", evidence |-> NegativeMigrationRate],
                  [check |-> "temporary-migration-backup", evidence |-> Migration],
                  [check |-> "expired-ami-archive", evidence |-> MissingInterval],
                  [check |-> "expired-ami-archive", evidence |-> ShortInterval],
                  [check |-> "expired-ami-archive", evidence |-> MissingRate],
                  [check |-> "expired-ami-archive", evidence |-> NegativeRate],
                  [check |-> "expired-ami-archive", evidence |-> NegativeQuantity],
                  [check |-> "expired-ami-archive", evidence |-> Archive],
                  [check |-> "expired-ami-archive", evidence |-> MissingSubject],
                  [check |-> "expired-ami-archive", evidence |-> MissingScope],
                  [check |-> "expired-ami-archive", evidence |-> HighRate]>>
MigrationMissingScope == [Migration EXCEPT !.scope = Missing]
MissingScope == [Archive EXCEPT !.scope = Missing]
RecoveryCalls == <<[check |-> "temporary-migration-backup", evidence |-> MigrationMissingScope],
                  [check |-> "temporary-migration-backup", evidence |-> Migration],
                  [check |-> "expired-ami-archive", evidence |-> MissingScope],
                  [check |-> "expired-ami-archive", evidence |-> Archive]>>
EdgeCalls == <<[check |-> "expired-ami-archive", evidence |-> CandidateQuantity],
              [check |-> "expired-ami-archive", evidence |-> SmallerCandidateQuantity],
              [check |-> "expired-ami-archive", evidence |-> LiveDependent],
              [check |-> "expired-ami-archive", evidence |-> ProtectedArchive]>>
Calls == CASE Scenario = "happy" -> HappyCalls [] Scenario = "failure" -> FailureCalls [] Scenario = "edge" -> EdgeCalls [] Scenario = "recovery" -> RecoveryCalls
CallLimit == Len(Calls)

VARIABLES phase, call, public_result, consumer_result, history, publication
vars == <<phase, call, public_result, consumer_result, history, publication>>

\* Public consume_savings_csv returns only its header for Backup findings without
\* a typed source that binds candidate values to USD/GiB-month.
ConsumerRowDomain == {[id |-> c, subject |-> s, scope |-> q,
                    savings_usd_cents |-> n, currency |-> "USD", period |-> "monthly"] :
    c \in Checks, s \in {1, Absent}, q \in {7, Absent}, n \in Nat}
\* Mirror the public share-safe CSV gate: a savings row needs a priced finding,
\* an authoritative USD source, a gross USD amount basis, and identified scope.
\* The deployed Backup findings have no source binding and carry Absent basis.
SavingsCsvRows(f) ==
    IF f.outcome = "priced" /\ f.price_source = "typed-usd" /\ f.amount_basis = "gross"
       /\ f.subject # Absent /\ f.scope # Absent
    THEN <<[id |-> f.id, subject |-> f.subject, scope |-> f.scope,
            savings_usd_cents |-> f.savings, currency |-> "USD", period |-> "monthly"]>>
    ELSE <<>>
ConsumerRows(f) == SavingsCsvRows(f)
\* Sentinel type consistency: numeric fields use Absent (-1) as the "no
\* evidence" tag; Boolean evidence fields use the BoolEvidenceDomain tri-state
\* defined below instead of mixing FALSE with a numeric sentinel.
Absent == -1
NoResult == [id |-> "none", subject |-> Absent, scope |-> Absent, outcome |-> "not-assessed", reason |-> "missing-evidence", savings |-> 0]
Init == /\ phase = "ready" /\ call = 1 /\ public_result = NoResult
          /\ consumer_result = <<>> /\ history = <<>> /\ publication = <<>>
Evaluate ==
    /\ phase = "ready" /\ call \in 1..CallLimit
    /\ LET c == Calls[call] f == Finding(c.check, c.evidence)
       IN /\ public_result' = f
          /\ history' = Append(history, f)
    /\ phase' = "project" /\ call' = call
    /\ UNCHANGED <<consumer_result, publication>>
ProjectConsumer ==
    /\ phase = "project"
    /\ consumer_result' = ConsumerRows(public_result)
    /\ publication' = consumer_result'
    /\ IF call < CallLimit THEN /\ phase' = "ready" /\ call' = call + 1
       ELSE /\ phase' = "done" /\ call' = call
    /\ UNCHANGED <<public_result, history>>
Terminal == /\ phase = "done" /\ UNCHANGED vars
Next == Evaluate \/ ProjectConsumer \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK == /\ phase \in {"ready", "project", "done"} /\ call \in 1..CallLimit
          /\ history \in Seq({[id |-> c, subject |-> s, scope |-> q, outcome |-> o, reason |-> r, savings |-> 0, price_source |-> p, amount_basis |-> b] : c \in Checks, s \in {1, Absent}, q \in {7, Absent}, o \in Outcomes, r \in ReasonDomain, p \in {"none", "typed-usd"}, b \in {"absent", "gross"}})
          /\ Len(history) <= CallLimit
          /\ consumer_result \in Seq(ConsumerRowDomain)
          /\ publication \in Seq(ConsumerRowDomain)
Isolation == /\ Classify("temporary-migration-backup", Migration) = "not-assessed"
             /\ Finding("temporary-migration-backup", [Migration EXCEPT !.age = 29]).outcome = "not-eligible"
             /\ Finding("expired-ami-archive", [Archive EXCEPT !.age = 89]).outcome = "not-eligible"
             /\ Classify("expired-ami-archive", Migration) = "not-eligible"
             /\ Classify("expired-ami-archive", Archive) = "not-assessed"
             /\ Classify("temporary-migration-backup", Archive) = "not-eligible"
             /\ Classify("temporary-migration-backup", MigrationWrongPurpose) = "not-eligible"
             /\ Classify("temporary-migration-backup", MigrationIncomplete) = "not-eligible"
             /\ Classify("expired-ami-archive", ArchiveNotExpired) = "not-eligible"
CandidateAmountsRemainUnpriced == /\ Classify("expired-ami-archive", CandidateQuantity) = "not-assessed"
                                   /\ Finding("expired-ami-archive", CandidateQuantity).reason = "missing-price"
                                   /\ Classify("expired-ami-archive", SmallerCandidateQuantity) = "not-assessed"
                                   /\ Finding("expired-ami-archive", SmallerCandidateQuantity).reason = "missing-price"
                                   /\ SavingsCsvRows(Finding("expired-ami-archive", CandidateQuantity)) = <<>>
UnknownAndExclusionNoSavings == /\ Classify("expired-ami-archive", MissingInterval) = "not-assessed"
                                 /\ Classify("expired-ami-archive", MissingRate) = "not-assessed"
                                 /\ Classify("expired-ami-archive", ShortInterval) = "not-assessed"
                                 /\ Classify("expired-ami-archive", NegativeInterval) = "not-assessed"
                                 /\ Classify("expired-ami-archive", MissingArchiveExpiry) = "not-assessed"
                                 /\ Classify("temporary-migration-backup", MissingMigrationCompletion) = "not-assessed"
                                 /\ Classify("expired-ami-archive", MissingScope) = "not-assessed"
                                 /\ Classify("expired-ami-archive", MissingSubject) = "not-assessed"
                                 /\ Finding("expired-ami-archive", MissingSubject).reason = "missing-evidence"
                                 /\ Finding("expired-ami-archive", MissingSubject).subject = Absent
                                 /\ Finding("expired-ami-archive", MissingSubject).scope = 7
                                 /\ Classify("expired-ami-archive", LiveDependent) = "excluded-dependency"
                                 /\ Classify("expired-ami-archive", ProtectedArchive) = "excluded-protection"
                                 /\ Classify("expired-ami-archive", MissingProtection) = "not-assessed"
                                 /\ Finding("expired-ami-archive", MissingInterval).savings = 0
                                 /\ Finding("expired-ami-archive", MissingRate).savings = 0
                                 /\ Finding("expired-ami-archive", MissingInterval).reason = "missing-evidence"
                                 /\ Finding("expired-ami-archive", ShortInterval).reason = "insufficient-lookback"
                                 /\ Finding("expired-ami-archive", NegativeInterval).reason = "invalid-quantity"
                                 /\ Finding("expired-ami-archive", MissingRate).reason = "missing-price"
                                 /\ Classify("expired-ami-archive", NegativeRate) = "not-assessed"
                                   /\ Classify("expired-ami-archive", NegativeQuantity) = "not-assessed"
                                   /\ SavingsCsvRows(Finding("expired-ami-archive", Archive)) = <<>>
                                 /\ SavingsCsvRows(Finding("temporary-migration-backup", Migration)) = <<>>
                                 /\ SavingsCsvRows([Finding("expired-ami-archive", Archive) EXCEPT !.outcome = "priced", !.price_source = "typed-usd", !.amount_basis = "absent", !.savings = 100]) = <<>>
                                 /\ SavingsCsvRows([Finding("expired-ami-archive", Archive) EXCEPT !.outcome = "priced", !.price_source = "typed-usd", !.amount_basis = "gross", !.savings = 100]) # <<>>
                                 /\ SavingsCsvRows([Finding("expired-ami-archive", Archive) EXCEPT !.outcome = "priced", !.price_source = "none"]) = <<>>
                                 /\ SavingsCsvRows([Finding("expired-ami-archive", Archive) EXCEPT !.outcome = "priced", !.scope = Absent]) = <<>>
                                 /\ Finding("expired-ami-archive", NegativeRate).reason = "invalid-rate"
                                 /\ Finding("expired-ami-archive", NegativeQuantity).reason = "invalid-quantity"
                                 /\ Classify("temporary-migration-backup", MissingMigrationRate) = "not-assessed"
                                 /\ Finding("temporary-migration-backup", MissingMigrationRate).reason = "missing-price"
                                 /\ Classify("temporary-migration-backup", HighMigrationRate) = "not-assessed"
                                 /\ Finding("temporary-migration-backup", HighMigrationRate).reason = "missing-price"
                                 /\ Classify("temporary-migration-backup", NegativeMigrationRate) = "not-assessed"
                                 /\ Finding("temporary-migration-backup", NegativeMigrationRate).reason = "invalid-rate"
                                 /\ AssessmentReason("expired-ami-archive", HighRate) = "missing-price"
                                 /\ HighRate.rate > 100000
                                 /\ HighRate.rate \in RateDomain
                                 /\ Classify("expired-ami-archive", HighRate) = "not-assessed"
                                 /\ Finding("expired-ami-archive", HighRate).reason = "missing-price"
                                 /\ Finding("expired-ami-archive", HighRate).savings = 0
                                 /\ Finding("expired-ami-archive", MissingScope).savings = 0
                                 /\ Finding("expired-ami-archive", MissingScope).subject = 1
                                 /\ Finding("expired-ami-archive", MissingScope).scope = Absent
                                 /\ Finding("expired-ami-archive", MissingScope).reason = "missing-evidence"
                                 /\ Finding("expired-ami-archive", LiveDependent).savings = 0
LastEvaluatedCall == IF phase = "ready" THEN call - 1 ELSE call
HistoryMatchesCalls == /\ (phase = "ready" => Len(history) = call - 1)
                      /\ (phase = "project" => Len(history) = call)
                      /\ (phase = "done" => Len(history) = call)
                      /\ \A i \in 1..Len(history) : history[i] = Finding(Calls[i].check, Calls[i].evidence)
                      /\ (Len(history) = 0 => public_result = NoResult)
                      /\ (Len(history) > 0 => public_result = history[Len(history)])
ConsumerBoundaryMatchesPublic ==
    /\ (phase = "project" =>
        IF call = 1
        THEN consumer_result = <<>> /\ publication = <<>>
        ELSE consumer_result = ConsumerRows(history[call - 1])
             /\ publication = consumer_result)
    /\ (phase \in {"ready", "done"} /\ Len(history) = 0 =>
        consumer_result = <<>> /\ publication = <<>>)
    /\ (phase \in {"ready", "done"} /\ Len(history) > 0 =>
        consumer_result = ConsumerRows(history[Len(history)])
        /\ publication = consumer_result)
NoUnverifiedPublication ==
    /\ consumer_result = <<>>
    /\ publication = <<>>
    /\ \A i \in 1..Len(history) : ConsumerRows(history[i]) = <<>>
HappyWitness == Scenario = "happy" /\ phase = "done" /\ Len(history) = 2
                /\ history[1] = Finding("temporary-migration-backup", Migration)
                /\ history[1].outcome = "not-assessed" /\ history[1].reason = "missing-price"
                /\ history[1].savings = 0
                /\ history[2] = Finding("expired-ami-archive", Archive)
                /\ history[2].outcome = "not-assessed" /\ history[2].reason = "missing-price"
                /\ history[2].savings = 0 /\ publication = <<>>
FailureWitness == Scenario = "failure" /\ phase = "done" /\ Len(history) = Len(FailureCalls)
                  /\ history[1] = Finding("expired-ami-archive", Archive)
                  /\ history[1].outcome = "not-assessed" /\ history[1].reason = "missing-price"
                  /\ history[1].savings = 0
                  /\ history[2] = Finding("temporary-migration-backup", HighMigrationRate)
                  /\ history[2].outcome = "not-assessed" /\ history[2].reason = "missing-price"
                  /\ history[2].savings = 0
                  /\ ConsumerRows(history[2]) = <<>>
                  /\ history[3] = Finding("temporary-migration-backup", NegativeMigrationRate)
                  /\ history[3].outcome = "not-assessed" /\ history[3].reason = "invalid-rate"
                  /\ history[3].savings = 0
                  /\ history[4] = Finding("temporary-migration-backup", Migration)
                  /\ history[4].outcome = "not-assessed" /\ history[4].reason = "missing-price"
                  /\ history[4].savings = 0
                  /\ ConsumerRows(history[4]) = <<>>
                  /\ history[5] = Finding("expired-ami-archive", MissingInterval)
                  /\ history[5].outcome = "not-assessed" /\ history[5].reason = "missing-evidence"
                  /\ history[5].savings = 0
                  /\ history[6] = Finding("expired-ami-archive", ShortInterval)
                  /\ history[6].outcome = "not-assessed" /\ history[6].reason = "insufficient-lookback"
                  /\ history[6].savings = 0
                  /\ history[7] = Finding("expired-ami-archive", MissingRate)
                  /\ history[7].outcome = "not-assessed" /\ history[7].reason = "missing-price"
                  /\ history[7].savings = 0
                  /\ ConsumerRows(history[7]) = <<>>
                  /\ history[8] = Finding("expired-ami-archive", NegativeRate)
                  /\ history[8].outcome = "not-assessed" /\ history[8].reason = "invalid-rate"
                  /\ history[8].savings = 0
                  /\ ConsumerRows(history[8]) = <<>>
                  /\ history[9] = Finding("expired-ami-archive", NegativeQuantity)
                  /\ history[9].outcome = "not-assessed" /\ history[9].reason = "invalid-quantity"
                  /\ history[9].savings = 0
                  /\ ConsumerRows(history[9]) = <<>>
                  /\ history[10] = Finding("expired-ami-archive", Archive)
                  /\ history[10].outcome = "not-assessed" /\ history[10].reason = "missing-price"
                  /\ history[10].savings = 0
                  /\ history[11] = Finding("expired-ami-archive", MissingSubject)
                  /\ history[11].outcome = "not-assessed" /\ history[11].reason = "missing-evidence"
                  /\ history[11].savings = 0 /\ history[11].subject = Absent /\ history[11].scope = 7
                  /\ history[12] = Finding("expired-ami-archive", MissingScope)
                  /\ history[12].outcome = "not-assessed" /\ history[12].reason = "missing-evidence"
                  /\ history[12].savings = 0 /\ publication = <<>>
                  /\ history[13] = Finding("expired-ami-archive", HighRate)
                  /\ history[13].outcome = "not-assessed" /\ history[13].reason = "missing-price"
                  /\ history[13].savings = 0
                  /\ HighRate.rate > 100000
                  /\ HighRate.rate \in RateDomain
                  /\ ConsumerRows(history[13]) = <<>>
EdgeWitness == Scenario = "edge" /\ phase = "done" /\ Len(history) = Len(EdgeCalls)
               /\ history[1] = Finding("expired-ami-archive", CandidateQuantity)
               /\ history[1].outcome = "not-assessed" /\ history[1].reason = "missing-price"
               /\ history[1].savings = 0
               /\ history[2] = Finding("expired-ami-archive", SmallerCandidateQuantity)
               /\ history[2].outcome = "not-assessed" /\ history[2].reason = "missing-price"
               /\ history[2].savings = 0
               /\ history[3] = Finding("expired-ami-archive", LiveDependent)
               /\ history[3].outcome = "excluded-dependency" /\ history[3].savings = 0
               /\ history[4] = Finding("expired-ami-archive", ProtectedArchive)
               /\ history[4].outcome = "excluded-protection" /\ history[4].savings = 0
               /\ publication = <<>>
RecoveryWitness == Scenario = "recovery" /\ phase = "done" /\ Len(history) = Len(RecoveryCalls)
                  /\ history[1] = Finding("temporary-migration-backup", MigrationMissingScope)
                  /\ history[1].outcome = "not-assessed" /\ history[1].reason = "missing-evidence"
                  /\ history[1].savings = 0
                  /\ history[2] = Finding("temporary-migration-backup", Migration)
                  /\ history[2].outcome = "not-assessed" /\ history[2].reason = "missing-price"
                  /\ history[2].savings = 0
                  /\ ConsumerRows(history[2]) = <<>> /\ publication = <<>>
                  /\ history[3] = Finding("expired-ami-archive", MissingScope)
                  /\ history[3].outcome = "not-assessed" /\ history[3].reason = "missing-evidence"
                  /\ history[3].savings = 0
                  /\ ConsumerRows(history[3]) = <<>> /\ publication = <<>>
                  /\ history[4] = Finding("expired-ami-archive", Archive)
                  /\ history[4].outcome = "not-assessed" /\ history[4].reason = "missing-price"
                  /\ history[4].savings = 0
                  /\ publication = <<>>
                  /\ consumer_result = <<>>
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedRecovery == ~RecoveryWitness

====
