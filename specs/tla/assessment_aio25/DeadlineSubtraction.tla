-------------------- MODULE DeadlineSubtraction --------------------
(* TLC cannot represent i64 boundaries; small sentinels preserve the same
   closed-range subtraction structure for boundary and near-miss cases. *)
EXTENDS Integers, Sequences, TLC

CONSTANT WitnessIndex

MIN == -4
MAX == 4
InRange(value) == MIN <= value /\ value <= MAX

Cases == <<
    [asOf |-> 0, deadline |-> MIN, expected |-> [ok |-> TRUE, value |-> MIN]],
    [asOf |-> 0, deadline |-> MIN + 1, expected |-> [ok |-> TRUE, value |-> MIN + 1]],
    [asOf |-> 0, deadline |-> MAX - 1, expected |-> [ok |-> TRUE, value |-> MAX - 1]],
    [asOf |-> 0, deadline |-> MAX, expected |-> [ok |-> TRUE, value |-> MAX]],
    [asOf |-> 1, deadline |-> MIN, expected |-> [ok |-> FALSE, value |-> 0]],
    [asOf |-> -1, deadline |-> MAX, expected |-> [ok |-> FALSE, value |-> 0]],
    [asOf |-> 1, deadline |-> MIN + 1, expected |-> [ok |-> TRUE, value |-> MIN]],
    [asOf |-> -1, deadline |-> MAX - 1, expected |-> [ok |-> TRUE, value |-> MAX]]
>>

ASSUME WitnessIndex \in 1..Len(Cases)

SequenceRange(sequence) == {sequence[index] : index \in 1..Len(sequence)}

CheckedDifference(asOf, deadline) ==
    LET difference == deadline - asOf
    IN IF InRange(difference)
       THEN [ok |-> TRUE, value |-> difference]
       ELSE [ok |-> FALSE, value |-> 0]

VARIABLES nextCase, results, witnessReached
vars == <<nextCase, results, witnessReached>>

Init == /\ nextCase = 1 /\ results = <<>> /\ witnessReached = FALSE

Evaluate ==
    /\ nextCase <= Len(Cases)
    /\ LET input == Cases[nextCase]
           output == CheckedDifference(input.asOf, input.deadline)
       IN results' = Append(results, [input |-> input, output |-> output])
    /\ witnessReached' = (witnessReached \/ (nextCase = WitnessIndex))
    /\ nextCase' = nextCase + 1

Finish == /\ nextCase = Len(Cases) + 1 /\ UNCHANGED vars
Next == Evaluate \/ Finish
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK == /\ nextCase \in 1..(Len(Cases) + 1)
          /\ results \in Seq([input : UNION { [asOf : Int, deadline : Int, expected : [ok : BOOLEAN, value : Int]] }, output : [ok : BOOLEAN, value : Int]])
          /\ witnessReached \in BOOLEAN
ExactCheckedSubtraction ==
    \A result \in SequenceRange(results) :
        /\ result.output = result.input.expected
        /\ (result.output.ok => result.output.value = result.input.deadline - result.input.asOf)
        /\ (~result.output.ok => ~InRange(result.input.deadline - result.input.asOf))
AllCasesEvaluated == nextCase = Len(Cases) + 1
EventuallyAllCasesEvaluated == <>AllCasesEvaluated

NotReachedWitness == ~witnessReached

=============================================================================
