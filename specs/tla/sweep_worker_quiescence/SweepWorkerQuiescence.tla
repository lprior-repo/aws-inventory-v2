----------------------- MODULE SweepWorkerQuiescence -----------------------
EXTENDS Naturals, FiniteSets

CONSTANTS
    Workers,
    Q0,
    S0,
    CancelEnabled,
    RegisterEarly,
    NotifyOnDone

VARIABLES
    pc,
    active,
    done,
    q,
    kids,
    spawns,
    reg,
    notif,
    cancelled

vars == <<pc, active, done, q, kids, spawns, reg, notif, cancelled>>

Capacity == Cardinality(Workers)

Pcs == {"Start", "PreReg", "Lookup", "Process", "Commit", "Notify",
        "Leave", "Sleep", "Reenter", "Exit"}

Counted == {"Start", "PreReg", "Lookup", "Process", "Commit", "Notify", "Leave"}

Terminated == \A w \in Workers : pc[w] = "Exit"

Init ==
    /\ pc = [w \in Workers |-> "Start"]
    /\ active = Capacity
    /\ done = FALSE
    /\ q = Q0
    /\ kids = [w \in Workers |-> 0]
    /\ spawns = S0
    /\ reg = [w \in Workers |-> FALSE]
    /\ notif = [w \in Workers |-> FALSE]
    /\ cancelled = FALSE

Start(w) ==
    /\ pc[w] = "Start"
    /\ pc' = [pc EXCEPT ![w] = "Lookup"]
    /\ reg' = (IF RegisterEarly THEN [reg EXCEPT ![w] = TRUE] ELSE reg)
    /\ UNCHANGED <<active, done, q, kids, spawns, notif, cancelled>>

PreReg(w) ==
    /\ pc[w] = "PreReg"
    /\ pc' = [pc EXCEPT ![w] = "Leave"]
    /\ reg' = [reg EXCEPT ![w] = TRUE]
    /\ UNCHANGED <<active, done, q, kids, spawns, notif, cancelled>>

Claim(w) ==
    /\ pc[w] = "Lookup"
    /\ ~cancelled
    /\ q > 0
    /\ q' = q - 1
    /\ pc' = [pc EXCEPT ![w] = "Process"]
    /\ UNCHANGED <<active, done, kids, spawns, reg, notif, cancelled>>

EmptyLookup(w) ==
    /\ pc[w] = "Lookup"
    /\ (cancelled \/ q = 0)
    /\ pc' = [pc EXCEPT ![w] = IF RegisterEarly THEN "Leave" ELSE "PreReg"]
    /\ UNCHANGED <<active, done, q, kids, spawns, reg, notif, cancelled>>

Process(w) ==
    /\ pc[w] = "Process"
    /\ \E k \in {0, 1} :
          /\ k <= spawns
          /\ kids' = [kids EXCEPT ![w] = k]
          /\ spawns' = spawns - k
    /\ pc' = [pc EXCEPT ![w] = "Commit"]
    /\ UNCHANGED <<active, done, q, reg, notif, cancelled>>

Commit(w) ==
    /\ pc[w] = "Commit"
    /\ q' = q + kids[w]
    /\ kids' = [kids EXCEPT ![w] = 0]
    /\ pc' = [pc EXCEPT ![w] = IF kids[w] > 0 THEN "Notify" ELSE "Lookup"]
    /\ UNCHANGED <<active, done, spawns, reg, notif, cancelled>>

Notify(w) ==
    /\ pc[w] = "Notify"
    /\ notif' = [v \in Workers |-> notif[v] \/ reg[v]]
    /\ reg' = [v \in Workers |-> FALSE]
    /\ pc' = [pc EXCEPT ![w] = "Lookup"]
    /\ UNCHANGED <<active, done, q, kids, spawns, cancelled>>

