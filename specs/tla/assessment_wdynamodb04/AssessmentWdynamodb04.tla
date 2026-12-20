---- MODULE AssessmentWdynamodb04 ----
EXTENDS Naturals, Sequences

CONSTANTS StaleID, StreamID, GoodReplica, GoodStream, Missing, Partial,
          Active, WrongKind, Success, Unknown, NoMatch, Clean, Evidence, IDs,
          Outcomes, TrustMissing, IgnoreID

VARIABLES input, result, published, calls
vars == <<input, result, published, calls>>

EvidenceOf(x) == IF Len(x) = 2 THEN x[2] ELSE Missing

Classify(id, ev) ==
  IF TrustMissing /\ ev = Missing THEN Success
  ELSE IF IgnoreID /\ ev \in {GoodReplica, GoodStream} THEN Success
  ELSE IF id = StaleID /\ ev = GoodReplica THEN Success
  ELSE IF id = StaleID /\ ev \in {GoodStream, WrongKind} THEN NoMatch
  ELSE IF id = StaleID /\ ev = Active THEN Clean
  ELSE IF id = StreamID /\ ev = GoodStream THEN Success
  ELSE IF id = StreamID /\ ev \in {GoodReplica, WrongKind} THEN NoMatch
  ELSE IF id = StreamID /\ ev = Active THEN Clean
  ELSE Unknown

Init == /\ input = <<StaleID, GoodReplica>>
        /\ result = Success
        /\ published = <<StaleID, "evidence", "unpriced-hygiene">>
        /\ calls = 1

Assess(id, ev) ==
  /\ calls < 2
  /\ id \in IDs
  /\ ev \in Evidence
  /\ input' = <<id, ev>>
  /\ result' = Classify(id, ev)
  /\ published' = IF Classify(id, ev) = Success
                     THEN <<id, "evidence", "unpriced-hygiene">>
                     ELSE <<>>
  /\ calls' = calls + 1

Next == \E id \in IDs: \E ev \in Evidence: Assess(id, ev)
Spec == Init /\ [][Next]_vars

TypeOK == /\ input \in {<<StaleID, GoodReplica>>, <<StaleID, GoodStream>>,
                         <<StaleID, Missing>>, <<StaleID, Partial>>,
                         <<StaleID, Active>>, <<StaleID, WrongKind>>,
                         <<StreamID, GoodReplica>>, <<StreamID, GoodStream>>,
                         <<StreamID, Missing>>, <<StreamID, Partial>>,
                         <<StreamID, Active>>, <<StreamID, WrongKind>>}
         /\ result \in Outcomes
         /\ published \in {<<>>, <<StaleID, "evidence", "unpriced-hygiene">>,
                                      <<StreamID, "evidence", "unpriced-hygiene">>}
         /\ calls \in 1..2

OnlyVerifiedEvidence == result = Success => EvidenceOf(input) \in {GoodReplica, GoodStream}
NoUnverifiedPublication == published # <<>> => result = Success
HygieneNeverPrices == published # <<>> => published[3] = "unpriced-hygiene"
FailureClearsPrior == EvidenceOf(input) \in {Missing, Partial, Active, WrongKind} => published = <<>>
RecoveryHasNoStaleOutput == calls > 1 /\ EvidenceOf(input) \in {GoodReplica, GoodStream} => result = Success
NoWrongID == result = Success => (input[1] = StaleID => EvidenceOf(input) = GoodReplica)
                                      /\ (input[1] = StreamID => EvidenceOf(input) = GoodStream)
MissingNeverSucceeds == EvidenceOf(input) = Missing => result # Success

StaleReplicaWitness == Classify(StaleID, GoodReplica) = Success
UnconsumedStreamWitness == Classify(StreamID, GoodStream) = Success
MissingAndDependencyWitness == Classify(StaleID, Missing) = Unknown
                              /\ Classify(StreamID, Partial) = Unknown
ActiveConsumerWitness == Classify(StreamID, Active) = Clean
WrongKindWitness == Classify(StaleID, WrongKind) = NoMatch

====
