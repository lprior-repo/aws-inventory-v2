---- MODULE AssessmentAib07 ----
EXTENDS Integers, Sequences

CONSTANT Mode
ASSUME Mode \in {"all", "happy", "failure", "edge", "partial", "recovery", "unknown", "limit", "unobserved", "failed-empty"}

UnknownMoney == [status |-> "unknown", currency |-> "USD", scaled_units |-> 0]
KnownMoney(units) == [status |-> "known", currency |-> "USD", scaled_units |-> units]

Line(units, matched) ==
    [amount |-> KnownMoney(units), matched |-> matched]
HappyLines == <<Line(100, TRUE), Line(-20, TRUE)>>
AdverseLines == <<Line(100, TRUE), Line(-20, FALSE)>>
AllUnmatchedLines == <<Line(100, FALSE), Line(-20, FALSE)>>
SevenLines == <<Line(100, TRUE), Line(-20, FALSE),
                 Line(100, TRUE), Line(-20, FALSE),
                 Line(100, TRUE), Line(-20, FALSE),
                 Line(100, TRUE)>>
EightLines == <<Line(100, TRUE), Line(-20, FALSE),
                 Line(100, TRUE), Line(-20, FALSE),
                 Line(100, TRUE), Line(-20, FALSE),
                 Line(100, TRUE), Line(-20, FALSE)>>

ObservedEmptyEvent(name) ==
    [name |-> name, lines |-> <<>>, kind |-> "observed_empty", graph |-> "none"]
ReconciledEvent(name, lines, graph) ==
    [name |-> name, lines |-> lines, kind |-> "reconciled", graph |-> graph]
Events == <<ReconciledEvent("success", HappyLines, "complete"),
            ReconciledEvent("repeat", HappyLines, "complete"),
            ReconciledEvent("unresolved", AdverseLines, "complete"),
            ObservedEmptyEvent("empty"),
            ReconciledEvent("partial-graph-unmatched", AllUnmatchedLines, "partial"),
            ReconciledEvent("partial-graph-repeat", AllUnmatchedLines, "partial"),
            ReconciledEvent("partial-graph-repeated", AllUnmatchedLines, "partial"),
            ReconciledEvent("recovery", HappyLines, "complete"),
            ReconciledEvent("seven-line-adjacent", SevenLines, "complete"),
            ReconciledEvent("eight-line-boundary", EightLines, "complete")>>

ExpectedEvent(index) ==
    IF Mode \in {"unobserved", "failed-empty"} /\ index = 4
    THEN Events[8]
    ELSE Events[index]


ModeEnd ==
    CASE Mode = "happy" -> 2
      [] Mode = "failure" -> 3
      [] Mode = "edge" -> 4
      [] Mode = "partial" -> 5
      [] Mode = "unknown" -> 7
      [] Mode = "recovery" -> 8
      [] Mode \in {"unobserved", "failed-empty"} -> 4
      [] Mode = "limit" -> 10
      [] OTHER -> 10

RECURSIVE SumAmounts(_)
SumAmounts(lines) ==
    IF Len(lines) = 0 THEN 0
    ELSE Head(lines).amount.scaled_units + SumAmounts(Tail(lines))

RECURSIVE SumMatched(_)
SumMatched(lines) ==
    IF Len(lines) = 0 THEN 0
    ELSE (IF Head(lines).matched THEN Head(lines).amount.scaled_units ELSE 0)
         + SumMatched(Tail(lines))

RECURSIVE SumUnresolved(_)
SumUnresolved(lines) ==
    IF Len(lines) = 0 THEN 0
    ELSE (IF Head(lines).matched THEN 0 ELSE Head(lines).amount.scaled_units)
         + SumUnresolved(Tail(lines))

UnknownPublishedTotal == [
    currency |-> "USD",
    state |-> "unknown",
    observed_lines |-> 0,
    matched_lines |-> 0,
    unresolved_lines |-> 0,
    observed |-> UnknownMoney,
    matched |-> UnknownMoney,
    unresolved |-> UnknownMoney
]

PublishedTotal(result) ==
    IF Len(result.totals) = 0 THEN UnknownPublishedTotal ELSE result.totals[1]

PublishedObserved(result) == PublishedTotal(result).observed
PublishedMatched(result) == PublishedTotal(result).matched
PublishedUnresolved(result) == PublishedTotal(result).unresolved

