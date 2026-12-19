---- MODULE FleetAccountSettlement ----
EXTENDS Integers, TLC
CONSTANT DropAmbiguity
VARIABLES input, result
vars == <<input, result>>
\* Outcomes: Complete, Partial, Failed, Cancelled, TimedOut, Busy, ContractMismatch.
\* Codes: success sentinel, cancelled, deadline, ambiguous cleanup, arbitrary other.
Receipts == {<<0,0>>} \cup ((1..7) \X (1..4))
Interrupt(cancelled, expired) ==
    CASE cancelled -> <<4,1>> [] expired -> <<5,2>> [] OTHER -> <<0,0>>
Classify(r, c, e) ==
    LET expected == Interrupt(c,e) IN
    IF expected[1] = 0 THEN r
    ELSE IF r[2] = 3 /\ ~DropAmbiguity THEN <<expected[1],3>>
    ELSE IF r[1] = expected[1] THEN r
    ELSE expected
Init ==
    /\ input \in Receipts \X BOOLEAN \X BOOLEAN
    /\ result = <<-1,-1>>
Step ==
    /\ result = <<-1,-1>>
    /\ result' = Classify(input[1],input[2],input[3])
    /\ PrintT(<<input[1], IF input[2] THEN 1 ELSE 0, IF input[3] THEN 1 ELSE 0, result'>>)
    /\ UNCHANGED input
Next == Step \/ (result # <<-1,-1>> /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars
AmbiguityPreserved ==
    result # <<-1,-1>> /\ input[1][2] = 3 => result[2] = 3
CancellationWins ==
    result # <<-1,-1>> /\ input[2] => result[1] = 4
DeadlineWinsWithoutCaller ==
    result # <<-1,-1>> /\ ~input[2] /\ input[3] => result[1] = 5
UninterruptedIsIdentity ==
    result # <<-1,-1>> /\ ~input[2] /\ ~input[3] => result = input[1]
MatchingInterruptKeepsReceipt ==
    LET expected == Interrupt(input[2], input[3]) IN
    (result # <<-1,-1>> /\ expected[1] # 0 /\ input[1][1] = expected[1])
    => result = input[1]
MismatchedInterruptUsesCanonicalReceipt ==
    LET expected == Interrupt(input[2], input[3]) IN
    (result # <<-1,-1>> /\ expected[1] # 0 /\ input[1][1] # expected[1]
        /\ input[1][2] # 3)
    => result = expected
NotReachedMatchingReceipt ==
    ~(input = <<<<4,4>>, TRUE, FALSE>> /\ result = <<4,4>>)
NotReachedCanonicalReceipt ==
    ~(input = <<<<5,4>>, TRUE, FALSE>> /\ result = <<4,1>>)
====
