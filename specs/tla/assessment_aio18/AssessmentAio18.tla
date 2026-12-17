---- MODULE AssessmentAio18 ----
EXTENDS Naturals, FiniteSets, Sequences

UsageMeasured(n) == [kind |-> "measured", amount |-> n]
UsageUnknown == [kind |-> "unknown"]

Point0 == [ts |-> 0, usage |-> UsageMeasured(9)]
Point1 == [ts |-> 1, usage |-> UsageUnknown]
Point4First == [ts |-> 4, usage |-> UsageMeasured(5)]
Point4Second == [ts |-> 4, usage |-> UsageMeasured(3)]
Point5 == [ts |-> 5, usage |-> UsageMeasured(7)]

Source == <<Point5, Point4First, Point1, Point4Second, Point0>>
SourceIndices == 1..Len(Source)
SeriesUnit == "Bytes"
NoReply == [unit |-> "NoReply", observations |-> <<>>]

AcceptedWindow == [start |-> 1, end |-> 4]
AdverseWindow == [start |-> 6, end |-> 7]
BoundaryWindow == [start |-> 4, end |-> 4]

MaxObservations == 3
MaxSourcePoints == 5
MaxStage == 5

ValidWindow(w) ==
  /\ w.start \in 0..7
  /\ w.end \in 0..7
  /\ w.start <= w.end

InWindow(p, w) ==
  w.start <= p.ts /\ p.ts <= w.end

CandidateIndices(w) ==
  {i \in SourceIndices : InWindow(Source[i], w)}

KeyLe(i, j) ==
  Source[i].ts < Source[j].ts \/ (Source[i].ts = Source[j].ts /\ i <= j)

RECURSIVE SortIndices(_)
SortIndices(indices) ==
  IF indices = {}
  THEN <<>>
  ELSE LET i == CHOOSE k \in indices : (\A j \in indices : KeyLe(k, j))
       IN <<i>> \o SortIndices(indices \ {i})

RECURSIVE ProjectIndices(_)
ProjectIndices(indices) ==
  IF Len(indices) = 0
  THEN <<>>
  ELSE <<Source[Head(indices)]>> \o ProjectIndices(Tail(indices))

Result(w) ==
  [unit |-> SeriesUnit,
   observations |-> ProjectIndices(SortIndices(CandidateIndices(w)))]

VARIABLES stage, window, reply, previousReply

vars == <<stage, window, reply, previousReply>>

Init ==
  /\ stage = 0
  /\ window = AcceptedWindow
  /\ reply = NoReply
  /\ previousReply = NoReply

AcceptedFirst ==
  /\ stage = 0
  /\ window = AcceptedWindow
  /\ window' = AcceptedWindow
  /\ reply' = Result(window')
  /\ previousReply' = reply
  /\ stage' = 1

AcceptedRepeat ==
  /\ stage = 1
  /\ window = AcceptedWindow
  /\ window' = AcceptedWindow
  /\ reply' = Result(window')
  /\ previousReply' = reply
  /\ stage' = 2

AdverseAfterSuccess ==
  /\ stage = 2
  /\ window = AcceptedWindow
  /\ window' = AdverseWindow
  /\ reply' = Result(window')
  /\ previousReply' = reply
  /\ stage' = 3

BoundaryAttempt ==
  /\ stage = 3
  /\ window = AdverseWindow
  /\ window' = BoundaryWindow
  /\ reply' = Result(window')
  /\ previousReply' = reply
  /\ stage' = 4

Finish ==
  /\ stage = 4
  /\ stage' = 5
  /\ UNCHANGED <<window, reply, previousReply>>

Terminal ==
  /\ stage = 5
  /\ UNCHANGED vars

Next ==
  \/ AcceptedFirst
  \/ AcceptedRepeat
  \/ AdverseAfterSuccess
  \/ BoundaryAttempt
  \/ Finish
  \/ Terminal

Spec == Init /\ [][Next]_vars

UsageType(u) ==
  /\ u.kind \in {"measured", "unknown"}
  /\ IF u.kind = "measured"
     THEN DOMAIN u = {"kind", "amount"} /\ u.amount \in 0..99
     ELSE DOMAIN u = {"kind"}

ObservationType(o) ==
  /\ DOMAIN o = {"ts", "usage"}
  /\ o.ts \in 0..7
  /\ UsageType(o.usage)

IsObservationSeq(s) ==
  /\ DOMAIN s = 1..Len(s)
  /\ \A i \in DOMAIN s : ObservationType(s[i])

