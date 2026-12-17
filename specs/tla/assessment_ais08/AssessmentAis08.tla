---- MODULE AssessmentAis08 ----
EXTENDS Integers

CONSTANT TypedSeal
CONSTANT SingleHandleSync

VARIABLES phase, verdict, fault, attempts, candidate, candidateBytes, priorGen, visibleGen,
          durableGen, priorDurableGen, versions, requiresTags, stage, stageMode, result,
          openedGen, openResult, sealKind, parentHandle, stageDir, syncDir,
          owner, contender, rejectedAfterSuccess, firstCommitSucceeded,
          firstGenerationOpened, durableSyncAtCrash, generation2SuccessConfirmed,
          failedResult,
          retryOrigin, retryVisibleOpened, openedBytes, openedParent, confirmation,
          callerBound, leafLayout, leafDamage, orphanCause

storage == <<visibleGen, durableGen, versions>>
stagingFiles == <<stage, stageMode, orphanCause>>
readback == <<openedGen, openResult, openedBytes, openedParent>>
observations == <<readback, rejectedAfterSuccess, firstCommitSucceeded, firstGenerationOpened,
                  durableSyncAtCrash, generation2SuccessConfirmed, retryOrigin, retryVisibleOpened>>
attempt == <<verdict, fault, attempts, candidate, candidateBytes, priorGen, priorDurableGen,
             requiresTags>>
protocol == <<phase, attempt, storage, observations, stagingFiles, result, sealKind,
              parentHandle, stageDir, syncDir, confirmation, owner, contender, failedResult>>
namespace == <<callerBound, leafLayout, leafDamage>>
vars == <<protocol, namespace>>

Verdicts == {"ok", "digest", "trailing", "payload", "missing"}
DigestValidButTypedInvalid == {"trailing", "payload"}
PostRenameFaults == {"fsyncPost", "pathBindingLost", "leafRace"}
Faults == {"none", "enospc", "fsyncPre", "rename"} \cup PostRenameFaults
Results == {"none", "success", "invalid", "diskFull", "syncPre", "renameFailed",
            "durabilityUnknown"}
Payloads == {"none", "baseline", "replacement", "retryReplacement", "thirdReplacement"}
CandidateByteValues == Payloads \cup {"malformed"}
ReadbackBytes == CandidateByteValues \cup {"trailingBytes"}
LeafDamage == {"intact", "rewritten", "appended"}
ByteChecks == {"unchecked", "ioError", "different", "trailing", "matchedThroughEOF"}
RejectedResults == {"invalid", "diskFull", "syncPre", "renameFailed"}
SealKinds == {"none", "digestOnly", "typed"}
TargetDir == "A"
AlternateDir == "B"
Handles == {TargetDir, AlternateDir}
Dirs == Handles \cup {"none"}
MovedLayouts == {"moved", "movedWithSubstitute"}
LeafLayouts == {"normal", "symlink", "linked"} \cup MovedLayouts
Writers == {1, 2}
NoContender == [writer |-> 0, result |-> "none", verdict |-> "none", requiresTags |-> FALSE]
BlockedContender(writer) ==
  [writer |-> writer, result |-> "wouldBlock", verdict |-> "ok", requiresTags |-> FALSE]
OpenResults == {"none", "opened", "rejected", "absent", "openedAfterFailure",
                "rejectedAfterFailure", "absentAfterFailure"}
NonSuccessOpenResults == {"none", "openedAfterFailure", "absentAfterFailure",
                          "rejectedAfterFailure"}
NamedStages == {"empty", "partial", "full", "synced"}
Stages == NamedStages \cup {"none", "identityLost"}
OrphanCauses == {"none", "unlinkFailed", "processDeath", "earlierAttempt"}
MaxRetries == 2
OrdinaryMaxGen == 2
MaxGen == OrdinaryMaxGen + MaxRetries
Generations == 0..MaxGen
RetryOrigins == {"none", "unknown", "unknownTwice", "contender", "restored"}

LockedLeafPhases == {"leafOpen", "leafRead", "leafRestat", "pathChecked"}
ConfirmationPhases == {"pathConfirm", "anchorConfirm", "callerConfirm", "parentReopen"}
                      \cup LockedLeafPhases
Phases == {"ready", "decode", "staging", "fileSync", "sealed", "cleanup", "renamed",
           "renameUncertain", "done", "invalid", "diskFull", "syncFailPre", "renameFailed",
           "durabilityUnknown", "crashed", "restarting", "reopened", "readCurrent"}
           \cup ConfirmationPhases
InFlight == {"decode", "staging", "fileSync", "sealed", "cleanup", "renamed", "renameUncertain"}
            \cup ConfirmationPhases
PreStageFailures == {"diskFull", "syncFailPre", "renameFailed"}
PreFailures == PreStageFailures \cup {"invalid"}
PreRename == {"decode", "staging", "fileSync", "sealed", "cleanup"} \cup PreFailures
ReportedOutcome == {"invalid", "diskFull", "syncFailPre", "renameFailed", "done",
                    "durabilityUnknown"}
Resolved == ReportedOutcome \cup {"reopened", "readCurrent"}
Quiescent == {"done", "durabilityUnknown", "reopened", "readCurrent"}
SealedPhases == {"staging", "fileSync", "sealed", "cleanup", "renamed", "renameUncertain",
                 "done", "durabilityUnknown"} \cup ConfirmationPhases

AdmissibleOf(v) ==
  v = "ok" \/ (~TypedSeal /\ v \in DigestValidButTypedInvalid)

ConsumerAccepts(v) == v = "ok"
ReaderAccepts(bytes) == bytes \in (Payloads \ {"none"})

NoVersion == [verdict |-> "none", requiresTags |-> FALSE, bytes |-> "none"]
PayloadOf(gen) == CASE gen = 0 -> "none"
                    [] gen = 1 -> "baseline"
                    [] gen = OrdinaryMaxGen -> "replacement"
                    [] gen = MaxGen - 1 -> "retryReplacement"
                    [] OTHER -> "thirdReplacement"
SealOf(v) == CASE v = "none" -> "none"
               [] ConsumerAccepts(v) -> "typed"
               [] OTHER -> "digestOnly"
diskGen == durableGen
diskVerdict == versions[diskGen].verdict
diskSeal == SealOf(diskVerdict)
visibleVerdict == versions[visibleGen].verdict
RenameIdentityUnconfirmed ==
  fault = "rename" /\ phase \in {"renameUncertain", "durabilityUnknown"}
PostRenameSyncAttempted ==
  phase \in ConfirmationPhases \cup {"done"}
    \/ (phase = "durabilityUnknown" /\ fault \in PostRenameFaults)