RECURSIVE CountMatched(_)
CountMatched(lines) ==
    IF Len(lines) = 0 THEN 0
    ELSE (IF Head(lines).matched THEN 1 ELSE 0) + CountMatched(Tail(lines))

Coverage(event) ==
    LET lines == event.lines
        count == Len(lines)
        matchedCount == CountMatched(lines)
        unresolvedCount == count - matchedCount
        state == IF count = 0 THEN "unknown"
                 ELSE IF unresolvedCount > 0 THEN "partial" ELSE "complete"
        total == IF count = 0 THEN UnknownMoney
                 ELSE KnownMoney(SumAmounts(lines))
        matched == IF count = 0 THEN UnknownMoney
                   ELSE KnownMoney(SumMatched(lines))
        unresolved == IF count = 0 THEN UnknownMoney
                      ELSE KnownMoney(SumUnresolved(lines))
    IN [scenario |-> event.name,
        state |-> state,
        source_kind |-> event.kind,
        source_status |-> IF event.kind = "reconciled"
                           THEN "provisional_unverified" ELSE "none",
        source_qualification |-> IF event.kind = "reconciled"
                                  THEN "validated_cur_rows_without_authenticated_source" ELSE "none",
        graph_coverage |-> event.graph,
        complete_attribution |-> IF count = 0 THEN "none"
                                ELSE IF unresolvedCount = 0 THEN "true" ELSE "false",
        totals |-> IF count = 0 THEN <<>> ELSE <<[
            currency |-> "USD",
            state |-> state,
            observed_lines |-> count,
            matched_lines |-> matchedCount,
            unresolved_lines |-> unresolvedCount,
            observed |-> total,
            matched |-> matched,
            unresolved |-> unresolved
        ]>>,
        line_count |-> count,
        matched_count |-> matchedCount,
        unresolved_count |-> unresolvedCount,
        key_count |-> IF count = 0 THEN 0 ELSE 1,
        key_observed |-> total,
        key_matched |-> matched,
        key_unresolved |-> unresolved]

NoCurrent == [scenario |-> "none", state |-> "unknown",
              source_kind |-> "unobserved", source_status |-> "none",
              source_qualification |-> "none", graph_coverage |-> "none",
              complete_attribution |-> "none", totals |-> <<>>,
              line_count |-> 0, matched_count |-> 0, unresolved_count |-> 0,
              key_count |-> 0, key_observed |-> UnknownMoney,
              key_matched |-> UnknownMoney, key_unresolved |-> UnknownMoney]

VARIABLES calls, current, history, rejected
vars == <<calls, current, history, rejected>>

Init == /\ calls = 0
        /\ current = NoCurrent
        /\ history = <<>>
        /\ rejected = FALSE

Evaluate ==
    /\ calls < ModeEnd
    /\ (Mode \notin {"unobserved", "failed-empty"} \/ calls < 3)
    /\ current' = Coverage(Events[calls + 1])
    /\ history' = Append(history, current')
    /\ calls' = calls + 1
    /\ rejected' = rejected

RejectUnavailableGraph ==
    /\ Mode \in {"unobserved", "failed-empty"}
    /\ calls = 3
    /\ ~rejected
    /\ rejected' = TRUE
    /\ UNCHANGED <<calls, current, history>>

RecoverAfterGraphFailure ==
    /\ Mode \in {"unobserved", "failed-empty"}
    /\ calls = 3
    /\ rejected
    /\ current' = Coverage(Events[8])
    /\ history' = Append(history, current')
    /\ calls' = 4
    /\ rejected' = TRUE

Done == /\ calls = ModeEnd
        /\ UNCHANGED vars

Next == Evaluate \/ RejectUnavailableGraph \/ RecoverAfterGraphFailure \/ Done
Spec == Init /\ [][Next]_vars

