---- MODULE AssessmentAio15 ----
EXTENDS Naturals, Sequences, FiniteSets

DateTags == {"present", "missing", "unrepresentable"}
DatedTags == {"present"}
Ids == 1..3
Positions == 1..8
Kinds == {"health", "lifecycle", "expiry"}
Targets == 0..4
Day == 0..3
Ticks == 0..2
MaxEntries == 8

DateVal == [tag : DateTags, day : Day]
DatedDate == [tag : DatedTags, day : Day]
EntrySet ==
    [ts : DateVal, sid : Ids, kind : Kinds, target : Targets, pos : Positions,
     hasInstant : BOOLEAN, tick : Ticks, hasEnd : BOOLEAN, endTick : Ticks]
DatedEntrySet ==
    [ts : DatedDate, sid : Ids, kind : Kinds, target : Targets, pos : Positions,
     hasInstant : BOOLEAN, tick : Ticks, hasEnd : BOOLEAN, endTick : Ticks]

DatedAt(d) == [tag |-> "present", day |-> d]
MissingDate == [tag |-> "missing", day |-> 0]
UnrepresentableDate == [tag |-> "unrepresentable", day |-> 0]
Entry(ts, sid, kind, target, pos, hasInstant, tick, hasEnd, endTick) ==
    [ts |-> ts, sid |-> sid, kind |-> kind, target |-> target, pos |-> pos,
     hasInstant |-> hasInstant, tick |-> tick,
     hasEnd |-> hasEnd, endTick |-> endTick]

BoundedSeq(seq, S, n) ==
    /\ Len(seq) <= n
    /\ \A i \in 1..Len(seq): seq[i] \in S

AcceptedInput ==
    << Entry(DatedAt(2), 1, "health", 0, 1, TRUE, 0, FALSE, 0),
       Entry(DatedAt(1), 2, "expiry", 4, 2, TRUE, 1, FALSE, 0),
       Entry(DatedAt(0), 2, "health", 0, 3, TRUE, 2, FALSE, 0),
       Entry(DatedAt(1), 3, "health", 0, 4, TRUE, 0, TRUE, 2),
       Entry(DatedAt(1), 3, "health", 0, 5, TRUE, 1, TRUE, 1),
       Entry(DatedAt(1), 3, "lifecycle", 1, 6, FALSE, 0, FALSE, 0),
       Entry(MissingDate, 1, "expiry", 4, 7, FALSE, 0, FALSE, 0),
       Entry(UnrepresentableDate, 3, "expiry", 4, 8, TRUE, 0, FALSE, 0) >>

RejectedInput ==
    << Entry(MissingDate, 1, "expiry", 4, 1, FALSE, 0, FALSE, 0),
       Entry(UnrepresentableDate, 3, "expiry", 4, 2, TRUE, 0, FALSE, 0) >>

BoundaryInput ==
    << Entry(DatedAt(1), 2, "health", 0, 1, TRUE, 1, TRUE, 2),
       Entry(DatedAt(1), 2, "health", 0, 2, TRUE, 1, TRUE, 0),
       Entry(DatedAt(1), 2, "health", 0, 3, TRUE, 1, TRUE, 1),
       Entry(DatedAt(1), 1, "health", 0, 4, TRUE, 1, TRUE, 0),
       Entry(DatedAt(1), 2, "expiry", 4, 5, TRUE, 1, FALSE, 0) >>

AcceptedOut ==
    << Entry(DatedAt(0), 2, "health", 0, 3, TRUE, 2, FALSE, 0),
       Entry(DatedAt(1), 3, "lifecycle", 1, 6, FALSE, 0, FALSE, 0),
       Entry(DatedAt(1), 3, "health", 0, 4, TRUE, 0, TRUE, 2),
       Entry(DatedAt(1), 2, "expiry", 4, 2, TRUE, 1, FALSE, 0),
       Entry(DatedAt(1), 3, "health", 0, 5, TRUE, 1, TRUE, 1),
       Entry(DatedAt(2), 1, "health", 0, 1, TRUE, 0, FALSE, 0) >>

RejectedOut == <<>>
RejectedExcluded == RejectedInput

BoundaryOutput ==
    << Entry(DatedAt(1), 1, "health", 0, 4, TRUE, 1, TRUE, 0),
       Entry(DatedAt(1), 2, "health", 0, 1, TRUE, 1, TRUE, 2),
       Entry(DatedAt(1), 2, "health", 0, 2, TRUE, 1, TRUE, 0),
       Entry(DatedAt(1), 2, "health", 0, 3, TRUE, 1, TRUE, 1),
       Entry(DatedAt(1), 2, "expiry", 4, 5, TRUE, 1, FALSE, 0) >>

IsDated(e) == e.ts.tag = "present"
DayOf(e) == e.ts.day

OptionPrecedes(hasLeft, valueLeft, hasRight, valueRight) ==
    \/ (~hasLeft /\ hasRight)
    \/ (hasLeft /\ hasRight /\ valueLeft < valueRight)

