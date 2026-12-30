---- MODULE AssessmentAib15 ----
EXTENDS Naturals, FiniteSets, Sequences

Scenarios == {"happy", "adverse", "edge"}
Line(resource, owner, team, app, amount) ==
    [resource |-> resource, owner |-> owner, team |-> team, app |-> app, amount |-> amount]
HappyInput == <<Line("r1", "owner-a", "team-a", "app-a", 10),
                Line("r2", "owner-a", "team-a", "app-a", 5)>>
AdverseInput == <<Line("r1", "owner-a", "team-a", "app-a", 10),
                  Line("r2", "none", "none", "none", 7)>>
EdgeInput == <<Line("r1", "owner-a", "team-a", "app-a", 10),
               Line("r2", "owner-a", "team-a", "app-a", 2),
               Line("r3", "ambiguous", "ambiguous", "app-a", 4),
               Line("r4", "owner-a", "", "app-a", 6)>>
AmbiguousInput == EdgeInput
DuplicateInput == <<Line("r1", "owner-a", "team-a", "app-a", 7),
                   Line("r1", "owner-b", "team-b", "app-b", 9)>>

VARIABLES scenario, phase, input, output, accepted, rejected, reason
vars == <<scenario, phase, input, output, accepted, rejected, reason>>
Init ==
    /\ scenario \in Scenarios
    /\ phase = "ready"
    /\ input = <<>>
    /\ output = <<>>
    /\ accepted = FALSE
    /\ rejected = FALSE
    /\ reason = "none"

InputFor(s) == CASE s = "happy" -> HappyInput
                   [] s = "adverse" -> AdverseInput
                   [] OTHER -> EdgeInput
Classify(line) ==
    IF line.owner = "ambiguous" \/ line.team = "ambiguous" THEN "conflicting"
    ELSE IF line.owner = "none" /\ line.team = "none" THEN "unallocated"
    ELSE IF line.owner = "" \/ line.team = "" THEN "unallocated"
    ELSE IF line.owner # "none" /\ line.team # "none" THEN "assigned"
    ELSE "unknown"
Bucket(line) == IF Classify(line) = "assigned" THEN <<line.app, line.team>>
                ELSE <<"none", "none", Classify(line)>>
Keys(lines) == {Bucket(lines[i]) : i \in 1..Len(lines)}
AmountAt(lines, key, i) ==
    IF i <= Len(lines) /\ Bucket(lines[i]) = key THEN lines[i].amount ELSE 0
Sum(lines, key) == AmountAt(lines, key, 1) + AmountAt(lines, key, 2) + AmountAt(lines, key, 3) + AmountAt(lines, key, 4)
Compute(lines) ==
    [status |-> [i \in 1..Len(lines) |-> Classify(lines[i])],
     totals |-> [key \in Keys(lines) |-> Sum(lines, key)],
     keys |-> Keys(lines)]

DuplicateResource(lines) ==
    \E i \in 1..Len(lines) :
        \E j \in (i + 1)..Len(lines) : lines[i].resource = lines[j].resource
Apply(lines) ==
    /\ input' = lines
    /\ accepted' = ~DuplicateResource(lines)
    /\ rejected' = DuplicateResource(lines)
    /\ reason' = IF DuplicateResource(lines) THEN "duplicate-resource" ELSE "none"
    /\ output' = IF DuplicateResource(lines) THEN <<>> ELSE Compute(lines)

Resolve ==
    /\ phase = "ready"
    /\ UNCHANGED scenario
    /\ Apply(IF scenario = "adverse" THEN HappyInput ELSE InputFor(scenario))
    /\ phase' = IF scenario = "adverse" THEN "adverse" ELSE "done"
ObserveUnowned ==
    /\ phase = "adverse"
    /\ accepted
    /\ UNCHANGED scenario
    /\ Apply(AdverseInput)
    /\ phase' = "rejecting"
RejectAfterSuccess ==
    /\ phase = "rejecting"
    /\ accepted
    /\ UNCHANGED scenario
    /\ Apply(DuplicateInput)
    /\ phase' = "recovering"
