---- MODULE GpuSagemakerSpend ----
EXTENDS Integers, Sequences

CONSTANT TestCase
Cases == {"Success", "Adverse", "Boundary", "Recovery", "Signed"}

Row(known, amount, resource) == [known |-> known, amount |-> amount, resource |-> resource]
SuccessRows == <<Row(TRUE, 10, "gpu")>>
AdverseRows == <<Row(TRUE, 10, "gpu"), Row(FALSE, 4, "unknown")>>
BoundaryRows == <<Row(TRUE, 3, "missing")>>
SignedRows == <<Row(TRUE, 4, "gpu"), Row(TRUE, -7, "missing"),
                Row(FALSE, 1, "unknown"), Row(FALSE, -1, "unknown")>>
RecoveryAdverseRows == <<Row(FALSE, 4, "unknown")>>
RecoverySuccessRows == <<Row(TRUE, 10, "gpu")>>
RowsFor(case, run) ==
  IF case = "Recovery" THEN
    IF run = 2 THEN RecoveryAdverseRows ELSE RecoverySuccessRows
  ELSE IF case = "Success" THEN SuccessRows
  ELSE IF case = "Adverse" THEN AdverseRows
  ELSE IF case = "Signed" THEN SignedRows
  ELSE BoundaryRows
MaxRuns(case) == IF case = "Recovery" THEN 3 ELSE 1

VARIABLES phase, attempt, cursor, stagedKnown, stagedUnknown, stagedTotal,
          stagedCount, stagedMissing, visibleKnown, visibleUnknown,
          visibleTotal, visibleCount, visibleMissing, visibleAttempt, sawAdverse
vars == <<phase, attempt, cursor, stagedKnown, stagedUnknown, stagedTotal,
          stagedCount, stagedMissing, visibleKnown, visibleUnknown,
          visibleTotal, visibleCount, visibleMissing, visibleAttempt, sawAdverse>>

Init ==
  /\ TestCase \in Cases
  /\ phase = "ready" /\ attempt = 0 /\ cursor = 0
  /\ stagedKnown = 0 /\ stagedUnknown = 0 /\ stagedTotal = 0
  /\ stagedCount = 0 /\ stagedMissing = 0
  /\ visibleKnown = 0 /\ visibleUnknown = 0 /\ visibleTotal = 0
  /\ visibleCount = 0 /\ visibleMissing = 0 /\ visibleAttempt = 0
  /\ sawAdverse = FALSE

StartBatch ==
  /\ phase = "ready" /\ attempt < MaxRuns(TestCase)
  /\ attempt' = attempt + 1 /\ cursor' = 1
  /\ stagedKnown' = 0 /\ stagedUnknown' = 0 /\ stagedTotal' = 0
  /\ stagedCount' = 0 /\ stagedMissing' = 0
  /\ phase' = "collect"
  /\ UNCHANGED <<visibleKnown, visibleUnknown, visibleTotal, visibleCount,
                  visibleMissing, visibleAttempt, sawAdverse>>

Consume ==
  /\ phase = "collect"
  /\ cursor \in 1..Len(RowsFor(TestCase, attempt))
  /\ LET current == RowsFor(TestCase, attempt)[cursor]
     IN /\ stagedKnown' = stagedKnown + IF current.known THEN current.amount ELSE 0
        /\ stagedUnknown' = stagedUnknown + IF current.known THEN 0 ELSE current.amount
        /\ stagedTotal' = stagedTotal + current.amount
        /\ stagedCount' = stagedCount + 1
        /\ stagedMissing' = stagedMissing + IF current.resource = "missing" THEN current.amount ELSE 0
  /\ cursor' = cursor + 1
  /\ UNCHANGED <<phase, attempt, visibleKnown, visibleUnknown, visibleTotal,
                  visibleCount, visibleMissing, visibleAttempt, sawAdverse>>

