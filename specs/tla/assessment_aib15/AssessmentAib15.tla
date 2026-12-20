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

VARIABLES scenario, phase, input, output, accepted, rejected
vars == <<scenario, phase, input, output, accepted, rejected>>
Init ==
    /\ scenario \in Scenarios
    /\ phase = "ready"
    /\ input = <<>>
    /\ output = <<>>
    /\ accepted = FALSE
    /\ rejected = FALSE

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

Resolve ==
    /\ phase = "ready"
    /\ UNCHANGED scenario
    /\ input' = InputFor(scenario)
    /\ accepted' = TRUE
    /\ rejected' = FALSE
    /\ output' = IF scenario = "adverse" THEN Compute(HappyInput) ELSE Compute(input')
    /\ phase' = IF scenario = "adverse" THEN "adverse" ELSE "done"
RejectAfterSuccess ==
    /\ phase = "adverse"
    /\ accepted
    /\ UNCHANGED scenario
    /\ input' = AdverseInput
    /\ output' = Compute(input')
    /\ accepted' = FALSE
    /\ rejected' = TRUE
    /\ phase' = "done"
Finish ==
    /\ phase = "done"
    /\ UNCHANGED vars
Next == Resolve \/ RejectAfterSuccess \/ Finish
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ scenario \in Scenarios
    /\ phase \in {"ready", "adverse", "done"}
    /\ accepted \in BOOLEAN
    /\ rejected \in BOOLEAN
    /\ input \in {<<>>, HappyInput, AdverseInput, AmbiguousInput}
    /\ output \in {<<>>, Compute(HappyInput), Compute(AdverseInput), Compute(AmbiguousInput)}
NoEarlyPublication == phase = "ready" => output = <<>>
PublicationMatchesInput == phase = "done" => output = Compute(input)
ResolvedTotals ==
    phase = "done" =>
        \A key \in output.keys : output.totals[key] = Sum(input, key)
NoFalseOwnership ==
    phase = "done" =>
        \A i \in 1..Len(input) :
            /\ (input[i].owner = "none" => output.status[i] = "unallocated")
            /\ ((input[i].owner = "" \/ input[i].team = "") => output.status[i] = "unallocated")
AdverseAfterValid == phase = "adverse" =>
    accepted /\ output = Compute(HappyInput)
NoStaleAfterReject == rejected =>
    /\ ~accepted
    /\ output = Compute(AdverseInput)
    /\ output.status[2] = "unallocated"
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
    /\ rejected
    /\ ~accepted
    /\ input = AdverseInput
    /\ output = Compute(AdverseInput)
    /\ output.status[2] = "unallocated"
ReachedEdge == EdgeResult
NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedEdge == ~ReachedEdge
====
