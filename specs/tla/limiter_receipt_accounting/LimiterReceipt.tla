---- MODULE LimiterReceipt ----
\* Bounded abstraction of one-shot admission in engine limiter admission.rs and retry.rs.
\* Local acquisition plus start is collapsed into Admit; there is one shared service.
\* Cooldown transition is abstract, not a clock or throttle feedback model.
\* Invocation is polling the submitted operation, not a request sent on the wire.
\* No retries, liveness claim, or independent service modeling.

EXTENDS Naturals, FiniteSets

CONSTANTS Leak, NoSplit
Requests == {1, 2, 3}
Buckets == {1, 2}
Bucket(r) == IF r = 3 THEN 2 ELSE 1
ServiceCap == 2
VARIABLES phase, service, local, cooling, admitted, invoked
vars == <<phase, service, local, cooling, admitted, invoked>>

Init ==
    /\ phase = [r \in Requests |-> "waiting"]
    /\ service = {} /\ local = {} /\ cooling = {}
    /\ admitted = {} /\ invoked = {}

AcquireService(r) ==
    /\ phase[r] = "waiting"
    /\ Bucket(r) \notin cooling
    /\ Cardinality(service) < ServiceCap
    /\ phase' = [phase EXCEPT ![r] = "service"]
    /\ service' = service \cup {r}
    /\ UNCHANGED <<local, cooling, admitted, invoked>>

Admit(r) ==
    /\ phase[r] = "service"
    /\ Bucket(r) \notin cooling
    /\ ~\E x \in local : Bucket(x) = Bucket(r)
    /\ phase' = [phase EXCEPT ![r] = "admitted"]
    /\ local' = local \cup {r}
    /\ admitted' = admitted \cup {r}
    /\ UNCHANGED <<service, cooling, invoked>>

Invoke(r) ==
    /\ phase[r] = "admitted"
    /\ phase' = [phase EXCEPT ![r] = "invoked"]
    /\ invoked' = invoked \cup {r}
    /\ UNCHANGED <<service, local, cooling, admitted>>

Release(r, result) ==
    /\ phase' = [phase EXCEPT ![r] = result]
    /\ service' = IF Leak /\ result = "cancelled" /\ phase[r] = "service"
                  THEN service ELSE service \ {r}
    /\ local' = local \ {r}
    /\ UNCHANGED <<cooling, admitted, invoked>>

Cancel(r) ==
    /\ phase[r] \in {"waiting", "service", "admitted", "invoked"}
    /\ Release(r, "cancelled")

Finish(r) == phase[r] = "invoked" /\ Release(r, "done")

LostEligibility(r) ==
    /\ phase[r] = "service" /\ Bucket(r) \in cooling
    /\ Release(r, "waiting")

ToggleCooldown(b) ==
    /\ cooling' = IF b \in cooling THEN cooling \ {b} ELSE cooling \cup {b}
    /\ UNCHANGED <<phase, service, local, admitted, invoked>>

Next ==
    \/ \E r \in Requests : AcquireService(r) \/ Admit(r) \/ Invoke(r)
                         \/ Cancel(r) \/ Finish(r) \/ LostEligibility(r)
    \/ \E b \in Buckets : ToggleCooldown(b)
Spec == Init /\ [][Next]_vars

PermitAccounting ==
    /\ service = {r \in Requests : phase[r] \in {"service", "admitted", "invoked"}}
    /\ local = {r \in Requests : phase[r] \in {"admitted", "invoked"}}
    /\ Cardinality(service) <= ServiceCap
    /\ \A b \in Buckets : Cardinality({r \in local : Bucket(r) = b}) <= 1

ReceiptAccounting ==
    /\ invoked \subseteq admitted
    /\ \A r \in Requests :
        /\ (r \in invoked => phase[r] \in {"invoked", "done", "cancelled"})
        /\ (phase[r] \in {"admitted", "invoked", "done"} => r \in admitted)
    /\ (NoSplit => invoked = admitted)

NoCancelledAdmittedWithoutInvocation ==
    ~\E r \in Requests : phase[r] = "cancelled" /\ r \in (admitted \ invoked)
====