ResultType(r) ==
  /\ DOMAIN r = {"unit", "observations"}
  /\ r.unit = SeriesUnit
  /\ IsObservationSeq(r.observations)

PreviousReplyType ==
  \/ previousReply = NoReply
  \/ ResultType(previousReply)

ReplyType ==
  \/ reply = NoCommittedResult
  \/ ResultType(reply)

TypeCorrect ==
  /\ ValidWindow(window)
  /\ stage \in 0..MaxStage
  /\ ReplyType
  /\ PreviousReplyType

ExactProjection ==
  stage = 0 \/
  /\ Len(reply.observations) = Len(Result(window).observations)
  /\ reply.observations = Result(window).observations
  /\ reply.unit = SeriesUnit

BoundaryPresence ==
  stage = 0 \/
  /\ \A i \in SourceIndices :
       (Source[i].ts = window.start \/ Source[i].ts = window.end) =>
         \E j \in 1..Len(reply.observations) :
           reply.observations[j] = Source[i]

Rejection ==
  (stage # 0 /\ CandidateIndices(window) = {}) => reply.observations = <<>>

SourceUsagePreserved ==
  stage = 0 \/
  /\ \A i \in CandidateIndices(window) :
       \E j \in 1..Len(reply.observations) :
         /\ reply.observations[j] = Source[i]
         /\ reply.observations[j].usage = Source[i].usage

UnknownUsagePreserved ==
  stage = 0 \/
  /\ \A i \in CandidateIndices(window) :
       Source[i].usage.kind = "unknown" =>
         \E j \in 1..Len(reply.observations) :
           /\ reply.observations[j] = Source[i]
           /\ reply.observations[j].usage.kind = "unknown"

NoInventedObservations ==
  stage = 0 \/
  /\ \A j \in 1..Len(reply.observations) :
       \E i \in SourceIndices : reply.observations[j] = Source[i]

StableTieOrder ==
  stage = 0 \/
  /\ \A i, j \in 1..Len(reply.observations) :
       i < j /\ reply.observations[i].ts = reply.observations[j].ts =>
         SourceIndex(reply.observations[i]) < SourceIndex(reply.observations[j])

SourceIndex(point) ==
  CHOOSE i \in SourceIndices : Source[i] = point

RepeatStable ==
  (stage # 2) \/
  (reply = previousReply /\ reply = Result(AcceptedWindow))

NoStale ==
  /\ (stage = 3) =>
       /\ window = AdverseWindow
       /\ previousReply = Result(AcceptedWindow)
       /\ reply = Result(window)
       /\ reply.observations = <<>>
       /\ reply # previousReply

StageRefinement ==
  \/ /\ stage = 0
     /\ window = AcceptedWindow
     /\ reply = NoReply
     /\ previousReply = NoReply
  \/ /\ stage = 1
     /\ window = AcceptedWindow
     /\ previousReply = NoReply
  \/ /\ stage = 2
     /\ window = AcceptedWindow
     /\ previousReply = Result(AcceptedWindow)
  \/ /\ stage = 3
     /\ window = AdverseWindow
     /\ previousReply = Result(AcceptedWindow)
  \/ /\ stage = 4
     /\ window = BoundaryWindow
     /\ previousReply = Result(AdverseWindow)
  \/ /\ stage = 5
     /\ window = BoundaryWindow
     /\ previousReply = Result(BoundaryWindow)

ResourceBounded ==
  /\ Len(reply.observations) <= MaxObservations
  /\ Len(previousReply.observations) <= MaxObservations
  /\ Len(Source) <= MaxSourcePoints
  /\ stage <= MaxStage

Safety ==
  /\ TypeCorrect
  /\ ExactProjection
  /\ BoundaryPresence
  /\ Rejection
  /\ SourceUsagePreserved
  /\ UnknownUsagePreserved
  /\ NoInventedObservations
  /\ StableTieOrder
  /\ RepeatStable
  /\ NoStale
  /\ StageRefinement
  /\ ResourceBounded

HappyWitness ==
  /\ stage = 2
  /\ window = AcceptedWindow
  /\ reply.observations = <<Point1, Point4First, Point4Second>>
  /\ previousReply = Result(AcceptedWindow)

FailureWitness ==
  /\ stage = 3
  /\ window = AdverseWindow
  /\ reply = Result(AdverseWindow)
  /\ reply.observations = <<>>
  /\ previousReply = Result(AcceptedWindow)

EdgeWitness ==
  /\ stage = 4
  /\ window = BoundaryWindow
  /\ reply.observations = <<Point4First, Point4Second>>
  /\ previousReply = Result(AdverseWindow)

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness

====
