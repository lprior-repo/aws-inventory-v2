---- MODULE AccountBarrier ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS LoseNotify, ForgetUnknown, CoupleTimeout, IgnoreFlushError
VARIABLES delivery, poison, seen, epoch, phase, result, proof, collection, verdict, atTimeout

Jobs == 1..3
Tracked == 1..2
Receipt == {"Committed", "Rejected", "Ambiguous", "Aborted"}
DeliveryPhase == {"Absent", "Accepted"} \cup Receipt \cup {"Settled"}
WaitPhase == {"Idle", "Sample", "Sleep", "Result"}
WaitResult == {"None", "Quiet", "Unknown", "Timeout", "CallerDropped"}
Verdict == {"None", "Collected", "CollectError", "FlushError"}
vars == <<delivery, poison, seen, epoch, phase, result, proof, collection, verdict, atTimeout>>

InFlight == {j \in Tracked : delivery[j] \in {"Accepted"} \cup Receipt}

Init ==
    /\ delivery = [j \in Jobs |-> "Absent"]
    /\ poison = FALSE
    /\ seen = {}
    /\ epoch = 0
    /\ phase = "Idle"
    /\ result = "None"
    /\ proof = 0
    /\ collection = "None"
    /\ verdict = "None"
    /\ atTimeout = {}

Accept(j) ==
    /\ delivery[j] = "Absent"
    /\ j \notin Tracked \/ collection = "None"
    /\ delivery' = [delivery EXCEPT ![j] = "Accepted"]
    /\ UNCHANGED <<poison, seen, epoch, phase, result, proof, collection, verdict, atTimeout>>

Report(j, receipt) ==
    /\ delivery[j] = "Accepted"
    /\ delivery' = [delivery EXCEPT ![j] = receipt]
    /\ seen' = IF j \in Tracked /\ receipt \in {"Ambiguous", "Aborted"}
               THEN seen \cup {j} ELSE seen
    /\ poison' = IF ForgetUnknown THEN poison ELSE poison \/ seen' # {}
    /\ UNCHANGED <<epoch, phase, result, proof, collection, verdict, atTimeout>>

Settle(j) ==
    /\ delivery[j] \in Receipt
    /\ delivery' = [delivery EXCEPT ![j] = "Settled"]
    /\ epoch' = IF j \in Tracked THEN epoch + 1 ELSE epoch
    /\ UNCHANGED <<poison, seen, phase, result, proof, collection, verdict, atTimeout>>

Begin(c) ==
    /\ phase = "Idle"
    /\ collection = "None"
    /\ collection' = c
    /\ phase' = "Sample"
    /\ proof' = epoch
    /\ UNCHANGED <<delivery, poison, seen, epoch, result, verdict, atTimeout>>

Inspect ==
    /\ phase = "Sample"
    /\ IF InFlight = {}
       THEN /\ phase' = "Result"
            /\ result' = IF poison THEN "Unknown" ELSE "Quiet"
       ELSE /\ phase' = "Sleep"
            /\ UNCHANGED result
    /\ UNCHANGED <<delivery, poison, seen, epoch, proof, collection, verdict, atTimeout>>

Wake ==
    /\ phase = "Sleep"
    /\ proof # epoch
    /\ ~LoseNotify
    /\ phase' = "Sample"
    /\ proof' = epoch
    /\ UNCHANGED <<delivery, poison, seen, epoch, result, collection, verdict, atTimeout>>

Timeout ==
    /\ phase = "Sleep"
    /\ proof = epoch \/ LoseNotify
    /\ phase' = "Result"
    /\ result' = "Timeout"
    /\ delivery' = IF CoupleTimeout
                   THEN [j \in Jobs |-> IF j \in InFlight THEN "Settled" ELSE delivery[j]]
                   ELSE delivery
    /\ atTimeout' = InFlight
    /\ UNCHANGED <<poison, seen, epoch, proof, collection, verdict>>

DropWait ==
    /\ phase \in {"Sample", "Sleep"}
    /\ phase' = "Result"
    /\ result' = "CallerDropped"
    /\ UNCHANGED <<delivery, poison, seen, epoch, proof, collection, verdict, atTimeout>>

Publish ==
    /\ phase = "Result"
    /\ verdict = "None"
    /\ result # "CallerDropped"
    /\ verdict' = IF result = "Quiet" \/ IgnoreFlushError THEN collection ELSE "FlushError"
    /\ UNCHANGED <<delivery, poison, seen, epoch, phase, result, proof, collection, atTimeout>>

Next == \/ \E j \in Jobs : Accept(j) \/ Settle(j) \/ \E r \in Receipt : Report(j,r)
        \/ \E c \in {"Collected", "CollectError"} : Begin(c)
        \/ Inspect \/ Wake \/ Timeout \/ DropWait \/ Publish
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ delivery \in [Jobs -> DeliveryPhase]
    /\ poison \in BOOLEAN
    /\ seen \subseteq Tracked
    /\ epoch \in 0..2
    /\ phase \in WaitPhase
    /\ result \in WaitResult
    /\ proof \in 0..2
    /\ collection \in {"None", "Collected", "CollectError"}
    /\ verdict \in Verdict
    /\ atTimeout \subseteq Tracked
QuietIsKnown == result = "Quiet" => InFlight = {} /\ seen = {}
UnknownSticks == seen # {} => poison
NotificationRetained == phase = "Sleep" /\ proof # epoch => ENABLED Wake
WaitDoesNotSettle == [][~(Timeout \/ DropWait) \/ UNCHANGED delivery]_vars
PublishPrecedence ==
    /\ verdict \in {"Collected", "CollectError"} => result = "Quiet" /\ verdict = collection
    /\ verdict = "FlushError" => result \in {"Unknown", "Timeout"}
NotReachedNonTarget == ~(result = "Quiet" /\ delivery[3] = "Accepted" /\ delivery[1] = "Settled")
NotReachedBackendAfterTimeout == ~(result = "Timeout" /\ 1 \in atTimeout /\ delivery[1] = "Settled")
NotReachedFlushBeatsCollectError == ~(verdict = "FlushError" /\ collection = "CollectError")
EmitInspectReceipts == [][~Inspect \/ Print(<<"BarrierInspect", Cardinality(InFlight), poison, delivery[3] = "Accepted", IF phase' = "Sleep" THEN "Pending" ELSE result'>>, TRUE)]_vars
====
