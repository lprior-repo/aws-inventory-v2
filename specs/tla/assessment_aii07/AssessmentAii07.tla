------------------------- MODULE AssessmentAii07 -------------------------
EXTENDS Naturals, Sequences

CONSTANT Scenario

VARIABLES stage, cursor, outcomes, complete
vars == <<stage, cursor, outcomes, complete>>

Inputs ==
    CASE Scenario = "happy" ->
        <<[idValid |-> TRUE, referencePresent |-> TRUE, pathValid |-> TRUE, matchCount |-> 1],
          [idValid |-> TRUE, referencePresent |-> TRUE, pathValid |-> TRUE, matchCount |-> 1]>>
    [] Scenario = "failure" ->
        <<[idValid |-> TRUE, referencePresent |-> TRUE, pathValid |-> TRUE, matchCount |-> 1],
          [idValid |-> FALSE, referencePresent |-> FALSE, pathValid |-> FALSE, matchCount |-> 2],
          [idValid |-> TRUE, referencePresent |-> FALSE, pathValid |-> FALSE, matchCount |-> 2],
          [idValid |-> TRUE, referencePresent |-> TRUE, pathValid |-> FALSE, matchCount |-> 2],
          [idValid |-> TRUE, referencePresent |-> TRUE, pathValid |-> TRUE, matchCount |-> 0],
          [idValid |-> TRUE, referencePresent |-> TRUE, pathValid |-> TRUE, matchCount |-> 2]>>
    [] Scenario = "edge" -> <<>>
    [] OTHER -> <<>>

Outcomes == {"invalid-id", "missing-reference", "invalid-path", "missing-template", "ambiguous", "resolved"}
Stages == {"resolving", "resolved"}

Resolve(input) ==
    IF ~input.idValid THEN "invalid-id"
    ELSE IF ~input.referencePresent THEN "missing-reference"
    ELSE IF ~input.pathValid THEN "invalid-path"
    ELSE IF input.matchCount = 0 THEN "missing-template"
    ELSE IF input.matchCount = 1 THEN "resolved"
    ELSE "ambiguous"

Init ==
    /\ Inputs \in Seq([idValid : BOOLEAN, referencePresent : BOOLEAN, pathValid : BOOLEAN, matchCount : 0..2])
    /\ Len(Inputs) <= 6
    /\ stage = "resolving"
    /\ cursor = 1
    /\ outcomes = <<>>
    /\ complete = FALSE

ResolveNext ==
    /\ stage = "resolving"
    /\ cursor <= Len(Inputs)
    /\ outcomes' = Append(outcomes, Resolve(Inputs[cursor]))
    /\ cursor' = cursor + 1
    /\ UNCHANGED <<stage, complete>>

Finish ==
    /\ stage = "resolving"
    /\ cursor = Len(Inputs) + 1
    /\ stage' = "resolved"
    /\ complete' = \A i \in DOMAIN Inputs : Resolve(Inputs[i]) = "resolved"
    /\ UNCHANGED <<cursor, outcomes>>

TerminalStutter ==
    /\ stage = "resolved"
    /\ UNCHANGED vars

Next == ResolveNext \/ Finish \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in {"happy", "failure", "edge"}
    /\ stage \in Stages
    /\ cursor \in 1..(Len(Inputs) + 1)
    /\ outcomes \in Seq(Outcomes)
    /\ Len(outcomes) <= Len(Inputs)
    /\ complete \in BOOLEAN

ResultsRespectPriority ==
    \A i \in DOMAIN outcomes : outcomes[i] = Resolve(Inputs[i])
EveryProcessedStackHasOutcome == Len(outcomes) = cursor - 1

NoPrematureCompletion == stage = "resolving" => ~complete
CompleteOnlyWhenEveryStackResolved ==
    complete <=>
        (stage = "resolved" /\ Len(outcomes) = Len(Inputs) /\
            \A i \in DOMAIN outcomes : outcomes[i] = "resolved")
EmptyAssemblyStaysEmpty == Len(Inputs) = 0 => outcomes = <<>>

ReachedHappy ==
    stage = "resolved" /\ Len(Inputs) = 2 /\
        outcomes = <<"resolved", "resolved">> /\ complete
ReachedFailure ==
    stage = "resolved" /\
        outcomes = <<"resolved", "invalid-id", "missing-reference", "invalid-path", "missing-template", "ambiguous">> /\
        ~complete
ReachedEdge == stage = "resolved" /\ Len(Inputs) = 0 /\ outcomes = <<>> /\ complete

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

=============================================================================
