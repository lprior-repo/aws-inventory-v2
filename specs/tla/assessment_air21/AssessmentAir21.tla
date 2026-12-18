---- MODULE AssessmentAir21 ----
EXTENDS FiniteSets, Integers

CONSTANT Scenario
VARIABLES phase, current, temporary, staged, requested, output, fault, failed, failurePrior, targetKind, remote
vars == <<phase, current, temporary, staged, requested, output, fault, failed, failurePrior, targetKind, remote>>
Scenarios == {"success", "write-fail", "rename-fail", "sync-fail", "zero", "overflow", "symlink"}
Phases == {"ready", "planned", "writing", "written", "flushed", "cleanup", "complete", "indeterminate", "rejected"}
CurrentValues == {"old", "new", "empty"}
StageValues == {"none", "partial", "new", "empty"}
Outputs == {"new", "empty", "oversized"}
Faults == {"none", "write", "rename", "sync"}
TargetKinds == {"regular", "symlink"}
MaxBytes == 3
OutputBytes(value) == CASE value = "new" -> 3 [] value = "empty" -> 0 [] OTHER -> 4
PartialWritePreservesPrior == staged = "partial" => current = "old"

Init ==
  /\ Scenario \in Scenarios
  /\ phase = "ready"
  /\ current = "old"
  /\ temporary = FALSE
  /\ staged = "none"
  /\ requested = "none"
  /\ output = "none"
  /\ fault = "none"
  /\ failed = FALSE
  /\ failurePrior = "none"
  /\ targetKind = "regular"
  /\ remote = "sentinel"

ScenarioOutput == CASE Scenario = "zero" -> "empty" [] Scenario = "overflow" -> "oversized" [] OTHER -> "new"
ScenarioFault == CASE Scenario = "write-fail" -> "write" [] Scenario = "rename-fail" -> "rename" [] Scenario = "sync-fail" -> "sync" [] OTHER -> "none"

PlanBounded ==
  /\ phase = "ready"
  /\ ~failed
  /\ Scenario \in {"success", "write-fail", "rename-fail", "sync-fail", "zero", "symlink"}
  /\ OutputBytes(ScenarioOutput) \in 0..MaxBytes
  /\ phase' = "planned"
  /\ requested' = ScenarioOutput
  /\ output' = ScenarioOutput
  /\ fault' = ScenarioFault
  /\ UNCHANGED <<current, temporary, staged, failed, failurePrior, targetKind, remote>>

RejectOversize ==
  /\ phase = "ready"
  /\ ~failed
  /\ Scenario = "overflow"
  /\ OutputBytes("oversized") > MaxBytes
  /\ phase' = "rejected"
  /\ requested' = "oversized"
  /\ output' = "oversized"
  /\ failed' = TRUE
  /\ failurePrior' = current
  /\ UNCHANGED <<current, temporary, staged, fault, targetKind, remote>>

CreateTemporary ==
  /\ phase = "planned"
  /\ ~temporary
  /\ phase' = "writing"
  /\ temporary' = TRUE
  /\ staged' = "none"
  /\ UNCHANGED <<current, requested, output, fault, failed, failurePrior, targetKind, remote>>

WritePrefix ==
  /\ phase = "writing"
  /\ output = "new"
  /\ staged = "none"
  /\ staged' = "partial"
  /\ UNCHANGED <<phase, current, temporary, requested, output, fault, failed, failurePrior, targetKind, remote>>

WriteEmpty ==
  /\ phase = "writing"
  /\ output = "empty"
  /\ staged = "none"
  /\ phase' = "written"
  /\ staged' = "empty"
  /\ UNCHANGED <<current, temporary, requested, output, fault, failed, failurePrior, targetKind, remote>>

WriteFailure ==
  /\ phase = "writing"
  /\ fault = "write"
  /\ staged = "partial"
  /\ phase' = "cleanup"
  /\ UNCHANGED <<current, temporary, staged, requested, output, fault, failed, failurePrior, targetKind, remote>>

WriteComplete ==
  /\ phase = "writing"
  /\ fault # "write"
  /\ staged = "partial"
  /\ phase' = "written"
  /\ staged' = "new"
  /\ UNCHANGED <<current, temporary, requested, output, fault, failed, failurePrior, targetKind, remote>>

FlushSuccess ==
  /\ phase = "written"
  /\ temporary
  /\ staged = output
  /\ phase' = "flushed"
  /\ UNCHANGED <<current, temporary, staged, requested, output, fault, failed, failurePrior, targetKind, remote>>

RetargetApprovedName ==
  /\ phase = "flushed"
  /\ Scenario = "symlink"
  /\ targetKind = "regular"
  /\ targetKind' = "symlink"
  /\ UNCHANGED <<phase, current, temporary, staged, requested, output, fault, failed, failurePrior, remote>>

RenameFailure ==
  /\ phase = "flushed"
  /\ fault = "rename"
  /\ phase' = "cleanup"
  /\ UNCHANGED <<current, temporary, staged, requested, output, fault, failed, failurePrior, targetKind, remote>>

