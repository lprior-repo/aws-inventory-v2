---- MODULE AssessmentOwnership ----
EXTENDS Naturals

CONSTANT Mode

Scenarios == {"happy", "failure", "edge", "negative"}
Modes == Scenarios \cup {"all"}
ASSUME Mode \in Modes
Owners == {"none", "directory", "tag", "override"}
CandidateOwners == Owners \ {"none"}
Coverages == {"complete", "failed", "unobserved", "partial"}
Phases == {"ready", "adverse", "done"}
Publications == {"empty", "assigned", "unknown", "unowned", "conflicting", "not-assigned"}

VARIABLES scenario, arrival, hasOverride, overrideRank, overrideOwner,
          hasTag, tagRank, tagOwner, hasConflict, tagCoverage, assignmentPermitted, adverseRead,
          phase, selectedOwner, selectedRank, lowerOwner, lowerRank, lowerVisible,
          publishedStatus, publishedOwner, negative

vars == <<scenario, arrival, hasOverride, overrideRank, overrideOwner,
          hasTag, tagRank, tagOwner, hasConflict, tagCoverage,
          assignmentPermitted, adverseRead, phase, selectedOwner, selectedRank,
          lowerOwner, lowerRank, lowerVisible, publishedStatus, publishedOwner,
          negative>>

StableInputIdentity ==
  /\ scenario' = scenario
  /\ arrival' = arrival
  /\ hasOverride' = hasOverride
  /\ overrideRank' = overrideRank
  /\ overrideOwner' = overrideOwner
  /\ hasTag' = hasTag
  /\ tagRank' = tagRank
  /\ tagOwner' = tagOwner
  /\ hasConflict' = hasConflict
  /\ assignmentPermitted' = assignmentPermitted
  /\ adverseRead' = adverseRead

StableOutputs ==
  /\ phase' = phase
  /\ selectedOwner' = selectedOwner
  /\ selectedRank' = selectedRank
  /\ lowerOwner' = lowerOwner
  /\ lowerRank' = lowerRank
  /\ lowerVisible' = lowerVisible
  /\ publishedStatus' = publishedStatus
  /\ publishedOwner' = publishedOwner
  /\ negative' = negative

OverrideWins ==
  hasOverride /\ (~hasTag \/ overrideRank <= tagRank)

\* Internal candidate selection only: "selected" is not public Assigned.
DirectStatus(coverage) ==
  IF OverrideWins THEN "selected"
  ELSE IF hasConflict THEN "conflicting"
  ELSE IF coverage # "complete" THEN "unknown"
  ELSE IF hasTag THEN "selected"
  ELSE "unowned"

\* Exact input-driven counterpart of operational_owner_status_code.
OwnerResolution(hasOwner, complete, conflictFlag, permitted) ==
  IF ~permitted THEN "not-assigned"
  ELSE IF conflictFlag THEN "conflicting"
  ELSE IF hasOwner THEN "assigned"
  ELSE IF complete THEN "unowned"
  ELSE "unknown"

\* u03 finalizes evidence before shared suppression; OperationalOwner maps that outcome.
OperationalStatus(coverage) ==
  LET direct == DirectStatus(coverage)
  IN IF coverage # "complete" THEN "unknown"
     ELSE IF direct = "selected" THEN OwnerResolution(TRUE, TRUE, FALSE, assignmentPermitted)
     ELSE IF direct = "conflicting" THEN OwnerResolution(FALSE, FALSE, TRUE, assignmentPermitted)
     ELSE IF direct = "unowned" THEN OwnerResolution(FALSE, TRUE, FALSE, assignmentPermitted)
     ELSE "unknown"

SelectedOwner(coverage) ==
  IF OperationalStatus(coverage) # "assigned" THEN "none"
  ELSE IF OverrideWins THEN overrideOwner
  ELSE tagOwner

SelectedRank(coverage) ==
  IF SelectedOwner(coverage) = "none" THEN 0
  ELSE IF OverrideWins THEN overrideRank
  ELSE tagRank

