---- MODULE RecoveryBridge ----
EXTENDS Naturals, TLC
VARIABLE checked
Lifecycle == INSTANCE ControlJobLifecycle
    WITH Procs <- {TRUE}, Keys <- {TRUE}, MaxSeq <- 1, QueueCap <- 1,
         RetainBound <- 2, MaxAttempt <- 1, MaxEpoch <- 1, AllowDrain <- FALSE,
         epoch <- 0, live <- FALSE, held <- FALSE, accepting <- FALSE,
         st <- 0, fin <- 0, key <- 0, att <- 0, creq <- 0, jep <- 0,
         nextSeq <- 0, lease <- 0, cl <- 0
Init == checked = FALSE
Next ==
    /\ ~checked
    /\ \A cancelled \in BOOLEAN, attempt \in 1..10, budget \in 1..10 :
          LET r == Lifecycle!RecoveryDecision(cancelled, attempt, budget)
          IN PrintT(<<"recovery", cancelled, attempt, budget, r.state, r.event, r.code>>)
    /\ checked' = TRUE
====
