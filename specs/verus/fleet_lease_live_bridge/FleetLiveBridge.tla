---- MODULE FleetLiveBridge ----
EXTENDS FleetLease, FleetLiveBridgeData

BridgeInit ==
    /\ now \in 0..MaxT
    /\ dbUntil \in 0..(MaxT + L)
    /\ dbOwner = NoHost /\ dbEpoch = 0
    /\ hState = [h \in Hosts |-> "Idle"]
    /\ he = [h \in Hosts |-> 0]
    /\ pend = [h \in Hosts |-> FALSE]
    /\ pDL = [h \in Hosts |-> 0]
    /\ hDue = [h \in Hosts |-> 0]
    /\ dDL = [h \in Hosts |-> 0]
    /\ retEp = [h \in Hosts |-> -1]

BridgeNext == UNCHANGED vars
FenceGuardParity == Live = (<<dbUntil, now>> \in FenceLivePairs)
ClaimGuardParity == Live = (<<dbUntil, now>> \in ClaimLivePairs)
====
