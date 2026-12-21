---- MODULE AssessmentWdynamodb04 ----
EXTENDS Naturals, Sequences

CONSTANTS StaleID, StreamID, GoodReplica, GoodStream, Missing, NoInterval, Partial,
          Active, WrongKind, Success, Unknown, NotEligible, Evidence, IDs,
          Outcomes, TrustMissing, IgnoreID

\* Refinement boundary: caller-supplied DescribeTable/CloudWatch or
\* DescribeStream/CloudWatch observations are matched to the current finding
\* by resource kind, stable policy rule, and aws/dynamodb source before the
\* classifier runs. Published hygiene recommendations contain the finding's
\* identity/evidence and an explicit unpriced reason; they are never savings.
\* The batch consumer emits no result for unknown, active, unbound, or ambiguous
\* inputs, and each accepted subject/check pair occurs at most once. `input` is
\* the current report publication boundary; `published` is reset on every call.

VARIABLES input, result, published, calls
vars == <<input, result, published, calls>>

EvidenceOf(x) == IF Len(x) = 2 THEN x[2] ELSE Missing

Classify(id, ev) ==
  IF ev = NoInterval THEN Unknown
  ELSE IF TrustMissing /\ ev = Missing THEN Success
  ELSE IF IgnoreID /\ ev \in {GoodReplica, GoodStream} THEN Success
  ELSE IF id = StaleID /\ ev = GoodReplica THEN Success
  ELSE IF id = StaleID /\ ev \in {GoodStream, WrongKind, Active} THEN NotEligible
  ELSE IF id = StreamID /\ ev = GoodStream THEN Success
  ELSE IF id = StreamID /\ ev \in {GoodReplica, WrongKind, Active} THEN NotEligible
  ELSE Unknown

Init == /\ input = <<StaleID, GoodReplica>>
        /\ result = Success
        /\ published = <<StaleID, GoodReplica, "unpriced-hygiene">>
        /\ calls = 1

Assess(id, ev) ==
  /\ calls < 3
  /\ id \in IDs
  /\ ev \in Evidence
  /\ input' = <<id, ev>>
  /\ result' = Classify(id, ev)
  /\ published' = IF Classify(id, ev) = Success
                     THEN <<id, ev, "unpriced-hygiene">>
                     ELSE <<>>
  /\ calls' = calls + 1

Next == \E id \in IDs: \E ev \in Evidence: Assess(id, ev)
Spec == Init /\ [][Next]_vars

TypeOK == /\ input \in {<<StaleID, GoodReplica>>, <<StaleID, GoodStream>>,
                         <<StaleID, Missing>>, <<StaleID, NoInterval>>, <<StaleID, Partial>>,
                         <<StaleID, Active>>, <<StaleID, WrongKind>>,
                         <<StreamID, GoodReplica>>, <<StreamID, GoodStream>>,
                         <<StreamID, Missing>>, <<StreamID, NoInterval>>, <<StreamID, Partial>>,
                         <<StreamID, Active>>, <<StreamID, WrongKind>>}
         /\ result \in Outcomes
         /\ (published = <<>>
             \/ published \in {<<id, ev, "unpriced-hygiene">> : id \in IDs, ev \in Evidence})
         /\ calls \in 1..3

OnlyVerifiedEvidence == result = Success => EvidenceOf(input) \in {GoodReplica, GoodStream}
NoUnverifiedPublication == published # <<>> => result = Success
PublicationMatchesInput == published # <<>> => published = <<input[1], EvidenceOf(input), "unpriced-hygiene">>
HygieneNeverPrices == published # <<>> => published[3] = "unpriced-hygiene"
FailureClearsPrior == EvidenceOf(input) \in {Missing, NoInterval, Partial, Active, WrongKind} => published = <<>>
RecoveryHasNoStaleOutput ==
    calls > 1
    /\ ((input[1] = StaleID /\ EvidenceOf(input) = GoodReplica)
        \/ (input[1] = StreamID /\ EvidenceOf(input) = GoodStream))
    => result = Success
NoWrongID == result = Success => ((input[1] = StaleID => EvidenceOf(input) = GoodReplica)
                                 /\ (input[1] = StreamID => EvidenceOf(input) = GoodStream))
MissingNeverSucceeds == EvidenceOf(input) = Missing => result # Success

StaleReplicaWitness == Classify(StaleID, GoodReplica) = Success
UnconsumedStreamWitness == Classify(StreamID, GoodStream) = Success
MissingAndDependencyWitness == Classify(StaleID, Missing) = Unknown
                              /\ Classify(StaleID, NoInterval) = Unknown
                              /\ Classify(StreamID, Missing) = Unknown
                              /\ Classify(StreamID, NoInterval) = Unknown
                              /\ Classify(StreamID, Partial) = Unknown
ActiveConsumerWitness == Classify(StreamID, Active) = NotEligible
WrongKindWitness == Classify(StaleID, WrongKind) = NotEligible

====