SameOption(hasLeft, valueLeft, hasRight, valueRight) ==
    /\ hasLeft = hasRight
    /\ (~hasLeft \/ valueLeft = valueRight)


OrderPrecedes(e1, e2) ==
    \/ DayOf(e1) < DayOf(e2)
    \/ (DayOf(e1) = DayOf(e2)
        /\ (OptionPrecedes(e1.hasInstant, e1.tick, e2.hasInstant, e2.tick)
            \/ (SameOption(e1.hasInstant, e1.tick, e2.hasInstant, e2.tick)
                /\ e1.sid < e2.sid)))

SameOrderKey(e1, e2) ==
    /\ DayOf(e1) = DayOf(e2)
    /\ SameOption(e1.hasInstant, e1.tick, e2.hasInstant, e2.tick)
    /\ e1.sid = e2.sid

RECURSIVE DatedOnly(_), UndatedOnly(_), Insert(_, _), Sort(_)

DatedOnly(seq) ==
    IF seq = <<>>
    THEN <<>>
    ELSE IF IsDated(Head(seq))
         THEN <<Head(seq)>> \o DatedOnly(Tail(seq))
         ELSE DatedOnly(Tail(seq))

UndatedOnly(seq) ==
    IF seq = <<>>
    THEN <<>>
    ELSE IF IsDated(Head(seq))
         THEN UndatedOnly(Tail(seq))
         ELSE <<Head(seq)>> \o UndatedOnly(Tail(seq))

Insert(e, seq) ==
    IF seq = <<>>
    THEN <<e>>
    ELSE IF OrderPrecedes(e, Head(seq)) \/ SameOrderKey(e, Head(seq))
         THEN <<e>> \o seq
         ELSE <<Head(seq)>> \o Insert(e, Tail(seq))

Sort(seq) ==
    IF seq = <<>>
    THEN <<>>
    ELSE Insert(Head(seq), Sort(Tail(seq)))

ProductionBuild(seq) == Sort(DatedOnly(seq))

VARIABLES phase, inp, fresh, published, excluded, archive
vars == <<phase, inp, fresh, published, excluded, archive>>
Phases == {"ready", "accepted", "repeated", "rejected", "edge", "done"}

Init ==
    /\ phase = "ready"
    /\ inp = <<>>
    /\ fresh = <<>>
    /\ published = <<>>
    /\ excluded = <<>>
    /\ archive = <<>>

AcceptFirst ==
    /\ phase = "ready"
    /\ inp' = AcceptedInput
    /\ fresh' = ProductionBuild(inp')
    /\ published' = fresh'
    /\ excluded' = UndatedOnly(inp')
    /\ archive' = fresh'
    /\ phase' = "accepted"

AcceptRepeat ==
    /\ phase = "accepted"
    /\ inp' = AcceptedInput
    /\ fresh' = ProductionBuild(inp')
    /\ published' = fresh'
    /\ excluded' = UndatedOnly(inp')
    /\ archive' = archive
    /\ phase' = "repeated"

RejectImmediately ==
    /\ phase = "repeated"
    /\ inp' = RejectedInput
    /\ fresh' = ProductionBuild(inp')
    /\ published' = fresh'
    /\ excluded' = UndatedOnly(inp')
    /\ archive' = archive
    /\ phase' = "rejected"

Boundary ==
    /\ phase = "rejected"
    /\ inp' = BoundaryInput
    /\ fresh' = ProductionBuild(inp')
    /\ published' = fresh'
    /\ excluded' = UndatedOnly(inp')
    /\ archive' = archive
    /\ phase' = "edge"

Done ==
    /\ phase = "edge"
    /\ UNCHANGED <<inp, fresh, published, excluded, archive>>
    /\ phase' = "done"

Stutter ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next ==
    \/ AcceptFirst
    \/ AcceptRepeat
    \/ RejectImmediately
    \/ Boundary
    \/ Done
    \/ Stutter

Spec == Init /\ [][Next]_vars
WorkflowSpec ==
    /\ Spec
    /\ WF_vars(AcceptFirst)
    /\ WF_vars(AcceptRepeat)
    /\ WF_vars(RejectImmediately)
    /\ WF_vars(Boundary)
    /\ WF_vars(Done)

TypeOK ==
    /\ phase \in Phases
    /\ BoundedSeq(inp, EntrySet, MaxEntries)
    /\ BoundedSeq(excluded, EntrySet, MaxEntries)
    /\ BoundedSeq(fresh, DatedEntrySet, MaxEntries)
    /\ BoundedSeq(published, DatedEntrySet, MaxEntries)
    /\ BoundedSeq(archive, DatedEntrySet, MaxEntries)

OutputKeysOrdered(seq) ==
    \A i, j \in 1..Len(seq):
        i < j => (OrderPrecedes(seq[i], seq[j]) \/ SameOrderKey(seq[i], seq[j]))

StableIdentity(seq) ==
    \A i, j \in 1..Len(seq):
        (i < j /\ SameOrderKey(seq[i], seq[j])) => seq[i].pos < seq[j].pos