Leave(w) ==
    /\ pc[w] = "Leave"
    /\ active' = active - 1
    /\ done' = (active = 1)
    /\ pc' = [pc EXCEPT ![w] = IF active = 1 THEN "Exit" ELSE "Sleep"]
    /\ reg' = (IF (active = 1 /\ NotifyOnDone) THEN [v \in Workers |-> FALSE] ELSE reg)
    /\ notif' = (IF (active = 1 /\ NotifyOnDone)
                    THEN [v \in Workers |-> notif[v] \/ reg[v]]
                    ELSE notif)
    /\ UNCHANGED <<q, kids, spawns, cancelled>>

CancelWake(w) ==
    /\ pc[w] = "Sleep"
    /\ cancelled
    /\ pc' = [pc EXCEPT ![w] = "Exit"]
    /\ reg' = [reg EXCEPT ![w] = FALSE]
    /\ UNCHANGED <<active, done, q, kids, spawns, notif, cancelled>>

NotifyWake(w) ==
    /\ pc[w] = "Sleep"
    /\ ~cancelled
    /\ notif[w]
    /\ pc' = [pc EXCEPT ![w] = "Reenter"]
    /\ notif' = [notif EXCEPT ![w] = FALSE]
    /\ reg' = [reg EXCEPT ![w] = FALSE]
    /\ UNCHANGED <<active, done, q, kids, spawns, cancelled>>

ReenterDone(w) ==
    /\ pc[w] = "Reenter"
    /\ done
    /\ pc' = [pc EXCEPT ![w] = "Exit"]
    /\ UNCHANGED <<active, done, q, kids, spawns, reg, notif, cancelled>>

ReenterLive(w) ==
    /\ pc[w] = "Reenter"
    /\ ~done
    /\ active' = active + 1
    /\ pc' = [pc EXCEPT ![w] = "Start"]
    /\ UNCHANGED <<done, q, kids, spawns, reg, notif, cancelled>>

CancelAction ==
    /\ CancelEnabled
    /\ ~cancelled
    /\ cancelled' = TRUE
    /\ UNCHANGED <<pc, active, done, q, kids, spawns, reg, notif>>

WorkerStep(w) ==
    \/ Start(w) \/ PreReg(w) \/ Claim(w) \/ EmptyLookup(w)
    \/ Process(w) \/ Commit(w) \/ Notify(w) \/ Leave(w)
    \/ CancelWake(w) \/ NotifyWake(w) \/ ReenterDone(w) \/ ReenterLive(w)

Next ==
    \/ \E w \in Workers : WorkerStep(w)
    \/ CancelAction
    \/ (Terminated /\ UNCHANGED vars)

Fairness == \A w \in Workers : WF_vars(WorkerStep(w))

Spec == Init /\ [][Next]_vars /\ Fairness

TypeOK ==
    /\ pc \in [Workers -> Pcs]
    /\ active \in 0..(Capacity + 1)
    /\ done \in BOOLEAN
    /\ q \in 0..(Q0 + S0)
    /\ kids \in [Workers -> 0..1]
    /\ spawns \in 0..S0
    /\ reg \in [Workers -> BOOLEAN]
    /\ notif \in [Workers -> BOOLEAN]
    /\ cancelled \in BOOLEAN

Bounds == active \in 0..Capacity

CountConsistent == active = Cardinality({w \in Workers : pc[w] \in Counted})

DoneAbsorbing == [][done => done']_vars

DoneImpliesQuiet ==
    done => \A w \in Workers : pc[w] \in {"Sleep", "Exit", "Reenter"}

DoneNoStranded == done => (cancelled \/ q = 0)

NoMissedWakeup ==
    (~cancelled /\ q > 0 /\ ~(\E p \in Workers : pc[p] = "Notify"))
        => \A w \in Workers : (pc[w] = "Sleep" => notif[w])

Termination == <>Terminated

WorkNotStranded ==
    \A w \in Workers :
        [](pc[w] = "Sleep" /\ q > 0 => <>(pc[w] /= "Sleep"))

QueueDrains == [](q > 0 => <>(q = 0))

QuiescentExit == [](q = 0 /\ active = 0 => <>Terminated)

=============================================================================