Published ==
  phase = "renamed" \/ PostRenameSyncAttempted \/ (RenameIdentityUnconfirmed /\ visibleGen # priorGen)
dirSynced == syncDir \in Handles /\ PostRenameSyncAttempted /\ fault # "fsyncPost"
callerDir == IF callerBound THEN TargetDir ELSE AlternateDir
Regular(gen, links) == [kind |-> "regular", gen |-> gen, links |-> links]
NoLeaf == [kind |-> "missing", gen |-> 0, links |-> 0]
UncheckedLeaf == [NoLeaf EXCEPT !.kind = "unchecked"]
FailedLeaf == [NoLeaf EXCEPT !.kind = "ioError"]
LeafObservation == [kind : {"unchecked", "ioError", "missing", "regular", "substitute", "symlink"},
                    gen : Generations, links : 0..2]
NoCallerStat == [dir |-> "none", leaf |-> UncheckedLeaf]
NoConfirmation == [parent |-> "none", anchored |-> UncheckedLeaf,
                   caller |-> NoCallerStat, reopenedParent |-> "none",
                   openedLeaf |-> UncheckedLeaf, byteCheck |-> "unchecked", finalLeaf |-> UncheckedLeaf,
                   callerDirAtFinalStat |-> "none"]
LeafAt(dir) ==
  CASE dir = AlternateDir ->
         IF visibleGen # 0 /\ leafLayout \in MovedLayouts THEN Regular(visibleGen, 1) ELSE NoLeaf
    [] dir = TargetDir ->
         (CASE leafLayout = "moved" -> NoLeaf
            [] leafLayout = "movedWithSubstitute" -> [kind |-> "substitute", gen |-> 0, links |-> 1]
            [] leafLayout = "symlink" -> [kind |-> "symlink", gen |-> 0, links |-> 1]
            [] leafLayout = "linked" -> Regular(visibleGen, 2)
            [] visibleGen = 0 -> NoLeaf
            [] OTHER -> Regular(visibleGen, 1))
    [] OTHER -> NoLeaf
ReadGen(dir) == IF LeafAt(dir).kind = "symlink" THEN visibleGen ELSE LeafAt(dir).gen
OpenNoFollowAt(dir) ==
  LET leaf == LeafAt(dir)
  IN IF leaf.kind \in {"missing", "symlink"} THEN FailedLeaf ELSE leaf

LeafBytes(gen) ==
  CASE gen = 0 \/ gen # visibleGen -> versions[gen].bytes
    [] leafDamage = "rewritten" -> "malformed"
    [] leafDamage = "appended" -> "trailingBytes"
    [] OTHER -> versions[gen].bytes

CompareThroughEOF(bytes) ==
  CASE bytes = candidateBytes -> "matchedThroughEOF"
    [] bytes = "trailingBytes" -> "trailing"
    [] OTHER -> "different"

ObservedOrFailed(observed, failed) ==
  IF fault = "leafRace" THEN {observed, failed} ELSE {observed}

publicationConfirmed == result = "success"
CallerBindingSyncedAtStat ==
  /\ dirSynced
  /\ syncDir = stageDir
  /\ confirmation.caller.dir = syncDir
  /\ confirmation.caller.leaf = Regular(candidate, 1)
  /\ durableGen = candidate
CallerBindingSampledAtReopen ==
  /\ CallerBindingSyncedAtStat
  /\ confirmation.reopenedParent = syncDir
LockedLeafVerified ==
  /\ confirmation.openedLeaf = Regular(candidate, 1)
  /\ confirmation.byteCheck = "matchedThroughEOF"
  /\ confirmation.finalLeaf = confirmation.openedLeaf
retryAfterUnknown == retryOrigin \in {"unknown", "unknownTwice"}

RetainsProfile(gen, tags) == versions[gen].requiresTags => tags
ProfileAdmissible == AdmissibleOf(verdict) /\ RetainsProfile(priorGen, requiresTags)
Admissible == ProfileAdmissible /\ ReaderAccepts(candidateBytes)
PreRenameFaults == {"enospc", "fsyncPre", "rename"}
StageNameMayRemain ==
  stage \in NamedStages \/ (phase = "renameUncertain" /\ visibleGen = priorGen)

AllowOrphan(cause) ==
  orphanCause' \in (IF orphanCause = "none" THEN {"none", cause} ELSE {orphanCause})

Init ==
  /\ phase = "ready"
  /\ verdict = "none"
  /\ fault = "none"
  /\ attempts = 0
  /\ candidate = 0
  /\ candidateBytes = "none"
  /\ priorGen = 0
  /\ priorDurableGen = 0
  /\ visibleGen = 0
  /\ durableGen = 0
  /\ versions = [g \in Generations |-> NoVersion]
  /\ requiresTags = FALSE
  /\ stage = "none"
  /\ stageMode = "none"
  /\ orphanCause = "none"
  /\ result = "none"
  /\ openedGen = 0
  /\ openResult = "none"
  /\ sealKind = "none"
  /\ parentHandle = "none"
  /\ stageDir = "none"
  /\ syncDir = "none"
  /\ owner = 0
  /\ contender = NoContender
  /\ rejectedAfterSuccess = FALSE
  /\ firstCommitSucceeded = FALSE
  /\ firstGenerationOpened = FALSE
  /\ durableSyncAtCrash = FALSE
  /\ generation2SuccessConfirmed = FALSE
  /\ failedResult = "none"
  /\ retryOrigin = "none"
  /\ retryVisibleOpened = FALSE
  /\ openedBytes = "none"
  /\ openedParent = "none"
  /\ confirmation = NoConfirmation
  /\ callerBound = TRUE
  /\ leafLayout = "normal"
  /\ leafDamage = "intact"

StartAttempt(retries, origin) ==
  /\ owner = 0
  /\ callerDir = TargetDir
  /\ leafLayout = "normal"
  /\ leafDamage = "intact"
  /\ visibleGen < MaxGen
  /\ owner' \in Writers
  /\ contender' = NoContender
  /\ verdict' \in Verdicts
  /\ requiresTags' \in (IF AdmissibleOf(verdict') THEN BOOLEAN ELSE {FALSE})
  /\ LET eligible == AdmissibleOf(verdict') /\ RetainsProfile(visibleGen, requiresTags')
         canAdvance == visibleGen < (IF origin \in {"unknown", "unknownTwice"}
                                     THEN MaxGen ELSE OrdinaryMaxGen)
     IN /\ fault' \in (IF ~eligible THEN {"none"}
                        ELSE IF canAdvance THEN Faults ELSE PreRenameFaults)
        /\ candidate' = IF eligible /\ canAdvance THEN visibleGen + 1 ELSE visibleGen
        /\ candidateBytes' \in {PayloadOf(candidate'), "malformed"}
  /\ phase' = "decode"
  /\ attempts' = retries
  /\ priorGen' = visibleGen
  /\ priorDurableGen' = durableGen
  /\ stage' = "none"
  /\ stageMode' = "none"
  /\ orphanCause' = IF orphanCause = "none" THEN "none" ELSE "earlierAttempt"
  /\ durableSyncAtCrash' = FALSE
  /\ failedResult' = "none"
  /\ result' = "none"
  /\ sealKind' = "none"
  /\ parentHandle' = callerDir
  /\ confirmation' = NoConfirmation
  /\ stageDir' = "none"
  /\ syncDir' = "none"
  /\ openedGen' = 0
  /\ openResult' = "none"
  /\ retryOrigin' = origin
  /\ retryVisibleOpened' = FALSE
  /\ openedBytes' = "none"
  /\ openedParent' = "none"
  /\ UNCHANGED <<storage, rejectedAfterSuccess, firstCommitSucceeded, firstGenerationOpened,
                 generation2SuccessConfirmed, namespace>>

Begin ==
  /\ phase \in {"ready", "done", "reopened", "readCurrent"}
  /\ StartAttempt(0, "none")

RejectContender ==
  /\ phase \in InFlight
  /\ AdmissibleOf(verdict)
  /\ owner \in Writers
  /\ contender = NoContender
  /\ \E writer \in Writers \ {owner} : contender' = BlockedContender(writer)
  /\ UNCHANGED <<phase, attempt, storage, observations, stagingFiles, result,
                 sealKind, parentHandle, stageDir, syncDir, confirmation, owner, failedResult, namespace>>

RetryContender ==
  /\ phase = "done"
  /\ contender.result = "wouldBlock"
  /\ StartAttempt(1, "contender")
  /\ owner' = contender.writer
  /\ verdict' = contender.verdict
  /\ requiresTags' = contender.requiresTags
  /\ candidateBytes' = PayloadOf(candidate')

VerifyWith(mode) ==
  /\ phase = "decode"
  /\ \/ /\ Admissible
        /\ phase' = "staging"
        /\ stage' = "empty"
        /\ stageMode' = mode
        /\ sealKind' = SealOf(verdict)
        /\ stageDir' = parentHandle
        /\ UNCHANGED <<owner, result, failedResult, rejectedAfterSuccess>>
     \/ /\ ~Admissible
        /\ phase' = "invalid"
        /\ owner' = 0
        /\ result' = "invalid"
        /\ failedResult' = "invalid"
        /\ rejectedAfterSuccess' = (rejectedAfterSuccess \/ firstCommitSucceeded)
        /\ UNCHANGED <<sealKind, stageDir, stage, stageMode>>
  /\ UNCHANGED <<attempt, storage, orphanCause, readback, parentHandle, confirmation,
                 syncDir, contender, firstCommitSucceeded, firstGenerationOpened,
                 durableSyncAtCrash, generation2SuccessConfirmed, retryOrigin,
                 retryVisibleOpened, namespace>>

StageWrite ==
  /\ phase = "staging"
  /\ phase' = IF fault = "enospc" THEN "cleanup" ELSE "fileSync"
  /\ stage' = IF fault = "enospc" THEN "partial" ELSE "full"
  /\ UNCHANGED stageMode
  /\ UNCHANGED <<attempt, storage, observations, result, sealKind, parentHandle,
                 stageDir, syncDir, confirmation, owner, contender, failedResult,
                 orphanCause, namespace>>

FileSync ==
  /\ phase = "fileSync"
  /\ phase' = IF fault = "fsyncPre" THEN "cleanup" ELSE "sealed"
  /\ stage' = IF fault = "fsyncPre" THEN "full" ELSE "synced"
  /\ UNCHANGED stageMode
  /\ callerBound' = (fault # "pathBindingLost")
  /\ UNCHANGED <<attempt, storage, observations, result, sealKind, parentHandle,
                 stageDir, syncDir, confirmation, owner, contender, failedResult,
                 orphanCause, leafLayout, leafDamage>>

Rename ==
  /\ phase = "sealed"
  /\ stage = "synced"
  /\ \/ /\ fault = "rename"
        /\ phase' = "cleanup"
        /\ UNCHANGED <<visibleGen, versions, stage, stageMode>>
     \/ /\ candidate > priorGen
        /\ IF fault = "rename"
           THEN /\ phase' = "renameUncertain"
                /\ stage' = "identityLost"
                /\ UNCHANGED stageMode
                /\ visibleGen' \in {priorGen, candidate}
           ELSE /\ phase' = "renamed"
                /\ stage' = "none"
                /\ stageMode' = "none"
                /\ visibleGen' = candidate
        /\ versions' = IF visibleGen' = priorGen THEN versions
                       ELSE [versions EXCEPT ![candidate] =
                             [verdict |-> verdict, requiresTags |-> requiresTags,
                              bytes |-> candidateBytes]]
  /\ UNCHANGED <<attempt, durableGen, observations, result, sealKind, parentHandle,
                 stageDir, syncDir, confirmation, owner, contender, failedResult,
                 orphanCause, namespace>>

