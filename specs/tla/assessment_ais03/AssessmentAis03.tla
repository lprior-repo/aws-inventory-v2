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
NextAccount ==
    /\ phase = "accepted" /\ Cardinality(seen) = 1
    /\ account' \in Accounts \ seen /\ valid' \in BOOLEAN /\ phase' = "input"
    /\ UNCHANGED <<id, seen, decoded>>
Finished == (phase = "rejected" \/ (phase = "accepted" /\ seen = Accounts)) /\ UNCHANGED vars
Next == DecodeValid \/ DecodeInvalid \/ NextAccount \/ Finished
Spec == Init /\ [][Next]_vars
TypeOK == /\ phase \in Phases /\ account \in Accounts /\ valid \in BOOLEAN
          /\ seen \subseteq Accounts /\ decoded \subseteq Accounts \X {id}
AccountIsolation == decoded = (seen \X {id}) /\ Cardinality(decoded) = Cardinality(seen)
RejectIsAtomic == phase = "rejected" => account \notin seen /\ <<account,id>> \notin decoded
AcceptedIdentity == phase = "accepted" => <<account,id>> \in decoded
NotReachedHappy == ~(phase = "accepted" /\ Cardinality(decoded) = 2)
NotReachedFailure == ~(phase = "rejected" /\ ~valid /\ Cardinality(decoded) = 1)
NotReachedEdge == ~(phase = "accepted" /\ account = "123456789012" /\ id = "same-name")
====
