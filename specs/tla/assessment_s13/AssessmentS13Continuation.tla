---- MODULE AssessmentS13Continuation ----
EXTENDS FiniteSets

VARIABLES phase, incomingCursor, done, outgoingTokenPresent,
          outgoingDigestPresent, decision

vars == <<phase, incomingCursor, done, outgoingTokenPresent,
          outgoingDigestPresent, decision>>

IncomingCursors == {"absent", "present"}
Decisions == {"none", "accept", "reject"}

ContinuationShape(terminal, tokenPresent, digestPresent) ==
    terminal # tokenPresent /\ terminal # digestPresent

Init ==
    /\ phase = "ready"
    /\ incomingCursor = "absent"
    /\ done = FALSE
    /\ outgoingTokenPresent = FALSE
    /\ outgoingDigestPresent = FALSE
    /\ decision = "none"

Submit ==
    /\ phase = "ready"
    /\ \E cursor \in IncomingCursors, isDone \in BOOLEAN,
          hasToken \in BOOLEAN, hasDigest \in BOOLEAN:
        /\ incomingCursor' = cursor
        /\ done' = isDone
        /\ outgoingTokenPresent' = hasToken
        /\ outgoingDigestPresent' = hasDigest
        /\ decision' = IF ContinuationShape(isDone, hasToken, hasDigest)
                       THEN "accept" ELSE "reject"
    /\ phase' = "submitted"

Quiesce ==
    /\ phase = "submitted"
    /\ UNCHANGED vars

Next == Submit \/ Quiesce
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"ready", "submitted"}
    /\ incomingCursor \in IncomingCursors
    /\ done \in BOOLEAN
    /\ outgoingTokenPresent \in BOOLEAN
    /\ outgoingDigestPresent \in BOOLEAN
    /\ decision \in Decisions

DecisionMatchesShape ==
    /\ (phase = "ready" => decision = "none")
    /\ (phase = "submitted" =>
         /\ decision \in {"accept", "reject"}
         /\ (decision = "accept" <=>
              IF done THEN ~outgoingTokenPresent /\ ~outgoingDigestPresent
              ELSE outgoingTokenPresent /\ outgoingDigestPresent))

NotReachedAcceptedContinuationWithoutCursor == ~(
    phase = "submitted" /\ incomingCursor = "absent"
    /\ done = FALSE /\ outgoingTokenPresent /\ outgoingDigestPresent
    /\ decision = "accept")

NotReachedAcceptedContinuationWithCursor == ~(
    phase = "submitted" /\ incomingCursor = "present"
    /\ done = FALSE /\ outgoingTokenPresent /\ outgoingDigestPresent
    /\ decision = "accept")

NotReachedAcceptedTerminal == ~(
    phase = "submitted" /\ incomingCursor = "absent"
    /\ done = TRUE /\ ~outgoingTokenPresent /\ ~outgoingDigestPresent
    /\ decision = "accept")

NotReachedAcceptedTerminalWithCursor == ~(
    phase = "submitted" /\ incomingCursor = "present"
    /\ done = TRUE /\ ~outgoingTokenPresent /\ ~outgoingDigestPresent
    /\ decision = "accept")

NotReachedRejectedContinuationWithoutOutputs == ~(
    phase = "submitted" /\ incomingCursor = "absent"
    /\ done = FALSE /\ ~outgoingTokenPresent /\ ~outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedContinuationWithoutOutputsWithCursor == ~(
    phase = "submitted" /\ incomingCursor = "present"
    /\ done = FALSE /\ ~outgoingTokenPresent /\ ~outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedContinuationDigestOnlyWithoutCursor == ~(
    phase = "submitted" /\ incomingCursor = "absent"
    /\ done = FALSE /\ ~outgoingTokenPresent /\ outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedContinuationDigestOnly == ~(
    phase = "submitted" /\ incomingCursor = "present"
    /\ done = FALSE /\ ~outgoingTokenPresent /\ outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedContinuationTokenOnly == ~(
    phase = "submitted" /\ incomingCursor = "absent"
    /\ done = FALSE /\ outgoingTokenPresent /\ ~outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedContinuationTokenOnlyWithCursor == ~(
    phase = "submitted" /\ incomingCursor = "present"
    /\ done = FALSE /\ outgoingTokenPresent /\ ~outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedTerminalDigestOnlyWithoutCursor == ~(
    phase = "submitted" /\ incomingCursor = "absent"
    /\ done = TRUE /\ ~outgoingTokenPresent /\ outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedTerminalDigestOnly == ~(
    phase = "submitted" /\ incomingCursor = "present"
    /\ done = TRUE /\ ~outgoingTokenPresent /\ outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedTerminalTokenOnly == ~(
    phase = "submitted" /\ incomingCursor = "absent"
    /\ done = TRUE /\ outgoingTokenPresent /\ ~outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedTerminalTokenOnlyWithCursor == ~(
    phase = "submitted" /\ incomingCursor = "present"
    /\ done = TRUE /\ outgoingTokenPresent /\ ~outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedTerminalBothOutputsWithoutCursor == ~(
    phase = "submitted" /\ incomingCursor = "absent"
    /\ done = TRUE /\ outgoingTokenPresent /\ outgoingDigestPresent
    /\ decision = "reject")

NotReachedRejectedTerminalBothOutputs == ~(
    phase = "submitted" /\ incomingCursor = "present"
    /\ done = TRUE /\ outgoingTokenPresent /\ outgoingDigestPresent
    /\ decision = "reject")

====
