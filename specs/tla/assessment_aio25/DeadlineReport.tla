-------------------- MODULE DeadlineReport --------------------
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANT Scenario

ASSUME Scenario \in {"pending-dates", "resolved-and-unknown",
                      "same-resource-mixed"}

VARIABLES inputs, pending, resolved, unknown, bucketCounts
vars == <<inputs, pending, resolved, unknown, bucketCounts>>

SignalIds == {"past", "today", "p1", "p12", "p30", "p31", "p60", "p61", "p90", "p91", "p180", "p181", "resolved", "missing", "unknown"}
CoreSignals == {"past", "today", "p1", "p12", "p30", "p31", "p60", "p61", "p90", "p91", "p180", "p181", "resolved", "missing", "unknown"}
Resources == {"r1", "r2"}
MissingDate == -999
PendingState == "pending"
ResolvedState == "resolved"
UnknownState == "unknown"
BucketNames == {"Overdue", "DueToday", "Within30Days", "Days31To60",
                "Days61To90", "Days91To180", "Beyond180Days"}
SequenceSet(sequence) == {sequence[index] : index \in DOMAIN sequence}
SignalSequence ==
    CASE Scenario = "pending-dates" -> <<"past", "today", "p1", "p12", "p30", "p31", "p60", "p61", "p90", "p91", "p180", "p181">>
      [] Scenario = "resolved-and-unknown" -> <<"resolved", "missing", "unknown">>
      [] Scenario = "same-resource-mixed" -> <<"past", "today", "p12", "p30", "p31", "p61", "p91", "resolved", "missing", "unknown">>
ActiveSignals == SequenceSet(SignalSequence)

SignalState(signal) ==
    CASE signal \in {"past", "today", "p1", "p12", "p30", "p31", "p60", "p61", "p90", "p91", "p180", "p181", "missing"} -> PendingState
      [] signal = "resolved" -> ResolvedState
      [] signal = "unknown" -> UnknownState

SignalDate(signal) ==
    CASE signal = "past" -> -1
      [] signal = "today" -> 0
      [] signal = "p1" -> 1
      [] signal = "p12" -> 12
      [] signal = "p30" -> 30
      [] signal = "p31" -> 31
      [] signal = "p60" -> 60
      [] signal = "p61" -> 61
      [] signal = "p90" -> 90
      [] signal = "p91" -> 91
      [] signal = "p180" -> 180
      [] signal = "p181" -> 181
      [] signal = "resolved" -> 12
      [] signal = "missing" -> MissingDate
      [] signal = "unknown" -> 12

SignalResource(signal) ==
    CASE signal \in {"past", "today", "p1", "p12", "p30", "resolved", "missing"} -> "r1"
      [] signal \in {"p31", "p60", "p61", "p90", "p91", "p180", "p181", "unknown"} /\ Scenario = "same-resource-mixed" -> "r1"
      [] signal \in {"p31", "p60", "p61", "p90", "p91", "p180", "p181", "unknown"} -> "r2"

Buckets == BucketNames

Bucket(days) ==
    IF days < 0 THEN "Overdue"
    ELSE IF days = 0 THEN "DueToday"
    ELSE IF days <= 30 THEN "Within30Days"
    ELSE IF days <= 60 THEN "Days31To60"
    ELSE IF days <= 90 THEN "Days61To90"
    ELSE IF days <= 180 THEN "Days91To180"
    ELSE "Beyond180Days"

PendingRecord(signal) ==
    [signal |-> signal,
     resource |-> SignalResource(signal),
     date |-> SignalDate(signal),
     daysRemaining |-> SignalDate(signal),
     bucket |-> Bucket(SignalDate(signal))]
ResolvedRecord(signal) ==
    [signal |-> signal,
     resource |-> SignalResource(signal),
     date |-> SignalDate(signal)]
UnknownReason(signal) ==
    IF SignalState(signal) = UnknownState THEN "UnknownSignalState"
    ELSE "MissingDeadlineDate"
UnknownRecord(signal) ==
    [signal |-> signal,
     resource |-> SignalResource(signal),
     date |-> SignalDate(signal),
     reason |-> UnknownReason(signal)]