OutputTypes(result) ==
    /\ result.state \in {"complete", "partial", "unknown"}
    /\ result.source_kind \in {"reconciled", "observed_empty", "unobserved"}
    /\ result.source_status \in {"provisional_unverified", "none"}
    /\ result.source_qualification \in {"validated_cur_rows_without_authenticated_source", "none"}
    /\ result.graph_coverage \in {"complete", "partial", "none"}
    /\ result.complete_attribution \in {"true", "false", "none"}
    /\ result.line_count \in 0..8
    /\ result.matched_count \in 0..8
    /\ result.unresolved_count \in 0..8
    /\ result.matched_count + result.unresolved_count = result.line_count
    /\ result.key_count \in 0..1
    /\ IF result.line_count = 0
       THEN /\ result.state = "unknown"
            /\ Len(result.totals) = 0
            /\ PublishedObserved(result) = UnknownMoney
            /\ PublishedMatched(result) = UnknownMoney
            /\ PublishedUnresolved(result) = UnknownMoney
            /\ result.complete_attribution = "none"
            /\ result.key_count = 0
            /\ result.key_observed = UnknownMoney
            /\ result.key_matched = UnknownMoney
            /\ result.key_unresolved = UnknownMoney
        ELSE /\ Len(result.totals) = 1
            /\ result.totals[1].currency = "USD"
            /\ result.totals[1].state = result.state
            /\ result.totals[1].observed_lines = result.line_count
            /\ result.totals[1].matched_lines = result.matched_count
            /\ result.totals[1].unresolved_lines = result.unresolved_count
            /\ PublishedObserved(result).status = "known"
            /\ PublishedMatched(result).status = "known"
            /\ PublishedUnresolved(result).status = "known"
            /\ PublishedObserved(result).currency = "USD"
            /\ PublishedMatched(result).currency = "USD"
            /\ PublishedUnresolved(result).currency = "USD"
            /\ PublishedObserved(result).scaled_units \in -800..800
            /\ PublishedMatched(result).scaled_units \in -800..800
            /\ PublishedUnresolved(result).scaled_units \in -800..800
            /\ result.key_observed = PublishedObserved(result)
            /\ result.key_matched = PublishedMatched(result)
            /\ result.key_unresolved = PublishedUnresolved(result)
            /\ result.key_count = 1
            /\ result.complete_attribution = (IF result.unresolved_count = 0 THEN "true" ELSE "false")
            /\ result.state = (IF result.unresolved_count = 0 THEN "complete" ELSE "partial")
    /\ IF result.source_kind = "reconciled"
       THEN /\ result.source_status = "provisional_unverified"
            /\ result.source_qualification = "validated_cur_rows_without_authenticated_source"
            /\ result.graph_coverage \in {"complete", "partial"}
       ELSE /\ result.source_status = "none"
            /\ result.source_qualification = "none"
            /\ result.graph_coverage = "none"

TypeOK ==
    /\ calls \in 0..ModeEnd
    /\ Len(history) = calls
    /\ rejected \in BOOLEAN
    /\ OutputTypes(current)
    /\ \A i \in 1..Len(history): OutputTypes(history[i])

IndependentConservation ==
    /\ \A i \in 1..Len(history):
        LET input == ExpectedEvent(i)
            result == history[i]
            observed == Len(input.lines)
        IN IF observed = 0
           THEN /\ PublishedObserved(result) = UnknownMoney
                /\ PublishedMatched(result) = UnknownMoney
                /\ PublishedUnresolved(result) = UnknownMoney
           ELSE /\ PublishedObserved(result).status = "known"
                /\ PublishedMatched(result).status = "known"
                /\ PublishedUnresolved(result).status = "known"
                /\ result.key_observed.status = "known"
                /\ result.key_matched.status = "known"
                /\ result.key_unresolved.status = "known"
                /\ PublishedObserved(result).scaled_units = SumAmounts(input.lines)
                /\ PublishedMatched(result).scaled_units = SumMatched(input.lines)
                /\ PublishedUnresolved(result).scaled_units = SumUnresolved(input.lines)
                /\ PublishedObserved(result).scaled_units
                     = PublishedMatched(result).scaled_units + PublishedUnresolved(result).scaled_units
                /\ result.key_observed.scaled_units = SumAmounts(input.lines)
                /\ result.key_matched.scaled_units = SumMatched(input.lines)
                /\ result.key_unresolved.scaled_units = SumUnresolved(input.lines)
                /\ result.key_observed.scaled_units
                     = result.key_matched.scaled_units + result.key_unresolved.scaled_units

GraphFailuresRejectWithoutReplacingCurrent ==
    IF rejected /\ Mode \in {"unobserved", "failed-empty"}
    THEN IF calls = 3
         THEN /\ Len(history) = 3
              /\ current = history[3]
         ELSE /\ calls = 4
              /\ Len(history) = 4
              /\ history[4].scenario = "recovery"
              /\ current = history[4]
    ELSE TRUE

