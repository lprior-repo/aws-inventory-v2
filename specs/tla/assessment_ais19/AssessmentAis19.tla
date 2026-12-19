---- MODULE AssessmentAis19 ----
EXTENDS Naturals, Integers, FiniteSets, Sequences

CONSTANTS Sweeps, Authorities, SweepSequences, NoAuthority
VARIABLES history, seen, replayed, hasCompleted, lastSequence,
          priorCount, priorAuthority, lastObservation, lastAuthority,
          count, authority, retired
vars == <<history, seen, replayed, hasCompleted, lastSequence,
          priorCount, priorAuthority, lastObservation, lastAuthority,
          count, authority, retired>>
Present == "Present"
Missing == "Missing"
Failed == "Failed"
Incomplete == "Incomplete"
NonComparable == "NonComparable"
Observations == {Present, Missing, Failed, Incomplete, NonComparable}
Init ==
  /\ history = <<>>
  /\ seen = {}
  /\ replayed = {}
  /\ hasCompleted = FALSE
  /\ lastSequence = 0
  /\ priorCount = 0
  /\ priorAuthority = NoAuthority
  /\ lastObservation = Failed
  /\ lastAuthority = NoAuthority
  /\ count = 0
  /\ authority = NoAuthority
  /\ retired = FALSE

Complete(sweep, nextAuthority, sequence, observation) ==
  /\ sweep \in Sweeps
  /\ nextAuthority \in Authorities
  /\ sequence \in SweepSequences
  /\ sequence > lastSequence
  /\ observation \in Observations
  /\ sweep \notin seen
  /\ Len(history) < Cardinality(Sweeps)
  /\ LET accepted == observation \in {Present, Missing}
         recordAuthority == IF accepted THEN nextAuthority ELSE authority
         comparable == (authority = NoAuthority) \/ (authority = nextAuthority)
         nextCount == IF ~accepted THEN count
                      ELSE IF observation = Present THEN 0
                      ELSE IF ~comparable THEN 1
                      ELSE IF count < 2 THEN count + 1 ELSE 2
         nextAuthorityValue == IF accepted THEN nextAuthority ELSE authority
     IN /\ history' = Append(history, [sweep |-> sweep,
                                     sequence |-> sequence,
                                     authority |-> recordAuthority,
                                     observation |-> observation])
        /\ seen' = seen \cup {sweep}
        /\ replayed' = replayed
        /\ hasCompleted' = TRUE
        /\ lastSequence' = sequence
        /\ priorCount' = count
        /\ priorAuthority' = authority
        /\ lastObservation' = observation
        /\ lastAuthority' = recordAuthority
        /\ count' = nextCount
        /\ authority' = nextAuthorityValue
        /\ retired' = (nextCount = 2)

Replay(sweep, sequence) ==
  /\ sweep \in Sweeps
  /\ sequence \in SweepSequences
  /\ (sweep \in seen \/ sequence <= lastSequence)
  /\ <<sweep, sequence>> \notin replayed
  /\ replayed' = replayed \cup {<<sweep, sequence>>}
  /\ UNCHANGED <<history, seen, hasCompleted, lastSequence,
                 priorCount, priorAuthority, lastObservation, lastAuthority,
                 count, authority, retired>>