Publish ==
  /\ phase = "collect" /\ cursor = Len(RowsFor(TestCase, attempt)) + 1
  /\ visibleKnown' = stagedKnown /\ visibleUnknown' = stagedUnknown
  /\ visibleTotal' = stagedTotal /\ visibleCount' = stagedCount
  /\ visibleMissing' = stagedMissing /\ visibleAttempt' = attempt
  /\ sawAdverse' = (sawAdverse \/ (TestCase = "Adverse") \/ (TestCase = "Recovery" /\ attempt = 2))
  /\ phase' = IF attempt = MaxRuns(TestCase) THEN "done" ELSE "ready"
  /\ UNCHANGED <<attempt, cursor, stagedKnown, stagedUnknown, stagedTotal,
                  stagedCount, stagedMissing>>

Next == StartBatch \/ Consume \/ Publish \/ (phase = "done" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in {"ready", "collect", "done"}
  /\ attempt \in 0..3 /\ cursor \in 0..5
  /\ stagedKnown \in (-14)..14 /\ stagedUnknown \in (-14)..14
  /\ stagedTotal \in (-14)..14 /\ stagedCount \in 0..4 /\ stagedMissing \in (-7)..7
  /\ visibleKnown \in (-14)..14 /\ visibleUnknown \in (-14)..14
  /\ visibleTotal \in (-14)..14 /\ visibleCount \in 0..4 /\ visibleMissing \in (-7)..7
  /\ visibleAttempt \in 0..3 /\ sawAdverse \in BOOLEAN
Conservation ==
  /\ stagedTotal = stagedKnown + stagedUnknown
  /\ visibleTotal = visibleKnown + visibleUnknown
NoPartialPublication ==
  /\ (visibleAttempt = 0) => (visibleTotal = 0 /\ visibleCount = 0)
  /\ (visibleAttempt > 0) => (visibleCount > 0)
RecoveryReplacesPrevious ==
  /\ (TestCase = "Recovery" /\ visibleAttempt = 2) =>
       visibleKnown = 0 /\ visibleUnknown = 4 /\ visibleTotal = 4 /\ visibleCount = 1
  /\ (TestCase = "Recovery" /\ visibleAttempt = 3) =>
       sawAdverse /\ visibleKnown = 10 /\ visibleUnknown = 0
         /\ visibleTotal = 10 /\ visibleCount = 1

ReachedSuccess ==
  TestCase = "Success" /\ phase = "done" /\ visibleKnown = 10
    /\ visibleUnknown = 0 /\ visibleTotal = 10 /\ visibleCount = 1
ReachedAdverse ==
  TestCase = "Adverse" /\ phase = "done" /\ visibleKnown = 10
    /\ visibleUnknown = 4 /\ visibleTotal = 14 /\ visibleCount = 2
ReachedBoundary ==
  TestCase = "Boundary" /\ phase = "done" /\ visibleTotal = 3
    /\ visibleMissing = 3 /\ visibleCount = 1
ReachedRecovery ==
  TestCase = "Recovery" /\ phase = "done" /\ sawAdverse
    /\ visibleAttempt = 3 /\ visibleKnown = 10 /\ visibleUnknown = 0
    /\ visibleTotal = 10 /\ visibleCount = 1
SignedPublicationCorrect ==
  (TestCase = "Signed" /\ phase = "done") =>
    (visibleAttempt = 1 /\ visibleKnown = -3 /\ visibleUnknown = 0
      /\ visibleTotal = -3 /\ visibleCount = 4 /\ visibleMissing = -7)
ReachedSigned == TestCase = "Signed" /\ phase = "done" /\ SignedPublicationCorrect
NotReachedSigned == ~ReachedSigned
NotReachedHappy == ~ReachedSuccess
NotReachedAdverse == ~ReachedAdverse
NotReachedBoundary == ~ReachedBoundary
NotReachedRecovery == ~ReachedRecovery
====