ChronologicalOutput == OutputKeysOrdered(published)
StableIdentityOutput == StableIdentity(published)
OccurrenceCount(seq, entry) ==
    Cardinality({i \in 1..Len(seq) : seq[i] = entry})

PreservesDatedEntries ==
    \A entry \in EntrySet:
        OccurrenceCount(fresh, entry) = OccurrenceCount(DatedOnly(inp), entry)

BoundaryContract == (phase = "edge" => published = BoundaryOutput)

NoSyntheticDates ==
    \A i \in 1..Len(published):
        \E j \in 1..Len(inp): published[i] = inp[j]

FreshFromInput ==
    \A i \in 1..Len(fresh):
        \E j \in 1..Len(inp): fresh[i] = inp[j]

FreshIsProductionBuild == fresh = ProductionBuild(inp)
ExcludedAreUndated == excluded = UndatedOnly(inp)
PublicationsFresh == published = fresh
NoUnverifiedPublication ==
    \A i \in 1..Len(published): IsDated(published[i])
NoPartialPublication ==
    \A i \in 1..Len(published):
        \A j \in 1..Len(excluded): published[i] # excluded[j]

Retention ==
    /\ (phase = "ready" => archive = <<>>)
    /\ (phase \in {"accepted", "repeated", "rejected", "edge", "done"} =>
        archive = AcceptedOut)

Rejection ==
    phase = "rejected" =>
        /\ inp = RejectedInput
        /\ fresh = RejectedOut
        /\ published = RejectedOut
        /\ excluded = RejectedExcluded
        /\ archive = AcceptedOut

NoStaleResult ==
    /\ (phase = "rejected" =>
        published = RejectedOut /\ fresh = RejectedOut /\ published # archive)
    /\ (phase \in {"accepted", "repeated"} => published = archive /\ published = fresh)
    /\ (phase \in {"edge", "done"} => published = fresh)
    /\ (phase = "ready" => published = <<>> /\ fresh = <<>>)

ResourceBounds ==
    /\ Len(inp) <= MaxEntries
    /\ Len(fresh) <= MaxEntries
    /\ Len(published) <= MaxEntries
    /\ Len(excluded) <= MaxEntries
    /\ Len(archive) <= MaxEntries
    /\ Len(fresh) + Len(excluded) = Len(inp)

InputPerPhase ==
    /\ (phase = "ready" => inp = <<>>)
    /\ (phase \in {"accepted", "repeated"} => inp = AcceptedInput)
    /\ (phase = "rejected" => inp = RejectedInput)
    /\ (phase \in {"edge", "done"} => inp = BoundaryInput)

ReadyWitness ==
    /\ inp = <<>>
    /\ fresh = <<>>
    /\ published = <<>>
    /\ excluded = <<>>
    /\ archive = <<>>

HappyWitness ==
    /\ inp = AcceptedInput
    /\ fresh = AcceptedOut
    /\ published = AcceptedOut
    /\ excluded = <<Entry(MissingDate, 1, "expiry", 4, 7, FALSE, 0, FALSE, 0),
                   Entry(UnrepresentableDate, 3, "expiry", 4, 8, TRUE, 0, FALSE, 0)>>
    /\ archive = AcceptedOut

RejectedWitness ==
    /\ inp = RejectedInput
    /\ fresh = RejectedOut
    /\ published = RejectedOut
    /\ excluded = RejectedExcluded
    /\ archive = AcceptedOut

BoundaryWitness ==
    /\ inp = BoundaryInput
    /\ fresh = BoundaryOutput
    /\ published = BoundaryOutput
    /\ excluded = <<>>
    /\ archive = AcceptedOut

WitnessProtocol ==
    /\ (phase = "ready" => ReadyWitness)
    /\ (phase \in {"accepted", "repeated"} => HappyWitness)
    /\ (phase = "rejected" => RejectedWitness)
    /\ (phase \in {"edge", "done"} => BoundaryWitness)

HappyReachability == <> (phase = "repeated" /\ HappyWitness)
FailureReachability == <> (phase = "rejected" /\ RejectedWitness)
EdgeReachability == <> (phase = "edge" /\ BoundaryWitness)
NotReachedHappy == ~(phase = "repeated" /\ HappyWitness)
NotReachedFailure == ~(phase = "rejected" /\ RejectedWitness)
NotReachedEdge == ~(phase = "edge" /\ BoundaryWitness)

Safety ==
    /\ TypeOK
    /\ ChronologicalOutput
    /\ StableIdentityOutput
    /\ BoundaryContract
    /\ NoSyntheticDates
    /\ FreshFromInput
    /\ PreservesDatedEntries
    /\ FreshIsProductionBuild
    /\ ExcludedAreUndated
    /\ PublicationsFresh
    /\ NoUnverifiedPublication
    /\ NoPartialPublication
    /\ Retention
    /\ Rejection
    /\ NoStaleResult
    /\ ResourceBounds
    /\ InputPerPhase
    /\ WitnessProtocol

====