CompleteMatchesAttribution ==
    /\ \A i \in 1..Len(history):
        LET result == history[i]
        IN result.state = "complete"
             <=> (result.line_count > 0 /\ result.unresolved_count = 0)
    /\ current.state = "complete"
         <=> (current.line_count > 0 /\ current.unresolved_count = 0)

EmptyDenominatorUnknown ==
    /\ \A i \in 1..Len(history):
        history[i].line_count # 0 \/ history[i].state = "unknown"
    /\ current.line_count # 0 \/ current.state = "unknown"

ExactHistory ==
    /\ \A i \in 1..Len(history): history[i] = Coverage(ExpectedEvent(i))
    /\ IF calls = 0 THEN current = NoCurrent ELSE current = history[calls]

RejectedGraphDoesNotPublish ==
    IF rejected /\ Mode \in {"unobserved", "failed-empty"}
    THEN IF calls = 3
         THEN /\ Len(history) = 3
              /\ current = history[3]
         ELSE /\ calls = 4
              /\ Len(history) = 4
              /\ history[4].scenario = "recovery"
              /\ current = history[4]
    ELSE TRUE

SameCoverageResult(left, right) ==
    /\ left.state = right.state
    /\ left.source_kind = right.source_kind
    /\ left.source_status = right.source_status
    /\ left.source_qualification = right.source_qualification
    /\ left.graph_coverage = right.graph_coverage
    /\ left.complete_attribution = right.complete_attribution
    /\ left.totals = right.totals
    /\ left.line_count = right.line_count
    /\ left.matched_count = right.matched_count
    /\ left.unresolved_count = right.unresolved_count
    /\ left.key_count = right.key_count
    /\ left.key_observed = right.key_observed
    /\ left.key_matched = right.key_matched
    /\ left.key_unresolved = right.key_unresolved

SuccessWitness ==
    /\ Mode = "happy" /\ calls = 2
    /\ PublishedObserved(history[1]) = KnownMoney(80)
    /\ PublishedMatched(history[1]) = KnownMoney(80)
    /\ PublishedUnresolved(history[1]) = KnownMoney(0)
    /\ history[1].line_count = 2 /\ history[1].matched_count = 2
    /\ history[1].complete_attribution = "true"
    /\ history[1].state = "complete"
    /\ history[2].scenario = "repeat"
    /\ SameCoverageResult(history[2], history[1])
    /\ current = history[2]

AdverseWitness ==
    /\ Mode = "failure" /\ calls = 3
    /\ PublishedObserved(history[3]) = KnownMoney(80)
    /\ PublishedMatched(history[3]) = KnownMoney(100)
    /\ PublishedUnresolved(history[3]) = KnownMoney(-20)
    /\ history[3].line_count = 2 /\ history[3].matched_count = 1
    /\ history[3].unresolved_count = 1 /\ history[3].state = "partial"
    /\ current = history[3]

BoundaryWitness ==
    /\ Mode = "edge" /\ calls = 4
    /\ history[4].line_count = 0
    /\ history[4].matched_count = 0 /\ history[4].unresolved_count = 0
    /\ history[4].state = "unknown"
    /\ history[4].source_kind = "observed_empty"
    /\ history[4].source_status = "none"
    /\ PublishedObserved(history[4]) = UnknownMoney
    /\ PublishedMatched(history[4]) = UnknownMoney
    /\ PublishedUnresolved(history[4]) = UnknownMoney
    /\ current = history[4]

PartialGraphWitness ==
    /\ Mode = "partial" /\ calls = 5
    /\ history[5].graph_coverage = "partial"
    /\ history[5].line_count = 2 /\ history[5].matched_count = 0
    /\ history[5].unresolved_count = 2
    /\ PublishedObserved(history[5]) = KnownMoney(80)
    /\ PublishedMatched(history[5]) = KnownMoney(0)
    /\ PublishedUnresolved(history[5]) = KnownMoney(80)
    /\ history[5].state = "partial" /\ current = history[5]

