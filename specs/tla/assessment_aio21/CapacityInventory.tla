---- MODULE CapacityInventory ----
EXTENDS Integers, FiniteSets

\* Mirrors production capacity projection semantics:
\* - duplicate evidence is deduplicated for per-resource projection counts,
\*   but any duplicateCount > 0 forces the overall outcome to stay Partial;
\* - conflicting duplicate evidence (differing payload) forces the resource to
\*   stay unresolved, marks the totals Partial, and never publishes Complete;
\* - unresolved relationships are retained in the unresolved bucket;
\* - an incomplete scope publishes Partial explicitly, never Complete;
\* - recovery from a conflicting or duplicate census republishes a complete inventory.
CONSTANTS Members, InitialEvidenced, ScopeInitiallyComplete, RelationshipInitiallyResolved,
          ConflictInitially, DuplicateCountInitially

VARIABLES phase, evidenced, projected, unresolved, projectionCounts, totals, outcome,
          scopeComplete, relationshipResolved, conflict, duplicateCount

vars == <<phase, evidenced, projected, unresolved, projectionCounts, totals, outcome,
          scopeComplete, relationshipResolved, conflict, duplicateCount>>

conflictingResources == IF conflict THEN projected ELSE {}

Init ==
  /\ phase = "ready"
  /\ evidenced = InitialEvidenced
  /\ projected = {}
  /\ unresolved = {}
  /\ projectionCounts = [resource \in Members |-> 0]
  /\ totals = 0
  /\ outcome = "Unknown"
  /\ scopeComplete = ScopeInitiallyComplete
  /\ relationshipResolved = RelationshipInitiallyResolved
  /\ conflict = ConflictInitially
  /\ duplicateCount = DuplicateCountInitially

Project ==
  /\ phase = "ready"
  /\ projected' = evidenced \cap Members
  \* identical duplicates are deduplicated: each member counted exactly once
  /\ projectionCounts' = [resource \in Members |->
       IF resource \in projected' THEN 1 ELSE 0]
  /\ unresolved' = (Members \ evidenced) \cup (evidenced \ Members)
       \cup (IF relationshipResolved THEN {} ELSE projected')
       \cup conflictingResources
  /\ totals' = Cardinality(projected')
  /\ outcome' = IF scopeComplete /\ relationshipResolved /\ ~conflict
       /\ duplicateCount = 0 /\ projected' = Members /\ unresolved' = {} THEN "Complete" ELSE "Partial"
  /\ phase' = "projected"
  /\ UNCHANGED <<evidenced, scopeComplete, relationshipResolved, conflict, duplicateCount>>

Recover ==
  /\ phase = "projected"
  /\ conflict' = FALSE
  /\ duplicateCount' = 0
  /\ scopeComplete' = TRUE
  /\ relationshipResolved' = TRUE
  /\ evidenced' = Members
  /\ projected' = Members
  /\ unresolved' = {}
  /\ projectionCounts' = [resource \in Members |-> 1]
  /\ totals' = Cardinality(Members)
  /\ outcome' = "Complete"
  /\ phase' = "published"
  /\ UNCHANGED <<>>

Publish ==
  /\ phase = "projected"
  /\ outcome' = IF scopeComplete /\ relationshipResolved /\ ~conflict
       /\ duplicateCount = 0 /\ projected = Members /\ unresolved = {} THEN "Complete" ELSE "Partial"
  /\ phase' = "published"
  /\ UNCHANGED <<evidenced, projected, unresolved, projectionCounts, totals,
                  scopeComplete, relationshipResolved, conflict, duplicateCount>>

Next == Project \/ Recover \/ Publish
Spec == Init /\ [][Next]_vars
RecoveryNext == Project \/ Recover \/ (phase = "published" /\ UNCHANGED vars)
SpecRecovery == Init /\ [][RecoveryNext]_vars
  /\ WF_vars(Project) /\ WF_vars(Recover)
CompleteNext == Project \/ Publish \/ (phase = "published" /\ UNCHANGED vars)
SpecComplete == Init /\ [][CompleteNext]_vars
  /\ WF_vars(Project) /\ WF_vars(Publish)
EventuallyComplete == <> (phase = "published" /\ outcome = "Complete"
  /\ projected = Members /\ totals = Cardinality(Members) /\ unresolved = {})

NoFalseComplete ==
  outcome = "Complete" =>
    scopeComplete /\ relationshipResolved /\ ~conflict /\ duplicateCount = 0
      /\ projected = Members /\ unresolved = {} /\ totals = Cardinality(Members)

CompleteHasEachResourceOnce ==
  outcome = "Complete" =>
    projected = Members /\ totals = Cardinality(Members)
      /\ \A resource \in Members : projectionCounts[resource] = 1

ProjectionCountsBounded ==
  \A resource \in Members : projectionCounts[resource] \in 0..1

UnresolvedRetained ==
  phase = "published" /\ ~relationshipResolved => projected \subseteq unresolved

ConflictRetained ==
  phase = "published" /\ conflict => conflictingResources \subseteq unresolved
    /\ outcome = "Partial"

DuplicatesCountedOnce ==
  phase = "published" /\ ~conflict => \A resource \in Members :
    (resource \in projected => projectionCounts[resource] = 1)

DuplicatesBlockComplete ==
  duplicateCount > 0 => outcome # "Complete"

PartialIsExplicit ==
  phase = "published" /\ outcome = "Partial" => totals \in Nat

IncompleteNeverPublishesComplete ==
  ~scopeComplete \/ conflict \/ duplicateCount > 0 => outcome # "Complete"

ReachedHappy == phase = "published" /\ outcome = "Complete" /\ Cardinality(Members) = 2
  /\ totals = 2 /\ unresolved = {} /\ \A resource \in Members : projectionCounts[resource] = 1
ReachedFailure == phase = "published" /\ outcome = "Partial" /\ ~relationshipResolved
  /\ "cr-a" \in unresolved /\ Cardinality(projected) = 2
ReachedEdge == phase = "published" /\ outcome = "Partial" /\ ~scopeComplete
  /\ Members = {"cr-a"} /\ InitialEvidenced = {"cr-a", "cr-b"}
  /\ projected = {"cr-a"} /\ "cr-b" \in unresolved
ReachedConflict == phase = "published" /\ outcome = "Partial" /\ conflict
  /\ Members = {"cr-a", "cr-b"} /\ totals = 2
  /\ \A resource \in Members : projectionCounts[resource] = 1
  /\ Members \subseteq unresolved
ReachedRecovery == phase = "published" /\ outcome = "Complete" /\ conflict = FALSE
  /\ Members = {"cr-a", "cr-b"} /\ totals = 2 /\ unresolved = {}
ReachedDuplicate == phase = "published" /\ outcome = "Partial" /\ duplicateCount > 0
  /\ Members = {"cr-a", "cr-b"} /\ projected = Members /\ totals = 2 /\ unresolved = {}
  /\ \A resource \in Members : projectionCounts[resource] = 1
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedConflict == ~ReachedConflict
NotReachedRecovery == ~ReachedRecovery
NotReachedDuplicate == ~ReachedDuplicate
====
