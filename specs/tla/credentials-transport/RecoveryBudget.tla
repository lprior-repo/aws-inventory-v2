---- MODULE RecoveryBudget ----
EXTENDS Naturals, FiniteSets

CONSTANTS Budget, RecoveryDelay, MinimumSetup, NamedApiAws, RespectSuffix,
          ReserveMinimum, AllowRepeat
ASSUME /\ Budget \in Nat /\ Budget > 0
       /\ RecoveryDelay \in Nat /\ RecoveryDelay > 0
       /\ MinimumSetup \in Nat /\ MinimumSetup > 0
       /\ NamedApiAws \in BOOLEAN /\ RespectSuffix \in BOOLEAN
       /\ ReserveMinimum \in BOOLEAN /\ AllowRepeat \in BOOLEAN

Phases == {"dns1", "dns1_confirm", "tcp1", "dns2", "dns2_confirm", "tcp2",
           "success", "failure", "timeout"}
Terminal == {"success", "failure", "timeout"}
VARIABLES pc, elapsed, delayCount, reserveAtDecision
vars == <<pc, elapsed, delayCount, reserveAtDecision>>

Init ==
    /\ pc = "dns1"
    /\ elapsed = 0
    /\ delayCount = 0
    /\ reserveAtDecision = FALSE

HostEligible == NamedApiAws \/ ~RespectSuffix
HasReservedBudget ==
    IF ReserveMinimum
    THEN elapsed + RecoveryDelay + MinimumSetup <= Budget
    ELSE elapsed + RecoveryDelay <= Budget
MayDelay == HostEligible /\ (AllowRepeat \/ delayCount = 0) /\ HasReservedBudget

Tick ==
    /\ pc \notin Terminal
    /\ elapsed < Budget
    /\ elapsed' = elapsed + 1
    /\ UNCHANGED <<pc, delayCount, reserveAtDecision>>

DnsPositive ==
    /\ pc \in {"dns1", "dns1_confirm", "dns2", "dns2_confirm"}
    /\ pc' = IF pc \in {"dns1", "dns1_confirm"} THEN "tcp1" ELSE "tcp2"
    /\ UNCHANGED <<elapsed, delayCount, reserveAtDecision>>

DnsNegativeDelayed ==
    /\ pc \in {"dns1", "dns2"}
    /\ MayDelay
    /\ pc' = IF pc = "dns1" THEN "dns1_confirm" ELSE "dns2_confirm"
    /\ elapsed' = elapsed + RecoveryDelay
    /\ delayCount' = delayCount + 1
    /\ reserveAtDecision' = (elapsed + RecoveryDelay + MinimumSetup <= Budget)
DnsNegativeImmediate ==
    /\ pc \in {"dns1", "dns2"}
    /\ ~MayDelay
    /\ pc' = IF pc = "dns1" THEN "dns1_confirm" ELSE "dns2_confirm"
    /\ UNCHANGED <<elapsed, delayCount, reserveAtDecision>>
DnsConfirmFails ==
    /\ pc \in {"dns1_confirm", "dns2_confirm"}
    /\ pc' = "failure"
    /\ UNCHANGED <<elapsed, delayCount, reserveAtDecision>>

TcpSuccess ==
    /\ pc \in {"tcp1", "tcp2"}
    /\ pc' = "success"
    /\ UNCHANGED <<elapsed, delayCount, reserveAtDecision>>

TcpUnreachableDelayed ==
    /\ pc = "tcp1"
    /\ MayDelay
    /\ pc' = "dns2"
    /\ elapsed' = elapsed + RecoveryDelay
    /\ delayCount' = delayCount + 1
    /\ reserveAtDecision' = (elapsed + RecoveryDelay + MinimumSetup <= Budget)
TcpUnreachableImmediate ==
    /\ pc = "tcp1"
    /\ ~MayDelay
    /\ pc' = "dns2"
    /\ UNCHANGED <<elapsed, delayCount, reserveAtDecision>>
Tcp2Unreachable ==
    /\ pc = "tcp2"
    /\ pc' = "failure"
    /\ UNCHANGED <<elapsed, delayCount, reserveAtDecision>>

Deadline ==
    /\ elapsed = Budget
    /\ pc \notin Terminal
    /\ pc' = "timeout"
    /\ UNCHANGED <<elapsed, delayCount, reserveAtDecision>>

Done == pc \in Terminal
Next == \/ Tick
        \/ DnsPositive \/ DnsNegativeDelayed \/ DnsNegativeImmediate \/ DnsConfirmFails
        \/ TcpSuccess \/ TcpUnreachableDelayed \/ TcpUnreachableImmediate \/ Tcp2Unreachable
        \/ Deadline
        \/ Done /\ UNCHANGED vars

TypeOK ==
    /\ pc \in Phases
    /\ elapsed \in 0..Budget
    /\ delayCount \in 0..2
    /\ reserveAtDecision \in BOOLEAN
DeadlineBound == elapsed <= Budget
AtMostOneRecoveryDelay == delayCount <= 1
ReservePreserved == delayCount > 0 => reserveAtDecision
OutOfScopeImmediate == NamedApiAws \/ delayCount = 0

Spec == Init /\ [][Next]_vars
====