RecoverAfterReject ==
    /\ phase = "recovering"
    /\ rejected
    /\ UNCHANGED scenario
    /\ Apply(AdverseInput)
    /\ phase' = "done"
Finish ==
    /\ phase = "done"
    /\ UNCHANGED vars
Next == Resolve \/ ObserveUnowned \/ RejectAfterSuccess \/ RecoverAfterReject \/ Finish
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ scenario \in Scenarios
    /\ phase \in {"ready", "adverse", "rejecting", "recovering", "done"}
    /\ accepted \in BOOLEAN
    /\ rejected \in BOOLEAN
    /\ reason \in {"none", "duplicate-resource"}
    /\ input \in {<<>>, HappyInput, AdverseInput, AmbiguousInput, DuplicateInput}
    /\ output \in {<<>>, Compute(HappyInput), Compute(AdverseInput), Compute(AmbiguousInput)}
NoEarlyPublication == phase = "ready" =>
    /\ output = <<>>
    /\ ~accepted /\ ~rejected /\ reason = "none"
PublicationMatchesInput == phase # "ready" =>
    /\ accepted = ~DuplicateResource(input)
    /\ rejected = DuplicateResource(input)
    /\ IF accepted
       THEN /\ reason = "none" /\ output = Compute(input)
       ELSE /\ reason = "duplicate-resource" /\ output = <<>>
ResolvedTotals ==
    accepted =>
        /\ output.keys = Keys(input)
        /\ \A key \in output.keys : output.totals[key] = Sum(input, key)
NoFalseOwnership ==
    accepted =>
        \A i \in 1..Len(input) :
            /\ (input[i].owner = "none" => output.status[i] = "unallocated")
            /\ ((input[i].owner = "" \/ input[i].team = "") => output.status[i] = "unallocated")
AdverseAfterValid == phase = "adverse" =>
    /\ accepted /\ ~rejected /\ reason = "none"
    /\ input = HappyInput /\ output = Compute(HappyInput)
UnownedAfterValid == phase = "rejecting" =>
    /\ accepted /\ ~rejected /\ reason = "none"
    /\ input = AdverseInput /\ output = Compute(AdverseInput)
    /\ output.status[2] = "unallocated"
    /\ output.totals[<<"app-a", "team-a">>] = 10
    /\ output.totals[<<"none", "none", "unallocated">>] = 7
NoStaleAfterReject ==
    /\ UnownedAfterValid
    /\ (rejected =>
        /\ ~accepted /\ phase = "recovering"
        /\ reason = "duplicate-resource"
        /\ input = DuplicateInput /\ DuplicateResource(input)
        /\ output = <<>>)
HappyResult == scenario = "happy" /\ phase = "done" /\ output.totals[<<"app-a", "team-a">>] = 15
EdgeResult ==
    /\ scenario = "edge"
    /\ phase = "done"
    /\ output.totals[<<"app-a", "team-a">>] = 12
    /\ output.totals[<<"none", "none", "conflicting">>] = 4
    /\ output.totals[<<"none", "none", "unallocated">>] = 6
    /\ output.status[4] = "unallocated"
ReachedHappy == HappyResult
ReachedAdverse ==
    /\ scenario = "adverse"
    /\ phase = "done"
    /\ accepted /\ ~rejected /\ reason = "none"
    /\ input = AdverseInput
    /\ output = Compute(AdverseInput)
    /\ output.status[2] = "unallocated"
    /\ output.totals[<<"app-a", "team-a">>] = 10
    /\ output.totals[<<"none", "none", "unallocated">>] = 7
ReachedDuplicateReject ==
    /\ scenario = "adverse"
    /\ phase = "recovering"
    /\ rejected /\ ~accepted
    /\ reason = "duplicate-resource"
    /\ input = DuplicateInput /\ DuplicateResource(input)
    /\ output = <<>>
ReachedEdge == EdgeResult
NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedEdge == ~ReachedEdge
NotReachedDuplicateReject == ~ReachedDuplicateReject
====
