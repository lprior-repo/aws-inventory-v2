---- MODULE AssessmentAii23 ----
EXTENDS FiniteSets, Naturals
CONSTANTS MaxAttempts
ASSUME MaxAttempts = 3
VARIABLES phase, attempt, supplied, readOk, parseOk, inventoryComplete,
          coverage, declarations, source, published, stale, sawFailure
vars == <<phase, attempt, supplied, readOk, parseOk, inventoryComplete,
          coverage, declarations, source, published, stale, sawFailure>>
Coverages == {"unobserved", "failed", "partial", "complete"}
Init ==
  /\ phase = "ready"
  /\ attempt = 0
  /\ supplied = FALSE
  /\ readOk = FALSE
  /\ parseOk = FALSE
  /\ inventoryComplete = FALSE
  /\ coverage = "unobserved"
  /\ declarations = {}
  /\ source = "none"
  /\ published = FALSE
  /\ stale = FALSE
  /\ sawFailure = FALSE
BeginValid ==
  /\ phase = "ready"
  /\ attempt < MaxAttempts
  /\ phase' = "read"
  /\ attempt' = attempt + 1
  /\ supplied' = TRUE
  /\ readOk' = TRUE
  /\ parseOk' = TRUE
  /\ inventoryComplete' = TRUE
  /\ coverage' = "unobserved"
  /\ declarations' = {}
  /\ source' = "none"
  /\ published' = FALSE
  /\ stale' = IF coverage \in {"complete", "partial"} THEN TRUE ELSE FALSE
  /\ UNCHANGED sawFailure
BeginPartial ==
  /\ phase = "ready"
  /\ attempt < MaxAttempts
  /\ phase' = "read"
  /\ attempt' = attempt + 1
  /\ supplied' = TRUE
  /\ readOk' = TRUE
  /\ parseOk' = TRUE
  /\ inventoryComplete' = FALSE
  /\ coverage' = "unobserved"
  /\ declarations' = {}
  /\ source' = "none"
  /\ published' = FALSE
  /\ stale' = IF coverage \in {"complete", "partial"} THEN TRUE ELSE FALSE
  /\ UNCHANGED sawFailure
BeginMalformed ==
  /\ phase = "ready"
  /\ attempt < MaxAttempts
  /\ phase' = "read"
  /\ attempt' = attempt + 1
  /\ supplied' = TRUE
  /\ readOk' = TRUE
  /\ parseOk' = FALSE
  /\ inventoryComplete' = FALSE
  /\ coverage' = "unobserved"
  /\ declarations' = {}
  /\ source' = "none"
  /\ published' = FALSE
  /\ stale' = IF coverage \in {"complete", "partial"} THEN TRUE ELSE FALSE
  /\ UNCHANGED sawFailure
BeginReadFailure ==
  /\ phase = "ready"
  /\ attempt < MaxAttempts
  /\ phase' = "read"
  /\ attempt' = attempt + 1
  /\ supplied' = TRUE
  /\ readOk' = FALSE
  /\ parseOk' = FALSE
  /\ inventoryComplete' = FALSE
  /\ coverage' = "unobserved"
  /\ declarations' = {}
  /\ source' = "none"
  /\ published' = FALSE
  /\ stale' = IF coverage \in {"complete", "partial"} THEN TRUE ELSE FALSE
  /\ UNCHANGED sawFailure
BeginAbsent ==
  /\ phase = "ready"
  /\ attempt < MaxAttempts
  /\ phase' = "read"
  /\ attempt' = attempt + 1
  /\ supplied' = FALSE
  /\ readOk' = FALSE
  /\ parseOk' = FALSE
  /\ inventoryComplete' = FALSE
  /\ coverage' = "unobserved"
  /\ declarations' = {}
  /\ source' = "none"
  /\ published' = FALSE
  /\ stale' = IF coverage \in {"complete", "partial"} THEN TRUE ELSE FALSE
  /\ UNCHANGED sawFailure
ReadAbsent ==
  /\ phase = "read"
  /\ ~supplied
  /\ phase' = "ready"
  /\ coverage' = "unobserved"
  /\ declarations' = {}
  /\ source' = "none"
  /\ published' = FALSE
  /\ stale' = FALSE
  /\ UNCHANGED <<attempt, supplied, readOk, parseOk, inventoryComplete, sawFailure>>
