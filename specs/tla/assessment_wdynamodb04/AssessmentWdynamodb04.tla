---- MODULE AssessmentWdynamodb04 ----
EXTENDS Integers, FiniteSets, Sequences

CONSTANTS StaleID, StreamID, GlobalKind, StreamKind, Missing,
          StaleThresholdMs, LookbackMs, StreamRetentionMs,
          Success, Unknown, NotEligible, Outcomes,
          TrustMissing, IgnoreID, IgnoreThreshold, IgnoreDuplicates

\* Numeric abstraction of production classification, the bounded batch
\* consumer, and current-view report publication.
VARIABLES input, result, published, calls
vars == <<input, result, published, calls>>

GlobalEvidence(interval, scope, replicas, latency) ==
    [kind |-> GlobalKind, interval_ms |-> interval, scope_complete |-> scope,
     replica_count |-> replicas, latency_ms |-> latency,
     stream_enabled |-> Missing, consumers |-> Missing, age_ms |-> Missing]
StreamEvidence(interval, scope, enabled, consumers, age) ==
    [kind |-> StreamKind, interval_ms |-> interval, scope_complete |-> scope,
     replica_count |-> Missing, latency_ms |-> Missing,
     stream_enabled |-> enabled, consumers |-> consumers, age_ms |-> age]
Observation(check, subject, evidence) ==
    [check_id |-> check, subject |-> subject, evidence |-> evidence]

GoodReplica == Observation(StaleID, "global-table-1",
    GlobalEvidence(LookbackMs, TRUE, 2, StaleThresholdMs))
BelowReplica == Observation(StaleID, "global-table-1",
    GlobalEvidence(LookbackMs, TRUE, 2, StaleThresholdMs - 1))
AboveReplica == Observation(StaleID, "global-table-1",
    GlobalEvidence(LookbackMs, TRUE, 2, StaleThresholdMs + 1))
MissingReplica == Observation(StaleID, "global-table-1",
    GlobalEvidence(LookbackMs, TRUE, 2, Missing))
NoIntervalReplica == Observation(StaleID, "global-table-1",
    GlobalEvidence(Missing, TRUE, 2, StaleThresholdMs))
ShortIntervalReplica == Observation(StaleID, "global-table-1",
    GlobalEvidence(LookbackMs - 1, TRUE, 2, StaleThresholdMs))
PartialReplica == Observation(StaleID, "global-table-1",
    GlobalEvidence(LookbackMs, FALSE, 2, StaleThresholdMs))
ProtectedReplica == Observation(StaleID, "global-table-1",
    GlobalEvidence(LookbackMs, TRUE, 1, StaleThresholdMs))
WrongKindReplica == Observation(StaleID, "global-table-1",
    StreamEvidence(LookbackMs, TRUE, TRUE, 0, StreamRetentionMs))
WrongIDReplica == Observation(StreamID, "global-table-1",
    GlobalEvidence(LookbackMs, TRUE, 2, StaleThresholdMs))
UnknownIDReplica == Observation("unknown-policy", "global-table-1",
    GlobalEvidence(LookbackMs, TRUE, 2, StaleThresholdMs))

GoodStream == Observation(StreamID, "stream-table-1",
    StreamEvidence(LookbackMs, TRUE, TRUE, 0, StreamRetentionMs))
BelowStream == Observation(StreamID, "stream-table-1",
    StreamEvidence(LookbackMs, TRUE, TRUE, 0, StreamRetentionMs - 1))
AboveStream == Observation(StreamID, "stream-table-1",
    StreamEvidence(LookbackMs, TRUE, TRUE, 0, StreamRetentionMs + 1))
MissingStream == Observation(StreamID, "stream-table-1",
    StreamEvidence(LookbackMs, TRUE, TRUE, 0, Missing))
NoIntervalStream == Observation(StreamID, "stream-table-1",
    StreamEvidence(Missing, TRUE, TRUE, 0, StreamRetentionMs))
ShortIntervalStream == Observation(StreamID, "stream-table-1",
    StreamEvidence(LookbackMs - 1, TRUE, TRUE, 0, StreamRetentionMs))
PartialStream == Observation(StreamID, "stream-table-1",
    StreamEvidence(LookbackMs, FALSE, TRUE, 0, StreamRetentionMs))
ActiveStream == Observation(StreamID, "stream-table-1",
    StreamEvidence(LookbackMs, TRUE, TRUE, 1, StreamRetentionMs))
DisabledStream == Observation(StreamID, "stream-table-1",
    StreamEvidence(LookbackMs, TRUE, FALSE, 0, StreamRetentionMs))
NegativeConsumers == Observation(StreamID, "stream-table-1",
    StreamEvidence(LookbackMs, TRUE, TRUE, -1, StreamRetentionMs))
NegativeAge == Observation(StreamID, "stream-table-1",
    StreamEvidence(LookbackMs, TRUE, TRUE, 0, -1))
