-------------------------- MODULE PgCommitReceipt --------------------------
EXTENDS Naturals
CONSTANTS MaxAttempts, EarlySuccess, RetryLostAck, SkipRollback
VARIABLES phase, attempt, exclusive, tx, staged, durable, status, commitSubmissions
vars == <<phase, attempt, exclusive, tx, staged, durable, status, commitSubmissions>>
Init == /\ phase = "begin" /\ attempt = 1 /\ exclusive \in BOOLEAN
        /\ tx = FALSE /\ staged = FALSE /\ durable = 0
        /\ status = "none" /\ commitSubmissions = 0

Begin == /\ phase = "begin"
         /\ tx' = TRUE /\ phase' = "acquire"
         /\ exclusive' = (exclusive \/ attempt = MaxAttempts)
         /\ UNCHANGED <<attempt, staged, durable, status, commitSubmissions>>
Acquired == /\ phase = "acquire" /\ phase' = "stage"
            /\ UNCHANGED <<attempt, exclusive, tx, staged, durable, status, commitSubmissions>>
StagePartial == /\ phase = "stage" /\ ~staged /\ staged' = TRUE
                /\ UNCHANGED <<phase, attempt, exclusive, tx, durable, status, commitSubmissions>>
Stage == /\ phase = "stage" /\ phase' = "settle"
         /\ staged' = TRUE
         /\ UNCHANGED <<attempt, exclusive, tx, durable, status, commitSubmissions>>
RetrySignal == /\ phase \in {"acquire", "stage", "settle"} /\ ~exclusive
               /\ exclusive' \in (IF phase = "settle" THEN {TRUE} ELSE BOOLEAN)
               /\ phase' = "rollback"
               /\ UNCHANGED <<attempt, tx, staged, durable, status, commitSubmissions>>
Rollback == /\ phase = "rollback"
            /\ phase' = "begin" /\ attempt' = attempt + 1
            /\ staged' = (SkipRollback /\ staged) /\ tx' = SkipRollback
            /\ exclusive' = (exclusive \/ attempt + 1 = MaxAttempts)
            /\ UNCHANGED <<durable, status, commitSubmissions>>
KnownReject == /\ phase \in {"acquire", "stage", "settle"}
               /\ phase' = "end" /\ status' = "reject" /\ tx' = FALSE /\ staged' = FALSE
               /\ UNCHANGED <<attempt, exclusive, durable, commitSubmissions>>
SqlError == /\ phase \in {"begin", "acquire", "stage", "settle", "rollback"}
            /\ phase' = "end" /\ status' = "sqlerror" /\ tx' = FALSE /\ staged' = FALSE
            /\ UNCHANGED <<attempt, exclusive, durable, commitSubmissions>>
SendCommit == /\ phase = "settle" /\ staged
              /\ phase' = "server" /\ commitSubmissions' = commitSubmissions + 1
              /\ UNCHANGED <<attempt, exclusive, tx, staged, durable, status>>
Committed == /\ phase = "server" /\ phase' = "reply" /\ durable' = durable + 1
             /\ tx' = FALSE /\ staged' = FALSE
             /\ UNCHANGED <<attempt, exclusive, status, commitSubmissions>>
Ack == /\ phase = "reply" /\ phase' = "end" /\ status' = "success"
       /\ UNCHANGED <<attempt, exclusive, tx, staged, durable, commitSubmissions>>
Uncertain == /\ phase \in {"server", "reply"}
             /\ phase' = "end" /\ status' = "sqlerror" /\ staged' = FALSE /\ tx' = FALSE
             /\ UNCHANGED <<attempt, exclusive, durable, commitSubmissions>>
UnsafeEarly == /\ EarlySuccess /\ phase = "settle"
               /\ phase' = "end" /\ status' = "success"
               /\ UNCHANGED <<attempt, exclusive, tx, staged, durable, commitSubmissions>>
UnsafeRetry == /\ RetryLostAck /\ phase = "reply" /\ attempt < MaxAttempts
               /\ phase' = "begin" /\ attempt' = attempt + 1
               /\ exclusive' = (exclusive \/ attempt + 1 = MaxAttempts)
               /\ UNCHANGED <<tx, staged, durable, status, commitSubmissions>>
Done == phase = "end" /\ UNCHANGED vars
Next == Begin \/ Acquired \/ StagePartial \/ Stage \/ RetrySignal \/ Rollback \/ KnownReject \/ SqlError \/
        SendCommit \/ Committed \/ Ack \/ Uncertain \/ UnsafeEarly \/ UnsafeRetry \/ Done
Spec == Init /\ [][Next]_vars
RetryStartsClean == phase = "begin" => (~tx /\ ~staged)
AtMostOneCommitSubmission == commitSubmissions <= 1
SuccessKnownDurable == status = "success" => (durable = 1 /\ ~tx /\ ~staged)
RejectedWithoutDurability == status = "reject" => durable = 0
BoundedExclusiveFinal == /\ attempt \in 1..MaxAttempts
                         /\ ((phase # "begin" /\ attempt = MaxAttempts) => exclusive)
LastAttemptUnreachable == attempt < MaxAttempts
NoCommittedButError == ~(status = "sqlerror" /\ durable = 1)
=============================================================================
