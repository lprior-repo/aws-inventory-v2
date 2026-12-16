---- MODULE AssessmentAis03 ----
EXTENDS Naturals, FiniteSets
VARIABLES phase, account, id, valid, seen, decoded
Accounts == {"123456789012", "123456789013"}
Phases == {"input", "accepted", "rejected"}
vars == <<phase, account, id, valid, seen, decoded>>
Init == /\ phase = "input" /\ account \in Accounts /\ id = "same-name"
        /\ valid \in BOOLEAN /\ seen = {} /\ decoded = {}
DecodeValid == /\ phase = "input" /\ valid
              /\ phase' = "accepted" /\ seen' = seen \cup {account}
              /\ decoded' = decoded \cup {<<account, id>>}
              /\ UNCHANGED <<account, id, valid>>
DecodeInvalid == /\ phase = "input" /\ ~valid
                /\ phase' = "rejected" /\ UNCHANGED <<account, id, valid, seen, decoded>>
Next == DecodeValid \/ DecodeInvalid
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in Phases /\ account \in Accounts /\ valid \in BOOLEAN
          /\ seen \subseteq Accounts /\ decoded \subseteq Accounts \X {id}
AccountIsolation == \A a,b \in Accounts : a # b => <<a,id>> # <<b,id>>
RejectIsAtomic == phase = "rejected" => decoded = {} /\ seen = {}
AcceptedIdentity == phase = "accepted" => decoded = {<<account,id>>}
NotReachedHappy == ~(phase = "accepted" /\ Cardinality(seen) = 1)
NotReachedFailure == ~(phase = "rejected" /\ ~valid)
NotReachedEdge == ~(phase = "accepted" /\ account = "123456789012" /\ id = "same-name")
====
