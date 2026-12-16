---- MODULE AssessmentRedaction ----
EXTENDS Naturals
CONSTANT MaxAttempts
VARIABLES phase, current, staged, attempts, costConsent
Private == [id |-> "instance", tag |-> "owner", total |-> "aggregate", cost |-> "amount"]
Old == [summary |-> [total |-> "previous"]]
Allowed == IF costConsent THEN {"total", "cost"} ELSE {"total"}
Public == [summary |-> [k \in Allowed |-> Private[k]]]
Candidates ==
  {[summary |-> [k \in paths |-> Private[k]]] : paths \in SUBSET DOMAIN Private}
    \cup {[summary |-> [total |-> Private.id]], [summary |-> [total |-> Private.tag]]}
vars == <<phase, current, staged, attempts, costConsent>>
Init == /\ phase = "render" /\ current = Old /\ staged = Old /\ attempts = 0
        /\ costConsent \in BOOLEAN
Render ==
  /\ phase = "render" /\ attempts < MaxAttempts /\ attempts' = attempts + 1
  /\ UNCHANGED current
  /\ \/ /\ phase' = "error" /\ UNCHANGED staged
     \/ /\ phase' = "validate" /\ staged' \in Candidates
Validate ==
  /\ phase = "validate"
  /\ UNCHANGED <<attempts, staged>>
  /\ IF DOMAIN staged.summary = Allowed /\ (\A k \in Allowed : staged.summary[k] = Private[k])
     THEN phase' = "shared" /\ current' = staged
     ELSE phase' = "rejected" /\ UNCHANGED current
Failed == phase \in {"error", "rejected"}
Retry ==
  /\ Failed /\ attempts < MaxAttempts /\ phase' = "render"
  /\ UNCHANGED <<current, staged, attempts>>
Finished == phase = "shared" \/ (Failed /\ attempts = MaxAttempts)
Next == (Render \/ Validate \/ Retry \/ (Finished /\ UNCHANGED vars)) /\ UNCHANGED costConsent
Spec == Init /\ [][Next]_vars
TypeOK == /\ attempts \in 0..MaxAttempts /\ staged \in Candidates \cup {Old}
          /\ phase \in {"render", "validate", "error", "rejected", "shared"}
SafeProjection ==
  /\ current = IF phase = "shared" THEN Public ELSE Old
  /\ "id" \notin DOMAIN current.summary /\ "tag" \notin DOMAIN current.summary
  /\ (~costConsent => "cost" \notin DOMAIN current.summary)
  /\ \A k \in DOMAIN current.summary : current.summary[k] \notin {Private.id, Private.tag}
Validated == (phase = "shared" => staged = current) /\ (phase = "rejected" => staged # Public)
ReachedHappy == phase = "shared" /\ current = Public
ReachedFailure == phase = "rejected" /\ staged = [summary |-> [total |-> Private.id]] /\ current = Old
ReachedEdge == phase = "error" /\ attempts = MaxAttempts /\ current = Old
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