RecoveryWitness ==
    /\ Mode = "recovery" /\ calls = 8
    /\ history[1].state = "complete"
    /\ SameCoverageResult(history[2], history[1])
    /\ history[3].state = "partial"
    /\ history[5].graph_coverage = "partial"
    /\ history[5].unresolved_count = 2
    /\ history[6].graph_coverage = "partial"
    /\ history[6].unresolved_count = 2
    /\ history[7].graph_coverage = "partial"
    /\ history[7].unresolved_count = 2
    /\ history[8].scenario = "recovery"
    /\ SameCoverageResult(history[8], history[1])
    /\ current = history[8]

FailureRecoveryWitness ==
    /\ Mode = "recovery" /\ calls = 8
    /\ history[5].source_kind = "reconciled"
    /\ history[5].source_status = "provisional_unverified"
    /\ history[5].graph_coverage = "partial"
    /\ history[5].state = "partial"
    /\ history[5].line_count = 2 /\ history[5].matched_count = 0
    /\ history[5].unresolved_count = 2
    /\ PublishedObserved(history[5]) = KnownMoney(80)
    /\ PublishedMatched(history[5]) = KnownMoney(0)
    /\ PublishedUnresolved(history[5]) = KnownMoney(80)
    /\ history[8].scenario = "recovery"
    /\ SameCoverageResult(history[8], history[1])
    /\ current = history[8]

UnknownEvidenceWitness ==
    /\ Mode = "unknown" /\ calls = 7
    /\ history[4].source_kind = "observed_empty"
    /\ history[4].graph_coverage = "none"
    /\ history[4].line_count = 0 /\ history[4].state = "unknown"
    /\ history[5].graph_coverage = "partial"
    /\ history[5].state = "partial"
    /\ history[6].graph_coverage = "partial"
    /\ history[6].state = "partial"
    /\ history[7].scenario = "partial-graph-repeated"
    /\ history[7].graph_coverage = "partial"
    /\ history[7].state = "partial"


LimitWitness ==
    /\ Mode = "limit" /\ calls = 10
    /\ history[9].line_count = 7
    /\ history[9].matched_count = 4 /\ history[9].unresolved_count = 3
    /\ PublishedObserved(history[9]) = KnownMoney(340)
    /\ PublishedMatched(history[9]) = KnownMoney(400)
    /\ PublishedUnresolved(history[9]) = KnownMoney(-60)
    /\ history[9].state = "partial"
    /\ history[10].line_count = 8
    /\ history[10].matched_count = 4 /\ history[10].unresolved_count = 4
    /\ PublishedObserved(history[10]) = KnownMoney(320)
    /\ PublishedMatched(history[10]) = KnownMoney(400)
    /\ PublishedUnresolved(history[10]) = KnownMoney(-80)
    /\ history[10].state = "partial"
    /\ current = history[10]

Safety == TypeOK /\ IndependentConservation
          /\ CompleteMatchesAttribution /\ EmptyDenominatorUnknown
          /\ ExactHistory /\ RejectedGraphDoesNotPublish

UnavailableGraphRejectedWitness ==
    /\ Mode = "unobserved" /\ rejected
    /\ calls = 4 /\ Len(history) = 4
    /\ history[1].state = "complete"
    /\ SameCoverageResult(history[2], history[1])
    /\ history[3].scenario = "unresolved"
    /\ history[3].state = "partial"
    /\ history[4].scenario = "recovery"
    /\ SameCoverageResult(history[4], history[1])
    /\ current = history[4]

FailedGraphRejectedWitness ==
    /\ Mode = "failed-empty" /\ rejected
    /\ calls = 4 /\ Len(history) = 4
    /\ history[1].state = "complete"
    /\ SameCoverageResult(history[2], history[1])
    /\ history[3].scenario = "unresolved"
    /\ history[3].state = "partial"
    /\ history[4].scenario = "recovery"
    /\ SameCoverageResult(history[4], history[1])
    /\ current = history[4]

NotReachedHappy == ~SuccessWitness
NotReachedFailure == ~AdverseWitness
NotReachedEdge == ~BoundaryWitness
NotReachedPartial == ~PartialGraphWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedFailureRecovery == ~FailureRecoveryWitness
NotReachedUnknownEvidence == ~UnknownEvidenceWitness
NotReachedLimit == ~LimitWitness
NotReachedUnobservedGraph == ~UnavailableGraphRejectedWitness
NotReachedFailedEmpty == ~FailedGraphRejectedWitness

====