Next ==
  \/ \E sweep \in Sweeps, nextAuthority \in Authorities,
        sequence \in SweepSequences, observation \in Observations :
          Complete(sweep, nextAuthority, sequence, observation)
  \/ \E sweep \in Sweeps, sequence \in SweepSequences : Replay(sweep, sequence)
  \/ ((Len(history) = Cardinality(Sweeps)
       \/ ~\E sequence \in SweepSequences : sequence > lastSequence)
      /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars
HistorySweeps(events) == {events[i].sweep : i \in 1..Len(events)}
TypeOK ==
  /\ history \in Seq([sweep: Sweeps, sequence: SweepSequences,
                       authority: Authorities \cup {NoAuthority},
                       observation: Observations])
  /\ \A i, j \in 1..Len(history) : i # j => history[i].sweep # history[j].sweep
  /\ \A i, j \in 1..Len(history) : i < j => history[i].sequence < history[j].sequence
  /\ Len(history) <= Cardinality(Sweeps)
  /\ seen \subseteq Sweeps
  /\ seen = HistorySweeps(history)
  /\ Len(history) = Cardinality(seen)
  /\ replayed \subseteq (Sweeps \X SweepSequences)
  /\ hasCompleted = (Len(history) > 0)
  /\ lastSequence = IF Len(history) = 0 THEN 0 ELSE history[Len(history)].sequence
  /\ lastObservation = IF Len(history) = 0 THEN Failed ELSE history[Len(history)].observation
  /\ lastAuthority = IF Len(history) = 0 THEN NoAuthority ELSE history[Len(history)].authority
  /\ lastSequence \in {0} \cup SweepSequences
  /\ priorCount \in 0..2
  /\ priorAuthority \in Authorities \cup {NoAuthority}
  /\ lastObservation \in Observations
  /\ lastAuthority \in Authorities \cup {NoAuthority}
  /\ count \in 0..2
  /\ authority \in Authorities \cup {NoAuthority}
  /\ retired \in BOOLEAN

TransitionCorrect ==
  /\ IF hasCompleted
     THEN LET accepted == lastObservation \in {Present, Missing} IN
            /\ count = IF ~accepted THEN priorCount
                       ELSE IF lastObservation = Present THEN 0
                       ELSE IF (priorAuthority = NoAuthority) \/ (priorAuthority = lastAuthority)
                            THEN IF priorCount < 2 THEN priorCount + 1 ELSE 2
                            ELSE 1
            /\ authority = lastAuthority
     ELSE /\ count = 0
          /\ authority = NoAuthority
NoFailedAging ==
  /\ TransitionCorrect
  /\ retired = (count = 2)
  /\ (hasCompleted /\ lastObservation \notin {Present, Missing}
      => count = priorCount /\ authority = priorAuthority)
RECURSIVE Fold(_, _)
Fold(events, length) ==
  IF length = 0
  THEN [count |-> 0, authority |-> NoAuthority]
  ELSE LET previous == Fold(events, length - 1)
           event == events[length]
           accepted == event.observation \in {Present, Missing}
       IN [count |-> IF ~accepted THEN previous.count
                     ELSE IF event.observation = Present THEN 0
                     ELSE IF previous.authority = NoAuthority
                             \/ previous.authority # event.authority
                          THEN 1
                          ELSE IF previous.count < 2 THEN previous.count + 1 ELSE 2,
           authority |-> IF accepted THEN event.authority ELSE previous.authority]

HistoryResult == Fold(history, Len(history))
PriorHistoryResult ==
  IF Len(history) = 0 THEN Fold(<<>>, 0) ELSE Fold(history, Len(history) - 1)
PriorMatchesHistory ==
  /\ IF hasCompleted THEN
       /\ priorCount = PriorHistoryResult.count
       /\ priorAuthority = PriorHistoryResult.authority
     ELSE
       /\ priorCount = 0
       /\ priorAuthority = NoAuthority
  /\ count = HistoryResult.count
  /\ authority = HistoryResult.authority
  /\ lastSequence = IF hasCompleted THEN history[Len(history)].sequence ELSE 0
  /\ lastObservation = IF hasCompleted THEN history[Len(history)].observation ELSE Failed
  /\ lastAuthority = IF hasCompleted THEN history[Len(history)].authority ELSE NoAuthority
RetirementThreshold == retired = (count = 2)
ReachedHappy == retired /\ count = 2 /\ Len(history) = 2
  /\ history[1].observation = Missing /\ history[2].observation = Missing
  /\ history[1].authority = history[2].authority
ReachedSequenceGap == Len(history) = 2 /\ count = 2 /\ retired
  /\ history[1].observation = Missing /\ history[2].observation = Missing
  /\ history[1].sequence < history[2].sequence
  /\ history[2].sequence = history[1].sequence + 2
ReachedFailure == Len(history) = 2 /\ count = 1
  /\ history[1].observation = Missing /\ history[2].observation = Failed
  /\ history[1].authority = history[2].authority
ReachedFailureRecovery == Len(history) = 3 /\ count = 2 /\ retired
  /\ history[1].observation = Missing /\ history[2].observation = Failed
  /\ history[3].observation = Missing
  /\ history[1].authority = history[3].authority
  /\ history[1].sequence < history[2].sequence
  /\ history[2].sequence < history[3].sequence
ReachedOpenPredecessor == Len(history) = 2 /\ count = 1 /\ ~retired
  /\ history[1].observation = Incomplete /\ history[2].observation = Missing
  /\ history[1].sequence < history[2].sequence
  /\ history[2].sequence = history[1].sequence + 1
ReachedSelectedRecovery == Len(history) = 3 /\ count = 2 /\ retired
  /\ history[1].observation = Missing /\ history[2].observation = Incomplete
  /\ history[3].observation = Missing
  /\ history[1].authority = history[3].authority
  /\ history[1].sequence < history[2].sequence
  /\ history[2].sequence < history[3].sequence
ReachedEdge == Len(history) = 3 /\ count = 1 /\ ~retired
  /\ history[1].observation = Missing /\ history[2].observation = Present
  /\ history[3].observation = Missing
  /\ history[1].authority = history[3].authority
  /\ history[1].sequence < history[2].sequence
  /\ history[2].sequence < history[3].sequence
ReachedRecovery == Len(history) = 2 /\ count = 0 /\ ~retired
  /\ history[1].observation = Missing /\ history[2].observation = Present
  /\ history[1].authority = history[2].authority
  /\ history[1].sequence < history[2].sequence
ReachedNonComparable == Len(history) = 3 /\ count = 2 /\ retired
  /\ history[1].observation = Missing /\ history[2].observation = Missing
  /\ history[3].observation = Missing
  /\ history[1].authority # history[2].authority
  /\ history[2].authority = history[3].authority
ReachedReplay == Len(history) = 1 /\ count = 1 /\ replayed # {}
  /\ history[1].observation = Missing /\ history[1].sequence = 1
  /\ \E pair \in replayed :
       pair[1] = history[1].sweep /\ pair[2] = history[1].sequence
ReachedNonComparableEvidence == Len(history) = 3 /\ retired /\ count = 2
  /\ history[1].observation = Missing
  /\ history[2].observation = NonComparable
  /\ history[3].observation = Missing
  /\ history[1].authority = history[3].authority
  /\ history[1].sequence < history[2].sequence
  /\ history[2].sequence < history[3].sequence
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedFailureRecovery == ~ReachedFailureRecovery
NotReachedSelectedRecovery == ~ReachedSelectedRecovery
NotReachedOpenPredecessor == ~ReachedOpenPredecessor
NotReachedSequenceGap == ~ReachedSequenceGap
NotReachedEdge == ~ReachedEdge
NotReachedRecovery == ~ReachedRecovery
NotReachedNonComparable == ~ReachedNonComparable
NotReachedReplay == ~ReachedReplay
NotReachedNonComparableEvidence == ~ReachedNonComparableEvidence

====