LowerVisible(coverage) ==
  OperationalStatus(coverage) = "assigned" /\
    ((OverrideWins /\ hasTag /\ overrideRank < tagRank) \/
     (~OverrideWins /\ hasOverride /\ tagRank < overrideRank))

LowerOwner(coverage) ==
  IF ~LowerVisible(coverage) THEN "none"
  ELSE IF OverrideWins THEN tagOwner
  ELSE overrideOwner

LowerRank(coverage) ==
  IF ~LowerVisible(coverage) THEN 0
  ELSE IF OverrideWins THEN tagRank
  ELSE overrideRank

Decision(coverage) ==
  [status |-> OperationalStatus(coverage),
   owner |-> SelectedOwner(coverage),
   rank |-> SelectedRank(coverage),
   lowerOwner |-> LowerOwner(coverage),
   lowerRank |-> LowerRank(coverage),
   lowerVisible |-> LowerVisible(coverage),
   negative |-> OperationalStatus(coverage) = "unowned"]

Init ==
  /\ scenario \in Scenarios
  /\ Mode = "all" \/ Mode = scenario
  /\ arrival \in 1..2
  /\ hasOverride \in BOOLEAN
  /\ overrideRank \in 0..3
  /\ overrideOwner \in CandidateOwners
  /\ hasTag \in BOOLEAN
  /\ tagRank \in 0..3
  /\ tagOwner \in CandidateOwners
  /\ hasConflict \in BOOLEAN
  /\ tagCoverage \in Coverages
  /\ assignmentPermitted \in BOOLEAN
  /\ adverseRead \in BOOLEAN
  /\ phase = "ready"
  /\ selectedOwner = "none"
  /\ selectedRank = 0
  /\ lowerOwner = "none"
  /\ lowerRank = 0
  /\ lowerVisible = FALSE
  /\ publishedStatus = "empty"
  /\ publishedOwner = "none"
  /\ negative = FALSE

ResolveOwner ==
  LET d == Decision(tagCoverage)
  IN /\ phase = "ready"
     /\ StableInputIdentity
     /\ tagCoverage' = tagCoverage
     /\ phase' = IF adverseRead /\ d.status = "assigned" THEN "adverse" ELSE "done"
     /\ selectedOwner' = d.owner
     /\ selectedRank' = d.rank
     /\ lowerOwner' = d.lowerOwner
     /\ lowerRank' = d.lowerRank
     /\ lowerVisible' = d.lowerVisible
     /\ publishedStatus' = d.status
     /\ publishedOwner' = d.owner
     /\ negative' = d.negative

\* The adverse read follows a valid publication on the same slot and recomputes
\* through the same input-driven decision; it never installs a hardcoded result.
FailTagRead ==
  LET d == Decision("failed")
  IN /\ phase = "adverse"
     /\ publishedStatus = "assigned"
     /\ StableInputIdentity
     /\ tagCoverage' = "failed"
     /\ phase' = "done"
     /\ selectedOwner' = d.owner
     /\ selectedRank' = d.rank
     /\ lowerOwner' = d.lowerOwner
     /\ lowerRank' = d.lowerRank
     /\ lowerVisible' = d.lowerVisible
     /\ publishedStatus' = d.status
     /\ publishedOwner' = d.owner
     /\ negative' = d.negative

Finish ==
  /\ phase = "done"
  /\ StableInputIdentity
  /\ tagCoverage' = tagCoverage
  /\ StableOutputs
Next == ResolveOwner \/ FailTagRead \/ Finish
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ scenario \in Scenarios
  /\ arrival \in 1..2
  /\ hasOverride \in BOOLEAN
  /\ overrideRank \in 0..3
  /\ overrideOwner \in CandidateOwners
  /\ hasTag \in BOOLEAN
  /\ tagRank \in 0..3
  /\ tagOwner \in CandidateOwners
  /\ hasConflict \in BOOLEAN
  /\ tagCoverage \in Coverages
  /\ assignmentPermitted \in BOOLEAN
  /\ adverseRead \in BOOLEAN
  /\ phase \in Phases
  /\ selectedOwner \in Owners
  /\ selectedRank \in 0..3
  /\ lowerOwner \in Owners
  /\ lowerRank \in 0..3
  /\ lowerVisible \in BOOLEAN
  /\ publishedStatus \in Publications
  /\ publishedOwner \in Owners
  /\ negative \in BOOLEAN

