---- MODULE AssessmentAiq02 ----
EXTENDS Naturals

Phases == {"ready", "accepted", "rejected", "recovered", "boundary"}
Outputs == {"none", "running", "zero"}
NumericValues == {"absent", "present-zero"}
VARIABLES phase, sourcePresent, output, published, unknownField, numeric
vars == <<phase, sourcePresent, output, published, unknownField, numeric>>

Init ==
  /\ phase = "ready"
  /\ sourcePresent = FALSE
  /\ output = "none"
  /\ published = FALSE
  /\ unknownField = FALSE
  /\ numeric = "absent"

Accept ==
  /\ phase = "ready"
  /\ phase' = "accepted"
  /\ sourcePresent' = TRUE
  /\ output' = "running"
  /\ published' = TRUE
  /\ unknownField' = FALSE
  /\ numeric' = "absent"

RejectOmitted ==
  /\ phase \in {"ready", "accepted"}
  /\ phase' = "rejected"
  /\ sourcePresent' = FALSE
  /\ output' = "none"
  /\ published' = FALSE
  /\ unknownField' = FALSE
  /\ numeric' = "absent"

Recover ==
  /\ phase = "rejected"
  /\ phase' = "recovered"
  /\ sourcePresent' = TRUE
  /\ output' = "running"
  /\ published' = TRUE
  /\ unknownField' = FALSE
  /\ numeric' = "absent"

AdditiveField ==
  /\ phase \in {"ready", "accepted", "recovered"}
  /\ phase' = "boundary"
  /\ sourcePresent' = TRUE
  /\ output' = "running"
  /\ published' = TRUE
  /\ unknownField' = TRUE
  /\ numeric' = "absent"
PresentZero ==
  /\ phase \in {"ready", "accepted", "recovered"}
  /\ phase' = "boundary"
  /\ sourcePresent' = TRUE
  /\ output' = "zero"
  /\ published' = TRUE
  /\ unknownField' = FALSE
  /\ numeric' = "present-zero"

Terminal ==
  /\ phase \in {"accepted", "rejected", "recovered", "boundary"}
  /\ UNCHANGED vars

Next == Accept \/ RejectOmitted \/ Recover \/ AdditiveField \/ PresentZero \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ sourcePresent \in BOOLEAN
  /\ output \in Outputs
  /\ published \in BOOLEAN
  /\ unknownField \in BOOLEAN
  /\ numeric \in NumericValues

NoInventedZero == (numeric = "absent" => output # "zero")
NoPublicationAfterOmission == phase = "rejected" => ~published
BoundaryPreservesValueAndFlagsAddition ==
  phase = "boundary" /\ unknownField => published /\ sourcePresent /\ output = "running"
AcceptedValueIsGrounded == published => sourcePresent /\ output # "none"

ReachedHappy == phase = "accepted" /\ published /\ output = "running"
ReachedAdverse == phase = "rejected" /\ ~sourcePresent /\ output = "none" /\ ~published
ReachedRecovery == phase = "recovered" /\ published /\ sourcePresent /\ output = "running"
ReachedBoundary == phase = "boundary" /\ unknownField /\ output = "running" /\ published
ReachedPresentZero == numeric = "present-zero" /\ output = "zero" /\ published
NotReachedHappy == ~ReachedHappy
NotReachedAdverse == ~ReachedAdverse
NotReachedRecovery == ~ReachedRecovery
NotReachedBoundary == ~ReachedBoundary
NotReachedPresentZero == ~ReachedPresentZero
====