WrongKindStream == Observation(StreamID, "stream-table-1",
    GlobalEvidence(LookbackMs, TRUE, 2, StaleThresholdMs))

GoodBatch == <<GoodReplica, GoodStream>>
DuplicateBatch == <<GoodReplica, GoodReplica, GoodStream, GoodStream>>
ConflictingDuplicateBatch == <<GoodReplica, AboveReplica>>
MixedAdverseBatch == <<GoodReplica, BelowReplica>>
Batches == {GoodBatch, DuplicateBatch, ConflictingDuplicateBatch,
    MixedAdverseBatch, <<GoodReplica>>, <<GoodStream>>, <<BelowReplica>>,
    <<BelowStream>>, <<MissingReplica>>, <<MissingStream>>, <<NoIntervalReplica>>,
    <<NoIntervalStream>>, <<ShortIntervalReplica>>, <<ShortIntervalStream>>,
    <<PartialReplica>>, <<PartialStream>>, <<ProtectedReplica>>, <<ActiveStream>>,
    <<DisabledStream>>, <<NegativeConsumers>>, <<NegativeAge>>,
    <<WrongKindReplica>>, <<WrongKindStream>>, <<WrongIDReplica>>, <<UnknownIDReplica>>}

RequiredMissing(o) ==
    IF o.evidence.kind = GlobalKind
    THEN o.evidence.interval_ms = Missing
         \/ o.evidence.replica_count = Missing \/ o.evidence.latency_ms = Missing
    ELSE o.evidence.interval_ms = Missing
         \/ o.evidence.stream_enabled = Missing
         \/ o.evidence.consumers = Missing \/ o.evidence.age_ms = Missing

Classify(o) ==
    IF IgnoreID /\ o.check_id \in {StaleID, StreamID} THEN Success
    ELSE IF o.check_id # StaleID /\ o.check_id # StreamID THEN Unknown
    ELSE IF o.check_id = StaleID /\ o.evidence.kind # GlobalKind THEN NotEligible
    ELSE IF o.check_id = StreamID /\ o.evidence.kind # StreamKind THEN NotEligible
    ELSE IF TrustMissing /\ RequiredMissing(o) THEN Success
    ELSE IF o.evidence.interval_ms = Missing THEN Unknown
    ELSE IF o.evidence.interval_ms < LookbackMs THEN Unknown
    ELSE IF ~o.evidence.scope_complete THEN Unknown
    ELSE IF o.check_id = StaleID /\ o.evidence.replica_count = Missing THEN Unknown
    ELSE IF o.check_id = StaleID /\ o.evidence.latency_ms = Missing THEN Unknown
    ELSE IF o.check_id = StaleID
         /\ (o.evidence.replica_count < 2 \/ o.evidence.latency_ms < 0) THEN Unknown
    ELSE IF o.check_id = StaleID
         /\ (IgnoreThreshold \/ o.evidence.latency_ms >= StaleThresholdMs) THEN Success
    ELSE IF o.check_id = StaleID THEN NotEligible
    ELSE IF o.evidence.stream_enabled = Missing
         \/ o.evidence.consumers = Missing \/ o.evidence.age_ms = Missing THEN Unknown
    ELSE IF o.evidence.consumers < 0 \/ o.evidence.age_ms < 0 THEN Unknown
    ELSE IF ~o.evidence.stream_enabled \/ o.evidence.consumers > 0 THEN NotEligible
    ELSE IF IgnoreThreshold \/ o.evidence.age_ms >= StreamRetentionMs THEN Success
    ELSE NotEligible

BatchOutcome(batch) ==
    IF \E i \in 1..Len(batch): Classify(batch[i]) = Unknown THEN Unknown
    ELSE IF \E i \in 1..Len(batch): Classify(batch[i]) = NotEligible THEN NotEligible
    ELSE Success

HasConflicts(batch) ==
    \E i, j \in 1..Len(batch):
        i < j
        /\ batch[i].check_id = batch[j].check_id
        /\ batch[i].subject = batch[j].subject
        /\ batch[i].evidence # batch[j].evidence

Recommendation(o) ==
    [policy_id |-> IF IgnoreID
                     THEN IF o.evidence.kind = GlobalKind THEN StreamID ELSE StaleID
                     ELSE o.check_id,
     subject |-> o.subject, evidence |-> o.evidence,
     unpriced_reason |-> "no_proven_billable_quantity"]

RecommendationWithoutDedup(o) == Recommendation(o)

RECURSIVE Build(_, _, _)
Build(batch, index, seen) ==
    IF index > Len(batch) THEN <<>>
    ELSE LET observation == batch[index]
             recommendation == Recommendation(observation)
             rest == Build(batch, index + 1,
                 IF recommendation \in seen THEN seen ELSE seen \cup {recommendation})
         IN IF Classify(observation) = Success
               /\ (IgnoreDuplicates \/ recommendation \notin seen)
            THEN <<recommendation>> \o rest
            ELSE rest