NoPrematureDecision ==
  phase = "ready" =>
    /\ selectedOwner = "none"
    /\ publishedStatus = "empty"
    /\ publishedOwner = "none"
    /\ ~negative

PublicationMatchesDecision ==
  LET d == Decision(tagCoverage)
  IN phase = "ready" \/
     (/\ publishedStatus = d.status
      /\ publishedOwner = d.owner
      /\ selectedOwner = d.owner
      /\ selectedRank = d.rank
      /\ lowerOwner = d.lowerOwner
      /\ lowerRank = d.lowerRank
      /\ lowerVisible = d.lowerVisible
      /\ negative = d.negative)

AdverseFollowsValid == phase = "adverse" => publishedStatus = "assigned"

Grounded ==
  /\ publishedStatus = "assigned" =>
        /\ publishedOwner = selectedOwner
        /\ selectedOwner # "none"
        /\ ~negative
  /\ publishedStatus \in {"unknown", "unowned", "conflicting", "not-assigned"} =>
        /\ publishedOwner = "none"
        /\ selectedOwner = "none"
  /\ publishedStatus = "unowned" => tagCoverage = "complete" /\ negative
  /\ negative => publishedStatus = "unowned"

NoStaleSuccess ==
  tagCoverage # "complete" => publishedStatus # "assigned"
NoFalseNegative == negative => tagCoverage = "complete"
PrecedenceIndependent ==
  phase = "done" /\ OverrideWins /\ publishedStatus = "assigned" =>
    /\ selectedOwner = overrideOwner
    /\ selectedRank = overrideRank
    /\ publishedOwner = overrideOwner

ReachedHappy ==
  /\ scenario = "happy"
  /\ phase = "done"
  /\ OverrideWins
  /\ hasTag
  /\ overrideRank < tagRank
  /\ publishedStatus = "assigned"
  /\ selectedOwner = overrideOwner
  /\ publishedOwner = overrideOwner

ReachedFailure ==
  /\ scenario = "failure"
  /\ phase = "done"
  /\ adverseRead
  /\ tagCoverage = "failed"
  /\ ~OverrideWins
  /\ publishedStatus = "unknown"
  /\ publishedOwner = "none"
  /\ selectedOwner = "none"
  /\ ~negative

OverrideFailureFinalized ==
  /\ scenario = "failure"
  /\ phase = "done"
  /\ adverseRead
  /\ tagCoverage = "failed"
  /\ OverrideWins
  /\ ~hasTag
  /\ overrideRank < tagRank
  /\ DirectStatus(tagCoverage) = "selected"
  /\ publishedStatus = "unknown"
  /\ publishedOwner = "none"
  /\ selectedOwner = "none"
  /\ ~negative

ReachedOverrideFailurePermitted ==
  OverrideFailureFinalized /\ assignmentPermitted

ReachedOverrideFailureNotPermitted ==
  OverrideFailureFinalized /\ ~assignmentPermitted

ReachedEdge ==
  /\ scenario = "edge"
  /\ phase = "done"
  /\ OverrideWins
  /\ hasTag
  /\ overrideRank < tagRank
  /\ publishedStatus = "assigned"
  /\ lowerVisible
  /\ lowerOwner = tagOwner
  /\ lowerRank = tagRank
  /\ selectedRank < lowerRank

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedOverrideFailurePermitted == ~ReachedOverrideFailurePermitted
NotReachedOverrideFailureNotPermitted == ~ReachedOverrideFailureNotPermitted
NotReachedEdge == ~ReachedEdge
====