PendingSignalIds ==
    {signal \in SignalIds :
        SignalState(signal) = PendingState /\ SignalDate(signal) # MissingDate}
ResolvedSignalIds ==
    {signal \in SignalIds : SignalState(signal) = ResolvedState}
UnknownSignalIds ==
    {signal \in SignalIds :
        SignalState(signal) = UnknownState
            \/ (SignalState(signal) = PendingState
                /\ SignalDate(signal) = MissingDate)}
PendingUniverse == {PendingRecord(signal) : signal \in PendingSignalIds}
ResolvedUniverse == {ResolvedRecord(signal) : signal \in ResolvedSignalIds}
UnknownUniverse == {UnknownRecord(signal) : signal \in UnknownSignalIds}

SignalsIn(records) == {record["signal"] : record \in records}
PendingIds == SignalsIn(pending)
ResolvedIds == SignalsIn(resolved)
UnknownIds == SignalsIn(unknown)

Init ==
    /\ inputs = <<>>
    /\ pending = {}
    /\ resolved = {}
    /\ unknown = {}
    /\ bucketCounts = [bucket \in Buckets |-> 0]

AddSignal(signal) ==
    /\ Len(inputs) < Len(SignalSequence)
    /\ signal = SignalSequence[Len(inputs) + 1]
    /\ inputs' = Append(inputs, signal)
    /\ CASE SignalState(signal) = ResolvedState ->
            /\ resolved' = resolved \cup {ResolvedRecord(signal)}
            /\ pending' = pending
            /\ unknown' = unknown
            /\ bucketCounts' = bucketCounts
       [] SignalState(signal) = UnknownState ->
            /\ resolved' = resolved
            /\ pending' = pending
            /\ unknown' = unknown \cup {UnknownRecord(signal)}
            /\ bucketCounts' = bucketCounts
       [] SignalDate(signal) = MissingDate ->
            /\ resolved' = resolved
            /\ pending' = pending
            /\ unknown' = unknown \cup {UnknownRecord(signal)}
            /\ bucketCounts' = bucketCounts
       [] OTHER ->
            /\ resolved' = resolved
            /\ pending' = pending \cup {PendingRecord(signal)}
            /\ unknown' = unknown
            /\ bucketCounts' = [bucketCounts EXCEPT ![Bucket(SignalDate(signal))] = @ + 1]

Done ==
    /\ Len(inputs) = Len(SignalSequence)
    /\ UNCHANGED vars
Next == (\E signal \in ActiveSignals : AddSignal(signal)) \/ Done
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
    /\ inputs \in Seq(ActiveSignals)
    /\ pending \subseteq PendingUniverse
    /\ resolved \subseteq ResolvedUniverse
    /\ unknown \subseteq UnknownUniverse
    /\ bucketCounts \in [Buckets -> Nat]

InputsUnique == Len(inputs) = Cardinality(SequenceSet(inputs))
SignalsClassified == SequenceSet(inputs) = PendingIds \cup ResolvedIds \cup UnknownIds
DisjointClassifications ==
    /\ PendingIds \cap ResolvedIds = {}
    /\ PendingIds \cap UnknownIds = {}
    /\ ResolvedIds \cap UnknownIds = {}
PendingInputIds ==
    {signal \in SequenceSet(inputs) :
        SignalState(signal) = PendingState /\ SignalDate(signal) # MissingDate}
ResolvedInputIds ==
    {signal \in SequenceSet(inputs) : SignalState(signal) = ResolvedState}
UnknownInputIds ==
    {signal \in SequenceSet(inputs) :
        SignalState(signal) = UnknownState
        \/ (SignalState(signal) = PendingState /\ SignalDate(signal) = MissingDate)}
PendingAllSignals == pending = {PendingRecord(signal) : signal \in PendingInputIds}
ResolvedAllSignals == resolved = {ResolvedRecord(signal) : signal \in ResolvedInputIds}
UnknownAllSignals == unknown = {UnknownRecord(signal) : signal \in UnknownInputIds}
SignalIdentityPreserved ==
    /\ \A record \in pending : record["resource"] = SignalResource(record["signal"])
    /\ \A record \in resolved : record["resource"] = SignalResource(record["signal"])
    /\ \A record \in unknown : record["resource"] = SignalResource(record["signal"])
BucketMembership ==
    \A record \in pending :
        /\ record["daysRemaining"] = SignalDate(record["signal"])
        /\ record["bucket"] \in Buckets
        /\ ((record["bucket"] = "Overdue") <=> (record["daysRemaining"] < 0))
        /\ ((record["bucket"] = "DueToday") <=> (record["daysRemaining"] = 0))
        /\ ((record["bucket"] = "Within30Days") <=> (1 <= record["daysRemaining"] /\ record["daysRemaining"] <= 30))
        /\ ((record["bucket"] = "Days31To60") <=> (31 <= record["daysRemaining"] /\ record["daysRemaining"] <= 60))
        /\ ((record["bucket"] = "Days61To90") <=> (61 <= record["daysRemaining"] /\ record["daysRemaining"] <= 90))
        /\ ((record["bucket"] = "Days91To180") <=> (91 <= record["daysRemaining"] /\ record["daysRemaining"] <= 180))
        /\ ((record["bucket"] = "Beyond180Days") <=> (record["daysRemaining"] > 180))
BucketCountsMatch ==
    \A bucket \in Buckets :
        bucketCounts[bucket] = Cardinality({record \in pending : record["bucket"] = bucket})
DayTwelveFirstWindow ==
    \A record \in pending : record["daysRemaining"] = 12 => record["bucket"] = "Within30Days"
DayThirtyFirstWindow ==
    \A record \in pending : record["daysRemaining"] = 30 => record["bucket"] = "Within30Days"
DayThirtyOneSecondWindow ==
    \A record \in pending : record["daysRemaining"] = 31 => record["bucket"] = "Days31To60"
PastDayIsOverdue ==
    \A record \in pending : record["daysRemaining"] = -1 => record["bucket"] = "Overdue"
TodayIsDueToday ==
    \A record \in pending : record["daysRemaining"] = 0 => record["bucket"] = "DueToday"
DaySixtyOneThirdWindow ==
    \A record \in pending : record["daysRemaining"] = 61 => record["bucket"] = "Days61To90"
DayNinetyOneFourthWindow ==
    \A record \in pending : record["daysRemaining"] = 91 => record["bucket"] = "Days91To180"
DayOneEightyOneLastWindow ==
    \A record \in pending : record["daysRemaining"] = 181 => record["bucket"] = "Beyond180Days"

ExpectedResolvedAndUnknown ==
    /\ \E resolvedRecord \in resolved : resolvedRecord["resource"] = "r1"
    /\ \E unknownRecord \in unknown :
        unknownRecord["resource"] = "r1"
        /\ unknownRecord["reason"] \in {"UnknownSignalState", "MissingDeadlineDate"}
EventuallyResolvedAndUnknown == <>ExpectedResolvedAndUnknown
ExpectedSameResourceMixed ==
    \E resource \in Resources :
        /\ \E pendingThirty \in pending :
            pendingThirty["resource"] = resource
            /\ pendingThirty["daysRemaining"] = 30
            /\ pendingThirty["bucket"] = "Within30Days"
        /\ \E pendingThirtyOne \in pending :
            pendingThirtyOne["resource"] = resource
            /\ pendingThirtyOne["daysRemaining"] = 31
            /\ pendingThirtyOne["bucket"] = "Days31To60"
        /\ \E resolvedRecord \in resolved : resolvedRecord["resource"] = resource
        /\ \E unknownRecord \in unknown :
            unknownRecord["resource"] = resource
            /\             unknownRecord["reason"] = "MissingDeadlineDate"
EventuallySameResourceMixed == <>ExpectedSameResourceMixed
NotReachedPendingWithTwelve ==
    \A record \in pending : record["daysRemaining"] # 12
NotReachedResolvedAndUnknown ==
    ResolvedIds = {} \/ UnknownIds = {}
NotReachedSameResourceMixed == ~ExpectedSameResourceMixed

PendingScenarioHasNoResolvedOrUnknown ==
    Scenario # "pending-dates" \/ (ResolvedIds = {} /\ UnknownIds = {})

=============================================================================