RECURSIVE BuildWithoutDedup(_, _)
BuildWithoutDedup(batch, index) ==
    IF index > Len(batch) THEN <<>>
    ELSE LET observation == batch[index]
             recommendation == RecommendationWithoutDedup(observation)
             rest == BuildWithoutDedup(batch, index + 1)
         IN IF Classify(observation) = Success
            THEN <<recommendation>> \o rest
            ELSE rest


Publish(batch) ==
    IF BatchOutcome(batch) # Success \/ HasConflicts(batch) THEN <<>>
    ELSE Build(batch, 1, {})

PublishWithoutDedup(batch) ==
    IF BatchOutcome(batch) # Success \/ HasConflicts(batch) THEN <<>>
    ELSE BuildWithoutDedup(batch, 1)



Init == /\ input = GoodBatch
        /\ result = Success
        /\ published = Publish(input)
        /\ calls = 1
Assess(batch) ==
    /\ calls < 3
    /\ batch \in Batches
    /\ input' = batch
    /\ result' = BatchOutcome(batch)
    /\ published' = Publish(batch)
    /\ calls' = calls + 1
Next == \E batch \in Batches: Assess(batch)
Spec == Init /\ [][Next]_vars

TypeOK == /\ input \in Batches
          /\ result \in Outcomes
          /\ published \in {Publish(batch) : batch \in Batches}
          /\ calls \in 1..3
OnlyVerifiedEvidence == \A i \in 1..Len(published):
    Classify([check_id |-> published[i].policy_id,
              subject |-> published[i].subject,
              evidence |-> published[i].evidence]) = Success
PublicationMatchesInput == published = Publish(input)
HygieneNeverPrices == \A i \in 1..Len(published):
    published[i].unpriced_reason = "no_proven_billable_quantity"
NoDuplicatePublication ==
    \A i, j \in 1..Len(published):
        (i < j) =>
          ~(published[i].policy_id = published[j].policy_id
            /\ published[i].subject = published[j].subject)
NoWrongID == \A i \in 1..Len(published):
    (published[i].policy_id = StaleID => published[i].evidence.kind = GlobalKind)
    /\ (published[i].policy_id = StreamID => published[i].evidence.kind = StreamKind)
FailureClearsPrior == result # Success => published = <<>>
RecoveryHasNoStaleOutput == result = BatchOutcome(input) /\ published = Publish(input)
MissingNeverSucceeds == \A o \in {MissingReplica, MissingStream}:
    RequiredMissing(o) => Classify(o) # Success
MissingObservationNeverPublished == \A i \in 1..Len(published):
    ~RequiredMissing([check_id |-> published[i].policy_id,
                      subject |-> published[i].subject,
                      evidence |-> published[i].evidence])
StaleReplicaWitness == Classify(GoodReplica) = Success
UnconsumedStreamWitness == Classify(GoodStream) = Success
ThresholdWitness == /\ Classify(BelowReplica) = NotEligible
                    /\ Classify(GoodReplica) = Success
                    /\ Classify(AboveReplica) = Success
                    /\ Classify(BelowStream) = NotEligible
                    /\ Classify(GoodStream) = Success
                    /\ Classify(AboveStream) = Success
AdverseWitness == /\ Classify(NoIntervalReplica) = Unknown
                  /\ Classify(ShortIntervalReplica) = Unknown
                  /\ Classify(PartialReplica) = Unknown
                  /\ Classify(ProtectedReplica) = Unknown
                  /\ Classify(NoIntervalStream) = Unknown
                  /\ Classify(ShortIntervalStream) = Unknown
                  /\ Classify(PartialStream) = Unknown
                  /\ Classify(ActiveStream) = NotEligible
                  /\ Classify(DisabledStream) = NotEligible
                  /\ Classify(NegativeConsumers) = Unknown
                  /\ Classify(NegativeAge) = Unknown
                  /\ Classify(WrongKindReplica) = NotEligible
                  /\ Classify(WrongKindStream) = NotEligible
DuplicateBatchWitness == Len(Publish(DuplicateBatch)) = 2
DuplicateSuppressionWitness == Len(PublishWithoutDedup(DuplicateBatch)) = 4
DuplicateConflictWitness == Publish(ConflictingDuplicateBatch) = <<>>
BatchAdverseWitness == /\ BatchOutcome(MixedAdverseBatch) = NotEligible
                     /\ Publish(MixedAdverseBatch) = <<>>
ActiveConsumerWitness == Classify(ActiveStream) = NotEligible
UnknownIDWitness == Classify(UnknownIDReplica) = Unknown
WrongIDWitness == Classify(WrongIDReplica) = NotEligible

====