ReadFailure ==
  /\ phase = "read"
  /\ supplied
  /\ ~readOk
  /\ phase' = "ready"
  /\ coverage' = "failed"
  /\ declarations' = {}
  /\ source' = "none"
  /\ published' = FALSE
  /\ stale' = FALSE
  /\ sawFailure' = TRUE
  /\ UNCHANGED <<attempt, supplied, readOk, parseOk, inventoryComplete>>
ParseFailure ==
  /\ phase = "read"
  /\ supplied
  /\ readOk
  /\ ~parseOk
  /\ phase' = "ready"
  /\ coverage' = "failed"
  /\ declarations' = {}
  /\ source' = "none"
  /\ published' = FALSE
  /\ stale' = FALSE
  /\ sawFailure' = TRUE
  /\ UNCHANGED <<attempt, supplied, readOk, parseOk, inventoryComplete>>
PublishValid ==
  /\ phase = "read"
  /\ supplied
  /\ readOk
  /\ parseOk
  /\ phase' = "ready"
  /\ coverage' = IF inventoryComplete THEN "complete" ELSE "partial"
  /\ declarations' = {"urn-1", "urn-2"}
  /\ source' = "repo@rev:path"
  /\ published' = TRUE
  /\ stale' = FALSE
  /\ UNCHANGED <<attempt, supplied, readOk, parseOk, inventoryComplete, sawFailure>>
Finish ==
  /\ phase = "ready"
  /\ attempt = MaxAttempts
  /\ coverage \in Coverages
  /\ UNCHANGED vars
Next ==
  \/ BeginValid
  \/ BeginPartial
  \/ BeginMalformed
  \/ BeginReadFailure
  \/ BeginAbsent
  \/ ReadAbsent
  \/ ReadFailure
  \/ ParseFailure
  \/ PublishValid
  \/ Finish
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in {"ready", "read"}
  /\ attempt \in 0..MaxAttempts
  /\ supplied \in BOOLEAN
  /\ readOk \in BOOLEAN
  /\ parseOk \in BOOLEAN
  /\ inventoryComplete \in BOOLEAN
  /\ coverage \in Coverages
  /\ declarations \subseteq {"urn-1", "urn-2"}
  /\ source \in {"none", "repo@rev:path"}
  /\ published \in BOOLEAN
  /\ stale \in BOOLEAN
  /\ sawFailure \in BOOLEAN
FailureHasNoPublication ==
  coverage = "failed" => declarations = {} /\ source = "none" /\ ~published
AbsentIsUnobserved ==
  ~supplied /\ phase = "ready" => coverage = "unobserved" /\ declarations = {} /\ ~published
CompleteRequiresValidInput ==
  coverage = "complete" => supplied /\ readOk /\ parseOk /\ inventoryComplete
      /\ published /\ declarations # {}
PartialIsNotComplete ==
  coverage = "partial" => supplied /\ readOk /\ parseOk /\ ~inventoryComplete /\ published
RecoveryReplacesPriorFailure ==
  coverage = "complete" /\ sawFailure => ~stale /\ declarations = {"urn-1", "urn-2"}
      /\ source = "repo@rev:path"
ExactlyOnePublishedSource ==
  published => source = "repo@rev:path" /\ declarations # {}
ReachedHappy == coverage = "complete" /\ declarations = {"urn-1", "urn-2"} /\ published
ReachedFailure == coverage = "failed" /\ declarations = {} /\ ~published
ReachedBoundary == attempt = 1 /\ ~supplied /\ phase = "ready" /\ coverage = "unobserved" /\ ~published
ReachedPartial == coverage = "partial" /\ supplied /\ readOk /\ parseOk /\ ~inventoryComplete /\ published
ReachedRecovery == attempt = 3 /\ sawFailure /\ coverage = "complete" /\ ~stale /\ declarations # {}
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedBoundary == ~ReachedBoundary
NotReachedPartial == ~ReachedPartial
NotReachedRecovery == ~ReachedRecovery
====