CleanupRejectedStage ==
  /\ phase = "cleanup"
  /\ LET rejection == CASE fault = "enospc" -> <<"diskFull", "diskFull">>
                         [] fault = "fsyncPre" -> <<"syncFailPre", "syncPre">>
                         [] fault = "rename" -> <<"renameFailed", "renameFailed">>
     IN /\ phase' = rejection[1]
        /\ result' = rejection[2]
  /\ AllowOrphan("unlinkFailed")
  /\ stage' = "none"
  /\ stageMode' = "none"
  /\ stageDir' = "none"
  /\ owner' = 0
  /\ failedResult' = result'
  /\ rejectedAfterSuccess' = (rejectedAfterSuccess \/ firstCommitSucceeded)
  /\ UNCHANGED <<attempt, storage, readback, sealKind, parentHandle, confirmation,
                 syncDir, contender, firstCommitSucceeded, firstGenerationOpened,
                 durableSyncAtCrash, generation2SuccessConfirmed, retryOrigin,
                 retryVisibleOpened, namespace>>

ReportUncertainRename ==
  /\ phase = "renameUncertain"
  /\ stage = "identityLost"
  /\ IF StageNameMayRemain THEN AllowOrphan("unlinkFailed") ELSE UNCHANGED orphanCause
  /\ phase' = "durabilityUnknown"
  /\ result' = "durabilityUnknown"
  /\ owner' = 0
  /\ UNCHANGED <<attempt, storage, observations, stage, stageMode, sealKind, parentHandle,
                 stageDir, syncDir, confirmation, contender, failedResult, namespace>>

DirSync ==
  /\ phase = "renamed"
  /\ IF SingleHandleSync THEN syncDir' = parentHandle ELSE syncDir' \in Handles
  /\ \/ /\ fault = "fsyncPost"
        /\ phase' = "durabilityUnknown"
        /\ owner' = 0
        /\ result' = "durabilityUnknown"
        /\ UNCHANGED durableGen
     \/ /\ fault # "fsyncPost"
        /\ phase' = "pathConfirm"
        /\ owner' = owner
        /\ result' = "none"
        /\ durableGen' = IF syncDir' = stageDir THEN visibleGen ELSE durableGen
  /\ UNCHANGED <<attempt, visibleGen, versions, observations, stagingFiles, sealKind,
                 parentHandle, stageDir, confirmation, contender, failedResult, namespace>>

CompleteCheck(passed, nextPhase) ==
  IF passed
  THEN /\ phase' = nextPhase
       /\ UNCHANGED <<result, owner>>
  ELSE /\ phase' = "durabilityUnknown"
       /\ result' = "durabilityUnknown"
       /\ owner' = 0

ConfirmationFrame ==
  UNCHANGED <<attempt, storage, observations, stagingFiles, sealKind, parentHandle,
              stageDir, syncDir, contender, failedResult, namespace>>

ResolveCallerParent ==
  /\ phase = "pathConfirm"
  /\ confirmation' = [confirmation EXCEPT !.parent = callerDir]
  /\ CompleteCheck(callerDir = parentHandle, "anchorConfirm")
  /\ ConfirmationFrame

ChangeNamespaceBeforeStat ==
  /\ phase \in {"anchorConfirm", "callerConfirm"}
  /\ fault = "leafRace"
  /\ callerBound /\ leafLayout = "normal"
  /\ \/ /\ callerBound' = FALSE
        /\ leafLayout' \in {"normal"} \cup MovedLayouts
     \/ /\ callerBound' = TRUE
        /\ leafLayout' \in {"symlink", "linked"}
  /\ UNCHANGED <<protocol, leafDamage>>

StatAnchoredLeaf ==
  /\ phase = "anchorConfirm"
  /\ confirmation' = [confirmation EXCEPT !.anchored = LeafAt(confirmation.parent)]
  /\ CompleteCheck(confirmation'.anchored = Regular(candidate, 1), "callerConfirm")
  /\ ConfirmationFrame

StatCallerPath ==
  /\ phase = "callerConfirm"
  /\ confirmation' = [confirmation EXCEPT !.caller = [dir |-> callerDir, leaf |-> LeafAt(callerDir)]]
  /\ CompleteCheck(confirmation'.caller.leaf = Regular(candidate, 1), "parentReopen")
  /\ ConfirmationFrame

RetargetAfterStat ==
  /\ phase \in {"parentReopen"} \cup LockedLeafPhases
  /\ fault = "leafRace"
  /\ callerBound /\ leafLayout = "normal"
  /\ callerBound' = FALSE
  /\ UNCHANGED <<protocol, leafLayout, leafDamage>>

ReopenCallerParent ==
  /\ phase = "parentReopen"
  /\ \E reopened \in ObservedOrFailed(callerDir, "ioError") :
       /\ confirmation' = [confirmation EXCEPT !.reopenedParent = reopened]
       /\ CompleteCheck(reopened = parentHandle, "leafOpen")
  /\ ConfirmationFrame

ChangeLockedLeaf ==
  /\ phase \in {"leafOpen", "leafRestat"}
  /\ fault = "leafRace"
  /\ leafLayout = "normal"
  /\ leafLayout' \in {"symlink", "linked"}
  /\ UNCHANGED <<protocol, callerBound, leafDamage>>

OpenLockedLeaf ==
  /\ phase = "leafOpen"
  /\ \E opened \in ObservedOrFailed(OpenNoFollowAt(parentHandle), FailedLeaf) :
       /\ confirmation' = [confirmation EXCEPT !.openedLeaf = opened]
       /\ CompleteCheck(opened = Regular(candidate, 1), "leafRead")
  /\ ConfirmationFrame

RewriteOpenedInode ==
  /\ phase = "leafRead"
  /\ fault = "leafRace"
  /\ leafDamage = "intact"
  /\ LeafAt(parentHandle) = confirmation.openedLeaf
  /\ leafDamage' \in LeafDamage \ {"intact"}
  /\ UNCHANGED <<protocol, callerBound, leafLayout>>

VerifyLockedBytes ==
  /\ phase = "leafRead"
  /\ \E checked \in ObservedOrFailed(CompareThroughEOF(LeafBytes(confirmation.openedLeaf.gen)), "ioError") :
       /\ confirmation' = [confirmation EXCEPT !.byteCheck = checked]
       /\ CompleteCheck(checked = "matchedThroughEOF", "leafRestat")
  /\ ConfirmationFrame

RestatLockedLeaf ==
  /\ phase = "leafRestat"
  /\ \E observed \in ObservedOrFailed(LeafAt(parentHandle), FailedLeaf) :
       /\ confirmation' = [confirmation EXCEPT !.finalLeaf = observed, !.callerDirAtFinalStat = callerDir]
       /\ CompleteCheck(observed = confirmation.openedLeaf, "pathChecked")
  /\ ConfirmationFrame

ReportConfirmed ==
  /\ phase = "pathChecked"
  /\ phase' = "done"
  /\ result' = "success"
  /\ owner' = 0
  /\ LET durable == CallerBindingSampledAtReopen /\ LockedLeafVerified
     IN /\ firstCommitSucceeded' = (firstCommitSucceeded \/ (durable /\ visibleGen = 1))
        /\ generation2SuccessConfirmed' =
             (generation2SuccessConfirmed \/ (durable /\ visibleGen = OrdinaryMaxGen))
  /\ UNCHANGED <<attempt, storage, readback, stagingFiles, sealKind, parentHandle, stageDir,
                 syncDir, confirmation, contender, rejectedAfterSuccess, firstGenerationOpened,
                 durableSyncAtCrash, failedResult, retryOrigin, retryVisibleOpened, namespace>>

Crash ==
  /\ phase \in PreRename \/ Published \/ RenameIdentityUnconfirmed
  /\ visibleGen' \in durableGen..visibleGen
  /\ durableGen' = visibleGen'
  /\ versions' = [g \in Generations |-> IF g <= visibleGen' THEN versions[g]
                                        ELSE NoVersion]
  /\ phase' = "crashed"
  /\ IF StageNameMayRemain THEN AllowOrphan("processDeath") ELSE UNCHANGED orphanCause
  /\ stage' = "none"
  /\ stageMode' = "none"
  /\ owner' = 0
  /\ contender' = NoContender
  /\ durableSyncAtCrash' = (dirSynced /\ syncDir = stageDir /\ durableGen = visibleGen)
  /\ result' = "none"
  /\ parentHandle' = "none"
  /\ stageDir' = "none"
  /\ syncDir' = "none"
  /\ openedGen' = 0
  /\ openResult' = "none"
  /\ openedBytes' = "none"
  /\ openedParent' = "none"
  /\ confirmation' = NoConfirmation
  /\ leafLayout' \in (IF leafLayout \in MovedLayouts THEN {leafLayout, "normal"} ELSE {leafLayout})
  /\ leafDamage' \in (IF visibleGen' = visibleGen THEN {leafDamage, "intact"} ELSE {"intact"})
  /\ UNCHANGED <<attempt, sealKind, rejectedAfterSuccess, firstCommitSucceeded,
                 firstGenerationOpened, generation2SuccessConfirmed, failedResult,
                 retryOrigin, retryVisibleOpened, callerBound>>