SymlinkRejected ==
  /\ phase = "flushed"
  /\ targetKind = "symlink"
  /\ phase' = "cleanup"
  /\ UNCHANGED <<current, temporary, staged, requested, output, fault, failed, failurePrior, targetKind, remote>>

RenameSyncFailure ==
  /\ phase = "flushed"
  /\ fault = "sync"
  /\ targetKind = "regular"
  /\ temporary
  /\ staged = output
  /\ phase' = "indeterminate"
  /\ current' = output
  /\ temporary' = FALSE
  /\ staged' = "none"
  /\ failed' = TRUE
  /\ failurePrior' = current
  /\ UNCHANGED <<requested, output, fault, targetKind, remote>>

RenameSuccess ==
  /\ phase = "flushed"
  /\ fault # "rename"
  /\ fault # "sync"
  /\ targetKind = "regular"
  /\ temporary
  /\ staged = output
  /\ phase' = "complete"
  /\ current' = output
  /\ temporary' = FALSE
  /\ staged' = "none"
  /\ UNCHANGED <<requested, output, fault, failed, failurePrior, targetKind, remote>>

CleanupTemporary ==
  /\ phase = "cleanup"
  /\ temporary
  /\ current = "old"
  /\ phase' = "ready"
  /\ temporary' = FALSE
  /\ staged' = "none"
  /\ failed' = TRUE
  /\ failurePrior' = current
  /\ UNCHANGED <<current, requested, output, fault, targetKind, remote>>

RetryAfterFailure ==
  /\ phase \in {"ready", "rejected"}
  /\ failed
  /\ (Scenario = "overflow" \/ fault \in {"write", "rename"} \/ targetKind = "symlink")
  /\ failurePrior = "old"
  /\ phase' = "planned"
  /\ requested' = "new"
  /\ output' = "new"
  /\ fault' = "none"
  /\ targetKind' = "regular"
  /\ UNCHANGED <<current, temporary, staged, failed, failurePrior, remote>>

TerminalStutter ==
  /\ phase \in {"complete", "indeterminate"}
  /\ UNCHANGED vars

Next ==
  \/ PlanBounded
  \/ RejectOversize
  \/ CreateTemporary
  \/ WritePrefix
  \/ WriteEmpty
  \/ WriteFailure
  \/ WriteComplete
  \/ FlushSuccess
  \/ RetargetApprovedName
  \/ RenameFailure
  \/ SymlinkRejected
  \/ RenameSyncFailure
  \/ RenameSuccess
  \/ CleanupTemporary
  \/ RetryAfterFailure
  \/ TerminalStutter

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ current \in CurrentValues
  /\ temporary \in BOOLEAN
  /\ staged \in StageValues
  /\ requested \in Outputs \cup {"none"}
  /\ output \in Outputs \cup {"none"}
  /\ fault \in Faults
  /\ failed \in BOOLEAN
  /\ failurePrior \in {"none", "old"}
  /\ targetKind \in TargetKinds
  /\ remote = "sentinel"
  /\ PartialWritePreservesPrior

PlanBeforeTemp == temporary => requested \in {"new", "empty"}
PriorSurvivesFailure == failed => failurePrior = "old"
NoTemporaryAfterFailure == phase \in {"ready", "complete", "indeterminate"} /\ failed => ~temporary
CompleteIsAtomic == phase = "complete" => (current = output /\ ~temporary /\ staged = "none")
OnlyCompletedOrIndeterminatePublishes == current # "old" => phase \in {"complete", "indeterminate"}
IndeterminateHasPublishedTarget == phase = "indeterminate" => (failed /\ current = output /\ ~temporary /\ staged = "none")
RejectedPreservesPrior == phase = "rejected" => (current = "old" /\ ~temporary)
SymlinkNeverRedirects == targetKind = "symlink" => (remote = "sentinel" /\ current = "old")

ReachedHappy == phase = "complete" /\ current = "new" /\ ~failed
ReachedFailure == failed /\ phase = "ready" /\ failurePrior = "old" /\ current = "old"
ReachedRecovery == failed /\ phase = "complete" /\ current = "new"
ReachedSymlinkRejected == phase = "ready" /\ failed /\ targetKind = "symlink" /\ current = "old" /\ remote = "sentinel" /\ ~temporary
ReachedEdge == phase = "complete" /\ output = "empty" /\ current = "empty"
ReachedOverflow == phase = "rejected" /\ current = "old" /\ ~temporary
ReachedOverflowRecovery == Scenario = "overflow" /\ failed /\ phase = "complete" /\ current = "new" /\ ~temporary
ReachedSyncFailure == Scenario = "sync-fail" /\ failed /\ phase = "indeterminate" /\ current = "new" /\ ~temporary /\ staged = "none"
NotReachedSyncFailure == ~ReachedSyncFailure
NotReachedOverflowRecovery == ~ReachedOverflowRecovery
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedRecovery == ~ReachedRecovery
NotReachedSymlinkRejected == ~ReachedSymlinkRejected
NotReachedEdge == ~ReachedEdge
NotReachedOverflow == ~ReachedOverflow
====