Restart ==
  /\ phase = "crashed"
  /\ phase' = "restarting"
  /\ UNCHANGED <<attempt, storage, observations, stagingFiles, result, sealKind, parentHandle,
                 stageDir, syncDir, confirmation, owner, contender, failedResult,
                 namespace>>

OpenPublished(gen, failed) ==
  IF gen = 0 THEN (IF failed THEN "absentAfterFailure" ELSE "absent")
    ELSE IF ConsumerAccepts(versions[gen].verdict)
            /\ ReaderAccepts(LeafBytes(gen))
       THEN (IF failed THEN "openedAfterFailure" ELSE "opened")
       ELSE (IF failed THEN "rejectedAfterFailure" ELSE "rejected")

OpenLeaf(dir, failed) ==
  IF LeafAt(dir).kind = "substitute"
  THEN IF failed THEN "rejectedAfterFailure" ELSE "rejected"
  ELSE OpenPublished(ReadGen(dir), failed)

ReadCaller(failed) ==
  /\ openedParent' = callerDir
  /\ openedGen' = ReadGen(callerDir)
  /\ openResult' = OpenLeaf(callerDir, failed)
  /\ openedBytes' = LeafBytes(ReadGen(callerDir))

ReopenAfterCrash ==
  /\ phase = "restarting" \/ (phase = "reopened" /\ openedParent # callerDir)
  /\ phase' = "reopened"
  /\ ReadCaller(failedResult \in RejectedResults)
  /\ firstGenerationOpened' = (firstGenerationOpened \/
         (durableSyncAtCrash /\ openedParent' = TargetDir /\ openedGen' = 1
          /\ firstCommitSucceeded /\ openResult' = "opened"))
  /\ UNCHANGED <<attempt, storage, stagingFiles, result, sealKind, parentHandle, confirmation,
                 stageDir, syncDir, owner, contender, rejectedAfterSuccess,
                 firstCommitSucceeded, durableSyncAtCrash, generation2SuccessConfirmed,
                 failedResult, retryOrigin, retryVisibleOpened, namespace>>

ReopenCurrent ==
  /\ phase = "done"
  /\ phase' = "readCurrent"
  /\ ReadCaller(FALSE)
  /\ result' = "none"
  /\ firstGenerationOpened' = (firstGenerationOpened \/
         (durableGen = 1 /\ openedParent' = TargetDir /\ openedGen' = 1
          /\ firstCommitSucceeded /\ openResult' = "opened"))
  /\ parentHandle' = "none"
  /\ confirmation' = NoConfirmation
  /\ stageDir' = "none"
  /\ syncDir' = "none"
  /\ UNCHANGED <<attempt, storage, stagingFiles, sealKind, owner, contender,
                 rejectedAfterSuccess, firstCommitSucceeded, durableSyncAtCrash,
                 generation2SuccessConfirmed, failedResult, retryOrigin,
                 retryVisibleOpened, namespace>>

ReopenAfterRejected ==
  /\ phase \in PreFailures
  /\ ReadCaller(TRUE)
  /\ retryVisibleOpened' = (retryVisibleOpened \/
         (retryAfterUnknown /\ phase = "diskFull" /\ openResult' = "openedAfterFailure"))
  /\ UNCHANGED <<phase, attempt, storage, stagingFiles, result, sealKind, parentHandle,
                 stageDir, syncDir, confirmation, owner, contender, rejectedAfterSuccess,
                 firstCommitSucceeded, firstGenerationOpened, durableSyncAtCrash,
                 generation2SuccessConfirmed, failedResult, retryOrigin, namespace>>

RestorePathBinding ==
  /\ phase \in {"durabilityUnknown", "crashed", "restarting", "reopened", "done", "readCurrent"}
  /\ ~callerBound
  /\ callerBound' = TRUE
  /\ UNCHANGED <<protocol, leafLayout, leafDamage>>

Retry ==
  /\ phase \in PreFailures \cup {"durabilityUnknown"}
  /\ attempts < MaxRetries
  /\ StartAttempt(attempts + 1,
       IF phase = "durabilityUnknown"
       THEN IF fault \in {"fsyncPost", "rename"} /\ durableGen < visibleGen
            THEN IF retryAfterUnknown THEN "unknownTwice" ELSE "unknown"
            ELSE IF fault = "pathBindingLost" THEN "restored" ELSE "none"
       ELSE IF retryAfterUnknown THEN retryOrigin ELSE "none")

Stutter ==
  /\ phase \in InFlight \cup Quiescent
  /\ UNCHANGED vars

NextWith(mode) ==
  \/ Begin \/ RejectContender \/ RetryContender \/ VerifyWith(mode) \/ StageWrite \/ FileSync
  \/ Rename \/ CleanupRejectedStage \/ ReportUncertainRename \/ DirSync
  \/ ResolveCallerParent \/ ChangeNamespaceBeforeStat \/ StatAnchoredLeaf \/ StatCallerPath
  \/ RetargetAfterStat \/ ReopenCallerParent \/ ChangeLockedLeaf \/ OpenLockedLeaf
  \/ RewriteOpenedInode \/ VerifyLockedBytes \/ RestatLockedLeaf \/ ReportConfirmed
  \/ Crash \/ Restart \/ ReopenAfterCrash \/ ReopenCurrent
  \/ ReopenAfterRejected \/ RestorePathBinding \/ Retry
  \/ Stutter

Fairness ==
  /\ WF_vars(VerifyWith("private"))
  /\ WF_vars(StageWrite)
  /\ WF_vars(FileSync)
  /\ WF_vars(Rename)
  /\ WF_vars(CleanupRejectedStage)
  /\ WF_vars(ReportUncertainRename)
  /\ WF_vars(DirSync)
  /\ WF_vars(ResolveCallerParent)
  /\ WF_vars(StatAnchoredLeaf)
  /\ WF_vars(StatCallerPath)
  /\ WF_vars(ReopenCallerParent)
  /\ WF_vars(OpenLockedLeaf)
  /\ WF_vars(VerifyLockedBytes)
  /\ WF_vars(RestatLockedLeaf)
  /\ WF_vars(ReportConfirmed)
  /\ WF_vars(Restart)
  /\ WF_vars(ReopenAfterCrash)

SpecUnfair == Init /\ [][NextWith("private")]_vars
Spec == SpecUnfair /\ Fairness
PublicCreationSpec == Init /\ [][NextWith("public")]_vars

TypeOK ==
  /\ phase \in Phases
  /\ verdict \in Verdicts \cup {"none"}
  /\ candidateBytes \in CandidateByteValues
  /\ fault \in Faults
  /\ attempts \in 0..MaxRetries
  /\ candidate \in Generations
  /\ priorGen \in Generations
  /\ priorDurableGen \in Generations
  /\ visibleGen \in Generations
  /\ durableGen \in Generations
  /\ versions \in [Generations -> [verdict : Verdicts \cup {"none"}, requiresTags : BOOLEAN, bytes : Payloads]]
  /\ requiresTags \in BOOLEAN
  /\ openedGen \in Generations
  /\ openedBytes \in ReadbackBytes
  /\ openedParent \in Dirs
  /\ confirmation \in [parent : Dirs, anchored : LeafObservation,
                        caller : [dir : Dirs, leaf : LeafObservation], reopenedParent : Dirs \cup {"ioError"},
                        openedLeaf : LeafObservation, byteCheck : ByteChecks, finalLeaf : LeafObservation,
                        callerDirAtFinalStat : Dirs]
  /\ callerBound \in BOOLEAN
  /\ leafLayout \in LeafLayouts
  /\ leafDamage \in LeafDamage
  /\ stage \in Stages
  /\ stageMode \in {"none", "private", "public"}
  /\ orphanCause \in OrphanCauses
  /\ rejectedAfterSuccess \in BOOLEAN
  /\ firstCommitSucceeded \in BOOLEAN
  /\ firstGenerationOpened \in BOOLEAN
  /\ durableSyncAtCrash \in BOOLEAN
  /\ generation2SuccessConfirmed \in BOOLEAN
  /\ retryOrigin \in RetryOrigins
  /\ retryVisibleOpened \in BOOLEAN
  /\ failedResult \in RejectedResults \cup {"none"}
  /\ result \in Results
  /\ openResult \in OpenResults
  /\ sealKind \in SealKinds
  /\ parentHandle \in Dirs
  /\ stageDir \in Dirs
  /\ syncDir \in Dirs
  /\ owner \in Writers \cup {0}
  /\ contender \in {NoContender} \cup {BlockedContender(w) : w \in Writers}

SequentialGenerations ==
  /\ durableGen <= visibleGen
  /\ openedGen <= visibleGen
  /\ priorDurableGen <= priorGen
  /\ (phase \in InFlight \cup ReportedOutcome) =>
       (priorGen <= visibleGen /\ candidate <= visibleGen + 1)
  /\ \A g \in 1..visibleGen : versions[g].verdict # "none"

VerifiedReplaceOnly ==
  Published => ConsumerAccepts(visibleVerdict)

SealMatchesAdmission ==
  phase \in SealedPhases => ((sealKind = "typed") <=> (verdict = "ok"))

PrivateStaging ==
  stageMode = (IF stage = "none" THEN "none" ELSE "private")

StagingNeverVisible ==
  phase \in {"staging", "fileSync", "sealed", "cleanup"} =>
    /\ visibleGen = priorGen
    /\ durableGen = priorDurableGen

PublicationIsImmutable ==
  Published =>
    /\ visibleGen = priorGen + 1
    /\ visibleVerdict = verdict
    /\ versions[visibleGen].bytes = candidateBytes
    /\ durableGen \in {priorDurableGen, visibleGen}
    /\ stage \in {"none", "identityLost"}

PipelineShape ==
  stage = CASE phase = "staging" -> "empty"
            [] phase = "cleanup" /\ fault = "enospc" -> "partial"
            [] phase = "fileSync" \/ (phase = "cleanup" /\ fault = "fsyncPre") -> "full"
            [] phase = "sealed" \/ (phase = "cleanup" /\ fault = "rename") -> "synced"
            [] RenameIdentityUnconfirmed -> "identityLost"
            [] OTHER -> "none"

PreRenameFailureKeepsBaseline ==
  phase \in PreFailures =>
  /\ visibleGen = priorGen
  /\ durableGen = priorDurableGen
  /\ result \in RejectedResults
  /\ stage = "none"
  /\ stageDir = "none"
  /\ (openResult # "none" =>
       /\ openedParent = TargetDir
       /\ openedGen = visibleGen
       /\ openedBytes = versions[visibleGen].bytes)

InvalidBytesNeverReplace ==
  (candidateBytes = "malformed" /\ ProfileAdmissible
   /\ phase \in InFlight \cup ReportedOutcome) =>
    /\ visibleGen = priorGen
    /\ durableGen = priorDurableGen
    /\ (phase = "decode" => result = "none")
    /\ (phase = "invalid" => result = "invalid")

NoStaleSuccessAfterRejection ==
  (phase \in PreFailures /\ rejectedAfterSuccess) =>
    /\ result \in RejectedResults
    /\ ~dirSynced
    /\ visibleGen = priorGen
    /\ openResult \in NonSuccessOpenResults

NoStaleSuccessAfterDiskFull ==
  (phase = "diskFull") =>
    /\ result = "diskFull"
    /\ visibleGen = priorGen
    /\ stage = "none"
    /\ openResult \in NonSuccessOpenResults

UnknownRetryDiskFullKeepsReplacement ==
  (phase = "diskFull" /\ retryAfterUnknown) =>
    /\ durableGen < visibleGen
    /\ visibleGen = priorGen
    /\ durableGen = priorDurableGen
    /\ ConsumerAccepts(visibleVerdict)
    /\ openResult \in {"none", "openedAfterFailure"}

ResealedMalformedAfterSuccessKeepsBaseline ==
  (phase \in PreFailures
   /\ verdict \in DigestValidButTypedInvalid
   /\ priorGen >= 1) =>
    /\ visibleGen = priorGen
    /\ durableGen = priorDurableGen
    /\ ConsumerAccepts(visibleVerdict)

InvalidStreamNeverReplaces ==
  TypedSeal =>
    ((verdict \in DigestValidButTypedInvalid /\ phase \in InFlight \cup ReportedOutcome) =>
       /\ visibleGen = priorGen
       /\ durableGen = priorDurableGen
       /\ phase \in {"decode", "invalid"})

FreshAttemptResult ==
  /\ (phase \in InFlight) => (result = "none" /\ readback = <<0, "none", "none", "none">>)
  /\ (phase \in PreFailures) => (result \in RejectedResults)
  /\ (phase = "done") => (result = "success")
  /\ (phase = "durabilityUnknown") =>
       (result = "durabilityUnknown" /\ readback = <<0, "none", "none", "none">>)

DurabilityBoundary ==
  /\ publicationConfirmed <=> (phase = "done")
  /\ publicationConfirmed =>
       /\ fault \in {"none", "leafRace"}
       /\ dirSynced
       /\ syncDir = stageDir
       /\ durableGen = visibleGen
  /\ (phase = "durabilityUnknown" /\ fault = "fsyncPost") =>
       (durableGen = priorDurableGen /\ durableGen < visibleGen)
  /\ (Published /\ visibleGen = MaxGen) => retryAfterUnknown

IndeterminateRenameBoundary ==
  RenameIdentityUnconfirmed =>
    /\ stage = "identityLost"
    /\ candidate = priorGen + 1
    /\ visibleGen \in {priorGen, candidate}
    /\ durableGen = priorDurableGen
    /\ syncDir = "none"
    /\ failedResult = "none"
    /\ result = (IF phase = "renameUncertain" THEN "none" ELSE "durabilityUnknown")

RetryBaseline ==
  /\ (retryAfterUnknown /\ phase \in InFlight \cup ReportedOutcome) =>
       priorDurableGen < priorGen
  /\ (retryOrigin \in {"none", "restored"} /\ attempts > 0 /\ phase \in InFlight \cup ReportedOutcome) =>
       priorDurableGen = priorGen

CrashRecovery ==
  phase \in {"crashed", "restarting", "reopened"} =>
    /\ parentHandle = "none" /\ stageDir = "none" /\ syncDir = "none"
    /\ confirmation = NoConfirmation
    /\ visibleGen = durableGen
    /\ result = "none"
    /\ (phase = "reopened" =>
         /\ openedParent \in Handles
         /\ openedGen = ReadGen(openedParent)
         /\ openResult = OpenLeaf(openedParent, failedResult \in RejectedResults))

RecoveredBytes == IF phase = "reopened" THEN openedBytes ELSE "none"

PostRecoveryRetainedBytes ==
  phase = "reopened" =>
    /\ RecoveredBytes = LeafBytes(openedGen)
    /\ ((leafDamage = "intact" \/ openedGen = 0) => RecoveredBytes = PayloadOf(openedGen))
    /\ (openedParent = TargetDir /\ leafLayout = "normal" =>
         /\ openedGen = diskGen
         /\ RecoveredBytes = LeafBytes(diskGen))

DirSyncOnlyAfterRename ==
  /\ (syncDir # "none") <=> PostRenameSyncAttempted
  /\ PostRenameSyncAttempted => (stage = "none")

AnchoredSyncDurable ==
  /\ (dirSynced /\ syncDir = stageDir) => durableGen = visibleGen
  /\ (phase = "durabilityUnknown" /\ fault = "pathBindingLost") =>
       /\ dirSynced
       /\ syncDir = stageDir
       /\ durableGen = visibleGen
       /\ ~publicationConfirmed

CallerBindingIsolation ==
  /\ ~callerBound =>
       /\ fault \in {"pathBindingLost", "leafRace"}
       /\ phase \in ConfirmationPhases \cup {"sealed", "renamed", "durabilityUnknown", "done",
                                            "crashed", "restarting", "reopened", "readCurrent"}
       /\ (fault = "pathBindingLost" => ~publicationConfirmed)
  /\ (leafLayout # "normal") =>
       /\ fault = "leafRace"
       /\ phase \in (ConfirmationPhases \ {"pathConfirm"})
                    \cup {"durabilityUnknown", "done", "crashed", "restarting", "reopened", "readCurrent"}

PublicationTargetSafety ==
  /\ phase \in InFlight => parentHandle = TargetDir
  /\ (~dirSynced \/ phase = "pathConfirm") => confirmation = NoConfirmation
  /\ phase = "anchorConfirm" => confirmation = [NoConfirmation EXCEPT !.parent = parentHandle]
  /\ phase = "callerConfirm" =>
       confirmation = [NoConfirmation EXCEPT !.parent = parentHandle, !.anchored = Regular(candidate, 1)]
  /\ phase \in {"parentReopen", "done"} \cup LockedLeafPhases =>
       /\ confirmation.parent = parentHandle
       /\ confirmation.anchored = Regular(visibleGen, 1)
       /\ confirmation.caller.dir \in Handles
       /\ confirmation.caller.leaf = Regular(visibleGen, 1)
       /\ confirmation.reopenedParent = (IF phase = "parentReopen" THEN "none" ELSE parentHandle)
  /\ phase \in {"leafRead", "leafRestat", "pathChecked", "done"} =>
       confirmation.openedLeaf = Regular(candidate, 1)
  /\ phase \in {"leafRestat", "pathChecked", "done"} =>
       confirmation.byteCheck = "matchedThroughEOF"
  /\ phase \in {"parentReopen", "leafOpen", "leafRead", "leafRestat"} =>
       /\ confirmation.finalLeaf = UncheckedLeaf
       /\ confirmation.callerDirAtFinalStat = "none"
  /\ phase \in {"pathChecked", "done"} =>
       /\ LockedLeafVerified
       /\ confirmation.callerDirAtFinalStat \in Handles
  /\ publicationConfirmed => syncDir = parentHandle

CrossDirectoryObservationRequiresMove ==
  (confirmation.caller.leaf = Regular(candidate, 1) /\ confirmation.caller.dir # parentHandle) =>
    /\ leafLayout \in MovedLayouts
    /\ confirmation.caller.dir = AlternateDir

ConfirmedCallerBindingDurable ==
  publicationConfirmed => CallerBindingSampledAtReopen /\ LockedLeafVerified

DamagedLeafNeverConfirmed ==
  leafDamage # "intact" =>
    /\ fault = "leafRace"
    /\ visibleGen = candidate
    /\ phase \in {"leafRead", "durabilityUnknown", "crashed", "restarting", "reopened"}
    /\ ~publicationConfirmed

RetryBound ==
  /\ attempts <= MaxRetries
  /\ retryAfterUnknown => attempts >= 1
  /\ retryOrigin = "unknownTwice" => attempts = MaxRetries

ReopenedFirstGenerationPersists ==
  firstGenerationOpened => (firstCommitSucceeded /\ durableGen >= 1)

DiskPublicationOpens ==
  diskGen >= 1 =>
    /\ ConsumerAccepts(diskVerdict) /\ ReaderAccepts(versions[diskGen].bytes)
    /\ (diskGen = visibleGen /\ leafDamage = "intact" /\ leafLayout = "normal" /\ callerBound =>
         OpenLeaf(callerDir, FALSE) = "opened")

TypedSealOnDisk ==
  TypedSeal => (diskGen >= 1 => diskSeal = "typed")

DirectoryHandleIdentity ==
  /\ (phase \in SealedPhases \/ stageDir # "none") =>
       (stageDir = parentHandle /\ parentHandle \in Handles)
  /\ (syncDir # "none") => syncDir = stageDir

WriterSerialization ==
  /\ (owner \in Writers) <=> (phase \in InFlight)
  /\ contender.result = "wouldBlock" => contender.writer # owner

ContenderRetryUsesFreshProfile ==
  (retryOrigin = "contender" /\ phase \in InFlight \cup ReportedOutcome) =>
    /\ attempts = 1
    /\ verdict = "ok"
    /\ ~requiresTags
    /\ versions[priorGen].requiresTags =>
         /\ phase \in {"decode", "invalid"}
         /\ stage = "none"
         /\ stageDir = "none"
         /\ visibleGen = priorGen
         /\ durableGen = priorDurableGen
         /\ (phase = "invalid") =>
              (result = "invalid" /\ openResult \in {"none", "openedAfterFailure"})

ProfileRetained ==
  \A g \in 1..visibleGen : RetainsProfile(g - 1, versions[g].requiresTags)

OwnershipTransitions ==
  [][ /\ (phase' = "decode" /\ phase # "decode") =>
            (owner = 0 /\ callerDir = TargetDir /\ parentHandle' = TargetDir
             /\ priorGen' = ReadGen(callerDir) /\ priorDurableGen' = durableGen)
      /\ (contender' # contender /\ contender'.result = "wouldBlock") =>
            /\ contender = NoContender
            /\ owner \in Writers
            /\ contender'.writer # owner
            /\ UNCHANGED <<phase, attempt, storage, observations, stagingFiles, result, owner,
                           sealKind, parentHandle, stageDir, syncDir, confirmation, failedResult, namespace>>
      /\ (phase' = "decode" /\ phase # "decode" /\ retryOrigin' = "contender") =>
            /\ phase = "done"
            /\ contender.result = "wouldBlock"
            /\ contender' = NoContender
            /\ owner' = contender.writer
            /\ verdict' = contender.verdict
            /\ requiresTags' = contender.requiresTags
      /\ (phase \in InFlight /\ phase' \in InFlight) =>
            UNCHANGED <<owner, attempt, parentHandle>>
      /\ (phase' \in PreStageFailures /\ phase' # phase) =>
            (phase = "cleanup" /\ stage # "none" /\ stage' = "none" /\ owner' = 0)
      /\ (stage' = "identityLost" /\ stage # "identityLost") =>
            (phase = "sealed" /\ stage = "synced" /\ fault = "rename"
             /\ phase' = "renameUncertain")
      /\ (phase' = "durabilityUnknown" /\ fault' = "rename" /\ phase' # phase) =>
            (phase = "renameUncertain" /\ stage = "identityLost" /\ stage' = stage)
    ]_vars

CallerConfirmationTransitions ==
  [][ /\ (callerBound /\ ~callerBound') =>
            \/ (phase = "fileSync" /\ fault = "pathBindingLost" /\ phase' = "sealed")
            \/ (phase \in {"anchorConfirm", "callerConfirm"} /\ fault = "leafRace"
                /\ UNCHANGED <<protocol, leafDamage>>)
            \/ (phase \in {"parentReopen"} \cup LockedLeafPhases /\ fault = "leafRace"
                /\ UNCHANGED <<protocol, leafLayout, leafDamage>>)
      /\ (~callerBound /\ callerBound') =>
            /\ phase \in {"durabilityUnknown", "crashed", "restarting", "reopened", "done", "readCurrent"}
            /\ UNCHANGED <<protocol, leafLayout, leafDamage>>
      /\ (leafLayout' # leafLayout) =>
            \/ (phase \in {"anchorConfirm", "callerConfirm", "leafOpen", "leafRestat"}
                /\ fault = "leafRace" /\ UNCHANGED <<protocol, leafDamage>>)
            \/ (phase' = "crashed" /\ leafLayout \in MovedLayouts /\ leafLayout' = "normal")
      /\ (leafDamage' # leafDamage) =>
            \/ (phase = "leafRead" /\ fault = "leafRace" /\ leafDamage = "intact"
                /\ LeafAt(parentHandle) = confirmation.openedLeaf
                /\ UNCHANGED <<protocol, callerBound, leafLayout>>)
            \/ (phase' = "crashed" /\ leafDamage' = "intact")
      /\ (phase' = "anchorConfirm" /\ phase # phase') => phase = "pathConfirm"
      /\ (phase' = "callerConfirm" /\ phase # phase') => phase = "anchorConfirm"
      /\ (phase' = "parentReopen" /\ phase # phase') => phase = "callerConfirm"
      /\ (phase' = "leafOpen" /\ phase # phase') => phase = "parentReopen"
      /\ (phase' = "leafRead" /\ phase # phase') => phase = "leafOpen"
      /\ (phase' = "leafRestat" /\ phase # phase') => phase = "leafRead"
      /\ (phase' = "pathChecked" /\ phase # phase') => phase = "leafRestat"
      /\ (phase = "pathConfirm" /\ phase' \in {"anchorConfirm", "durabilityUnknown"}) =>
            /\ UNCHANGED namespace
            /\ confirmation' = [NoConfirmation EXCEPT !.parent = callerDir]
            /\ ((phase' = "anchorConfirm") <=> (callerDir = parentHandle))
      /\ (phase = "anchorConfirm" /\ phase' \in {"callerConfirm", "durabilityUnknown"}) =>
            /\ UNCHANGED namespace
            /\ confirmation' = [confirmation EXCEPT !.anchored = LeafAt(confirmation.parent)]
            /\ ((phase' = "callerConfirm") <=> (confirmation'.anchored = Regular(candidate, 1)))
      /\ (phase = "callerConfirm" /\ phase' \in {"parentReopen", "durabilityUnknown"}) =>
            /\ UNCHANGED namespace
            /\ confirmation.caller = NoCallerStat
            /\ confirmation' = [confirmation EXCEPT !.caller = [dir |-> callerDir, leaf |-> LeafAt(callerDir)]]
            /\ ((phase' = "parentReopen") <=> (confirmation'.caller.leaf = Regular(candidate, 1)))
      /\ (phase = "parentReopen" /\ phase' \in {"leafOpen", "durabilityUnknown"}) =>
            /\ UNCHANGED namespace
            /\ confirmation'.reopenedParent \in ObservedOrFailed(callerDir, "ioError")
            /\ ((phase' = "leafOpen") <=> (confirmation'.reopenedParent = parentHandle))
      /\ (phase = "leafOpen" /\ phase' \in {"leafRead", "durabilityUnknown"}) =>
            /\ UNCHANGED namespace
            /\ confirmation'.openedLeaf \in ObservedOrFailed(OpenNoFollowAt(parentHandle), FailedLeaf)
            /\ ((phase' = "leafRead") <=> (confirmation'.openedLeaf = Regular(candidate, 1)))
      /\ (phase = "leafRead" /\ phase' \in {"leafRestat", "durabilityUnknown"}) =>
            /\ UNCHANGED namespace
            /\ confirmation'.byteCheck \in
                 ObservedOrFailed(CompareThroughEOF(LeafBytes(confirmation.openedLeaf.gen)), "ioError")
            /\ ((phase' = "leafRestat") <=> (confirmation'.byteCheck = "matchedThroughEOF"))
      /\ (phase = "leafRestat" /\ phase' \in {"pathChecked", "durabilityUnknown"}) =>
            /\ UNCHANGED namespace
            /\ confirmation'.finalLeaf \in ObservedOrFailed(LeafAt(parentHandle), FailedLeaf)
            /\ confirmation'.callerDirAtFinalStat = callerDir
            /\ ((phase' = "pathChecked") <=> (confirmation'.finalLeaf = confirmation.openedLeaf))
      /\ (phase # "done" /\ phase' = "done") =>
            /\ phase = "pathChecked"
            /\ CallerBindingSampledAtReopen
            /\ LockedLeafVerified
            /\ UNCHANGED <<namespace, confirmation>>
      /\ (phase = "durabilityUnknown" /\ fault = "pathBindingLost" /\ phase' = "decode") =>
            /\ callerDir = TargetDir
            /\ retryOrigin' = "restored"
            /\ priorGen' = priorDurableGen'
      /\ (phase' = "reopened" /\ (phase = "restarting" \/ readback' # readback)) =>
            /\ openedParent' = callerDir
            /\ openedGen' = ReadGen(callerDir)
            /\ openedBytes' = LeafBytes(openedGen')
            /\ (leafDamage # "intact" /\ openedGen' = visibleGen =>
                 openResult' \in {"rejected", "rejectedAfterFailure"})
            /\ openResult' = OpenLeaf(callerDir, failedResult \in RejectedResults)
      /\ firstCommitSucceeded' = (firstCommitSucceeded \/
            (phase = "pathChecked" /\ phase' = "done" /\ publicationConfirmed'
             /\ CallerBindingSampledAtReopen /\ LockedLeafVerified /\ visibleGen = 1))
    ]_vars

StorageTransitions ==
  [][ /\ (visibleGen' # visibleGen) => (phase' \in {"renamed", "renameUncertain", "crashed"})
      /\ (durableGen' # durableGen) => (phase' \in {"pathConfirm", "crashed"})
      /\ (versions' # versions) => (phase' \in {"renamed", "renameUncertain", "crashed"})
      /\ (phase' = "crashed") => (visibleGen' \in durableGen..visibleGen)
      /\ \A g \in 0..visibleGen : g <= visibleGen' => versions'[g] = versions[g]
    ]_vars

OrphanTransitions ==
  [][ /\ orphanCause # "none" =>
            orphanCause' = (IF phase' = "decode" /\ phase # "decode"
                            THEN "earlierAttempt" ELSE orphanCause)
      /\ (orphanCause = "none" /\ orphanCause' # "none") =>
            /\ StageNameMayRemain
            /\ owner' = 0
            /\ IF orphanCause' = "unlinkFailed"
               THEN /\ \/ phase = "cleanup" /\ phase' \in PreStageFailures
                       \/ phase = "renameUncertain" /\ phase' = "durabilityUnknown"
                    /\ UNCHANGED storage
               ELSE /\ orphanCause' = "processDeath"
                    /\ phase' = "crashed"
                    /\ stage' = "none"
    ]_vars

ConfirmedSyncCrashRequiresReopen ==
  durableSyncAtCrash => phase \in {"crashed", "restarting", "reopened"}

FailureOutcomeSurvivesRestart ==
  (phase \in {"crashed", "restarting", "reopened"}
   /\ failedResult \in RejectedResults) =>
     /\ result = "none"
     /\ openResult \in NonSuccessOpenResults

BoundaryGenerationsAgree ==
  phase \in {"ready", "reopened", "readCurrent"} =>
    /\ durableGen = visibleGen
    /\ result = "none"
    /\ ~dirSynced

EventuallyResolved ==
  (phase \in InFlight) ~> (phase \in Resolved)

EventuallyRecovered ==
  (phase = "crashed") ~> (phase = "reopened")

ReplacementOpened ==
  /\ openedParent = TargetDir
  /\ openResult = "opened"
  /\ openedGen = OrdinaryMaxGen
  /\ openedBytes = "replacement"
  /\ diskGen = OrdinaryMaxGen
  /\ diskSeal = "typed"
  /\ firstGenerationOpened
  /\ generation2SuccessConfirmed

HappyWitness == phase = "readCurrent" /\ ReplacementOpened

ConfirmedRestartWitness ==
  /\ phase = "reopened"
  /\ durableSyncAtCrash
  /\ ReplacementOpened
  /\ RecoveredBytes = "replacement"

RejectedReplacementBaseline ==
  /\ firstGenerationOpened
  /\ durableGen = 1
  /\ failedResult = "diskFull"
  /\ attempts = 0
  /\ priorGen = 1
  /\ candidate = visibleGen + 1
  /\ visibleGen = priorGen
  /\ diskGen = visibleGen
  /\ durableGen = diskGen
  /\ stage = "none"
  /\ firstCommitSucceeded
  /\ rejectedAfterSuccess
  /\ openResult = "openedAfterFailure"
  /\ openedParent = TargetDir
  /\ openedGen = priorGen
  /\ openedBytes = "baseline"

FailureWitness ==
  /\ phase = "diskFull"
  /\ result = "diskFull"
  /\ RejectedReplacementBaseline

RejectedRestartWitness ==
  /\ phase = "reopened"
  /\ result = "none"
  /\ RejectedReplacementBaseline
  /\ RecoveredBytes = "baseline"

OrphanRejectionWitness == FailureWitness /\ orphanCause = "unlinkFailed"
OrphanRejectedRecoveryWitness == RejectedRestartWitness /\ orphanCause = "unlinkFailed"

OrphanDeathRecoveryWitness ==
  /\ phase = "reopened"
  /\ orphanCause = "processDeath"
  /\ firstGenerationOpened
  /\ ~durableSyncAtCrash
  /\ priorGen = 1
  /\ visibleGen = priorGen
  /\ candidate = OrdinaryMaxGen
  /\ attempts = 0
  /\ failedResult = "none"
  /\ result = "none"
  /\ openedParent = TargetDir
  /\ openedGen = priorGen
  /\ openResult = "opened"
  /\ RecoveredBytes = "baseline"

UnknownReplacementWitness ==
  /\ phase = "durabilityUnknown"
  /\ result = "durabilityUnknown"
  /\ fault = "fsyncPost"
  /\ priorGen = 1
  /\ visibleGen = priorGen + 1
  /\ durableGen = priorGen
  /\ diskGen = priorGen
  /\ versions[diskGen].bytes = "baseline"
  /\ versions[visibleGen].bytes = "replacement"
  /\ openResult = "none"
  /\ failedResult = "none"
  /\ firstGenerationOpened
  /\ diskSeal = "typed"
  /\ ConsumerAccepts(diskVerdict)
  /\ sealKind = "typed"
  /\ stage = "none"

EdgeWitness ==
  /\ UnknownReplacementWitness
  /\ contender.result = "wouldBlock"
  /\ fault = "fsyncPost"
  /\ syncDir = parentHandle
  /\ confirmation = NoConfirmation
  /\ ~dirSynced
  /\ durableGen = priorGen
  /\ diskGen = priorGen

IndeterminateRenameWitness(replaced) ==
  /\ phase = "durabilityUnknown"
  /\ RenameIdentityUnconfirmed
  /\ result = "durabilityUnknown"
  /\ firstGenerationOpened
  /\ attempts = 0
  /\ priorGen = 1
  /\ durableGen = priorGen
  /\ candidate = OrdinaryMaxGen
  /\ stage = "identityLost"
  /\ syncDir = "none"
  /\ visibleGen = (IF replaced THEN candidate ELSE priorGen)
  /\ versions[visibleGen].bytes = (IF replaced THEN "replacement" ELSE "baseline")

NotReachedIndeterminateRenameReplaced == ~IndeterminateRenameWitness(TRUE)
NotReachedIndeterminateRenameRetained == ~IndeterminateRenameWitness(FALSE)

PathBindingLossWitness ==
  /\ phase = "durabilityUnknown"
  /\ result = "durabilityUnknown"
  /\ fault = "pathBindingLost"
  /\ priorGen = 1
  /\ visibleGen = priorGen + 1
  /\ durableGen = visibleGen
  /\ diskGen = visibleGen
  /\ openResult = "none"
  /\ firstGenerationOpened
  /\ firstCommitSucceeded
  /\ diskSeal = "typed"
  /\ ConsumerAccepts(diskVerdict)
  /\ dirSynced
  /\ syncDir = stageDir
  /\ stage = "none"
  /\ ~publicationConfirmed
  /\ ~callerBound
  /\ confirmation = [NoConfirmation EXCEPT !.parent = AlternateDir]
  /\ OpenLeaf(callerDir, FALSE) = "absent"
  /\ versions[diskGen].bytes = "replacement"

PathBindingRecoveryBase ==
  /\ phase = "reopened"
  /\ fault = "pathBindingLost"
  /\ priorGen = 0
  /\ durableSyncAtCrash
  /\ ~firstCommitSucceeded
  /\ ~firstGenerationOpened
  /\ result = "none"
  /\ diskGen = 1

PathBindingRecoveryWitness ==
  /\ PathBindingRecoveryBase
  /\ callerDir = AlternateDir
  /\ openedParent = AlternateDir
  /\ openedGen = 0
  /\ openResult = "absent"
  /\ RecoveredBytes = "none"

RestoredBindingRecoveryWitness ==
  /\ PathBindingRecoveryBase
  /\ callerDir = TargetDir
  /\ openedParent = TargetDir
  /\ openedGen = 1
  /\ openResult = "opened"
  /\ RecoveredBytes = "baseline"

RestoredRetryWitness ==
  /\ phase = "readCurrent"
  /\ retryOrigin = "restored"
  /\ attempts = 1
  /\ priorGen = 1
  /\ openedParent = TargetDir
  /\ openResult = "opened"
  /\ openedGen = OrdinaryMaxGen
  /\ openedBytes = "replacement"

LeafRaceRejected ==
  /\ phase = "durabilityUnknown"
  /\ fault = "leafRace"
  /\ result = "durabilityUnknown"
  /\ dirSynced /\ syncDir = parentHandle
  /\ durableGen = candidate

CrossLookupWitness ==
  /\ LeafRaceRejected
  /\ leafLayout = "normal"
  /\ callerDir = AlternateDir
  /\ confirmation.parent = parentHandle
  /\ confirmation.anchored = Regular(candidate, 1)
  /\ confirmation.caller = [dir |-> AlternateDir, leaf |-> NoLeaf]
  /\ OpenLeaf(callerDir, FALSE) = "absent"
  /\ LeafAt(parentHandle) = Regular(candidate, 1)

MovedBeforeAnchorWitness ==
  /\ LeafRaceRejected
  /\ leafLayout = "movedWithSubstitute"
  /\ callerDir = AlternateDir
  /\ confirmation.parent = parentHandle
  /\ confirmation.anchored.kind = "substitute"
  /\ confirmation.caller = NoCallerStat
  /\ confirmation.reopenedParent = "none"
  /\ LeafAt(callerDir) = Regular(candidate, 1)

MovedAfterAnchorWitness ==
  /\ LeafRaceRejected
  /\ leafLayout = "moved"
  /\ callerDir = AlternateDir
  /\ confirmation.parent = parentHandle
  /\ confirmation.anchored = Regular(candidate, 1)
  /\ confirmation.caller = [dir |-> AlternateDir, leaf |-> Regular(candidate, 1)]
  /\ confirmation.reopenedParent = AlternateDir
  /\ LeafAt(parentHandle) = NoLeaf

SymlinkLeafWitness ==
  /\ LeafRaceRejected
  /\ callerDir = TargetDir
  /\ confirmation.parent = parentHandle
  /\ confirmation.anchored.kind = "symlink"
  /\ confirmation.caller = NoCallerStat
  /\ ReadGen(callerDir) = candidate

LinkedLeafWitness ==
  /\ LeafRaceRejected
  /\ callerDir = TargetDir
  /\ confirmation.parent = parentHandle
  /\ confirmation.anchored = Regular(candidate, 2)
  /\ confirmation.caller = NoCallerStat

SameInodeRewriteWitness ==
  /\ LeafRaceRejected
  /\ CallerBindingSampledAtReopen
  /\ callerBound /\ leafLayout = "normal"
  /\ leafDamage = "rewritten"
  /\ confirmation.anchored = Regular(candidate, 1)
  /\ confirmation.openedLeaf = LeafAt(parentHandle)
  /\ confirmation.openedLeaf = Regular(candidate, 1)
  /\ confirmation.byteCheck = "different"
  /\ confirmation.finalLeaf = UncheckedLeaf
  /\ OpenLeaf(callerDir, FALSE) = "rejected"

MismatchedFinalParentWitness ==
  /\ LeafRaceRejected
  /\ leafLayout = "normal"
  /\ callerDir = AlternateDir
  /\ CallerBindingSyncedAtStat
  /\ confirmation.parent = parentHandle
  /\ confirmation.anchored = Regular(candidate, 1)
  /\ confirmation.reopenedParent = AlternateDir
  /\ confirmation.openedLeaf = UncheckedLeaf
  /\ OpenLeaf(callerDir, FALSE) = "absent"
  /\ LeafAt(parentHandle) = Regular(candidate, 1)

LateRetargetWitness ==
  /\ phase = "done"
  /\ fault = "leafRace"
  /\ leafLayout = "normal"
  /\ callerDir = AlternateDir
  /\ CallerBindingSampledAtReopen
  /\ LockedLeafVerified
  /\ confirmation.callerDirAtFinalStat = parentHandle
  /\ OpenLeaf(callerDir, FALSE) = "absent"
  /\ LeafAt(parentHandle) = Regular(candidate, 1)
  /\ publicationConfirmed

UnknownRetryRecovered ==
  /\ phase = "reopened"
  /\ firstGenerationOpened
  /\ retryOrigin = "unknownTwice"
  /\ retryVisibleOpened
  /\ failedResult = "diskFull"
  /\ result = "none"
  /\ attempts = MaxRetries
  /\ priorDurableGen = 1
  /\ priorGen = MaxGen - 1
  /\ openResult = "openedAfterFailure"

NotReachedUnknownRetryOlder ==
  ~(UnknownRetryRecovered /\ openedGen = priorDurableGen
    /\ openedBytes = "baseline" /\ RecoveredBytes = "baseline")
NotReachedUnknownRetryReplacement ==
  ~(UnknownRetryRecovered /\ openedGen = priorGen
    /\ openedBytes = "retryReplacement" /\ RecoveredBytes = "retryReplacement")

InvalidBytesRetainOldStateWitness ==
  /\ phase = "invalid"
  /\ firstGenerationOpened
  /\ verdict = "ok"
  /\ ProfileAdmissible
  /\ candidateBytes = "malformed"
  /\ priorGen = 1
  /\ visibleGen = priorGen
  /\ durableGen = priorDurableGen
  /\ versions[priorGen].bytes = "baseline"
  /\ result = "invalid"
  /\ failedResult = "invalid"
  /\ rejectedAfterSuccess
  /\ openResult = "openedAfterFailure"
  /\ openedGen = priorGen
  /\ openedBytes = "baseline"
  /\ ReaderAccepts(versions[visibleGen].bytes)

ContenderDowngradeWitness ==
  /\ phase = "invalid"
  /\ retryOrigin = "contender"
  /\ ReaderAccepts(candidateBytes)
  /\ firstGenerationOpened
  /\ priorGen = OrdinaryMaxGen
  /\ visibleGen = priorGen
  /\ durableGen = priorGen
  /\ ~versions[1].requiresTags
  /\ versions[priorGen].requiresTags
  /\ verdict = "ok"
  /\ ~requiresTags
  /\ stage = "none"
  /\ stageDir = "none"
  /\ result = "invalid"
  /\ openedGen = priorGen
  /\ openResult = "openedAfterFailure"

UnknownRetrySuccessWitness ==
  /\ phase = "reopened"
  /\ firstGenerationOpened
  /\ retryOrigin = "unknownTwice"
  /\ attempts = MaxRetries
  /\ priorDurableGen = 1
  /\ priorGen = MaxGen - 1
  /\ visibleGen = MaxGen
  /\ durableGen = MaxGen
  /\ durableSyncAtCrash
  /\ openedParent = TargetDir
  /\ openedGen = MaxGen
  /\ openResult = "opened"
  /\ openedBytes = "thirdReplacement"
  /\ RecoveredBytes = "thirdReplacement"

ExhaustedUnknownRetryWitness ==
  /\ phase = "durabilityUnknown"
  /\ firstGenerationOpened
  /\ retryOrigin = "unknownTwice"
  /\ attempts = MaxRetries
  /\ fault = "fsyncPost"
  /\ result = "durabilityUnknown"
  /\ ~dirSynced
  /\ durableGen = 1
  /\ priorGen = MaxGen - 1
  /\ visibleGen = MaxGen
  /\ versions[durableGen].bytes = "baseline"
  /\ versions[visibleGen].bytes = "thirdReplacement"
  /\ openResult = "none"

NotReachedContenderDowngrade == ~ContenderDowngradeWitness
NotReachedInvalidBytesRetainOldState == ~InvalidBytesRetainOldStateWitness
NotReachedUnknownRetrySuccess == ~UnknownRetrySuccessWitness
NotReachedExhaustedUnknownRetry == ~ExhaustedUnknownRetryWitness

WrongDirectoryWitness ==
  /\ stageDir = "A"
  /\ syncDir = "B"
  /\ phase = "done"
  /\ dirSynced

FrameOnlyPublicationWitness ==
  /\ phase = "reopened"
  /\ verdict \in DigestValidButTypedInvalid
  /\ diskVerdict = verdict
  /\ diskSeal = "digestOnly"
  /\ diskGen >= 1
  /\ visibleGen = diskGen
  /\ openedGen = diskGen
  /\ openResult = "rejected"

NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedConfirmedRestart == ~ConfirmedRestartWitness
NotReachedRejectedRestart == ~RejectedRestartWitness
NotReachedOrphanRejection == ~OrphanRejectionWitness
NotReachedOrphanRejectedRecovery == ~OrphanRejectedRecoveryWitness
NotReachedOrphanDeathRecovery == ~OrphanDeathRecoveryWitness
NotReachedPathBindingLoss == ~PathBindingLossWitness
NotReachedPathBindingRecovery == ~PathBindingRecoveryWitness
NotReachedRestoredBindingRecovery == ~RestoredBindingRecoveryWitness
NotReachedRestoredRetry == ~RestoredRetryWitness
NotReachedCrossLookup == ~CrossLookupWitness
NotReachedMovedBeforeAnchor == ~MovedBeforeAnchorWitness
NotReachedMovedAfterAnchor == ~MovedAfterAnchorWitness
NotReachedSymlinkLeaf == ~SymlinkLeafWitness
NotReachedLinkedLeaf == ~LinkedLeafWitness
NotReachedSameInodeRewrite == ~SameInodeRewriteWitness
NotReachedMismatchedFinalParent == ~MismatchedFinalParentWitness
NotReachedLateRetarget == ~LateRetargetWitness
NotReachedWrongDirectory == ~WrongDirectoryWitness
NotReachedFrameOnlyPublication == ~FrameOnlyPublicationWitness

====
