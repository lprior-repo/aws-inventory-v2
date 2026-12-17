---- MODULE AssessmentAis09 ----
EXTENDS Naturals, Sequences, FiniteSets

Keys == {"k1", "k2"}
Request == <<"k1", "k2">>
MaxGen == 2
EmptyRows == [k \in Keys |-> "absent"]
ActivePhases == {"readingMeta", "readingRows", "validating", "ready"}
Phases == {"idle", "readingMeta", "readingRows", "validating", "ready", "done", "cancelled", "invalid"}
RowStates == {"absent", "complete", "partial", "inaccessible", "unsupported", "failed", "unobserved"}
MetaAt(g) ==
    [sweep_id |-> "sweep-1",
     account |-> "acct-1",
     partition |-> "aws",
     started_at |-> 1,
     ended_at |-> IF g = 1 THEN 0 ELSE g,
     completed |-> g > 1]

MetaRecords == {MetaAt(g) : g \in 1..MaxGen}
NoMeta == [sweep_id |-> "", account |-> "", partition |-> "", started_at |-> 0, ended_at |-> 0, completed |-> FALSE]
PubRowSet == { [key |-> k, state |-> s, observed_at |-> o, detail |-> d] :
               k \in Keys, s \in RowStates, o \in 0..MaxGen, d \in {"none", "failure", "explicit"} }

WriterRows ==
    [k \in Keys |-> IF k = "k1" THEN "complete" ELSE "failed"]

InitialRows ==
    { [k \in Keys |-> IF k = "k1" THEN "failed" ELSE "absent"],
      [k \in Keys |-> IF k = "k1" THEN "unobserved" ELSE "failed"],
      [k \in Keys |-> IF k = "k1" THEN "absent" ELSE "unobserved"],
      EmptyRows }

InitHistory(r) ==
    [g \in 1..MaxGen |-> IF g = 1 THEN r ELSE EmptyRows]

PubRow(g, rows, key) ==
    [key |-> key,
     state |-> rows[key],
     observed_at |-> IF rows[key] = "absent" THEN 0 ELSE g,
     detail |-> IF rows[key] = "failed" THEN "failure"
                ELSE IF rows[key] = "unobserved" THEN "explicit"
                ELSE "none"]

ExportRows(g, rows) ==
    <<PubRow(g, rows, Request[1]), PubRow(g, rows, Request[2])>>

VARIABLES phase, dbGen, metaAt, rowsAt,
          pinnedGen, localMetaGen, localRowsGen, localMeta, localRows, validated,
          pubValid, pubMeta, pubMetaGen, pubRowsGen, pubRows,
          writeDuringAttempt, rolledBack, startedWithPublication,
          cancelledAfterSuccess, everCancelled, afterCancelAttempt, retryPublished
vars == <<phase, dbGen, metaAt, rowsAt,
          pinnedGen, localMetaGen, localRowsGen, localMeta, localRows, validated,
          pubValid, pubMeta, pubMetaGen, pubRowsGen, pubRows,
          writeDuringAttempt, rolledBack, startedWithPublication,
          cancelledAfterSuccess, everCancelled, afterCancelAttempt, retryPublished>>

Init ==
    /\ phase = "idle"
    /\ dbGen = 1
    /\ metaAt = [g \in 1..MaxGen |-> MetaAt(g)]
    /\ rowsAt \in { InitHistory(r) : r \in InitialRows }
    /\ pinnedGen = 0
    /\ localMetaGen = 0
    /\ localRowsGen = 0
    /\ localMeta = NoMeta
    /\ localRows = EmptyRows
    /\ validated = FALSE
    /\ pubValid = FALSE
    /\ pubMeta = NoMeta
    /\ pubMetaGen = 0
    /\ pubRowsGen = 0
    /\ pubRows = <<>>
    /\ writeDuringAttempt = FALSE
    /\ rolledBack = FALSE
    /\ startedWithPublication = FALSE
    /\ cancelledAfterSuccess = FALSE
    /\ everCancelled = FALSE
    /\ afterCancelAttempt = FALSE
    /\ retryPublished = FALSE

StartRead ==
    /\ phase \in {"idle", "done", "cancelled", "invalid"}
    /\ phase' = "readingMeta"
    /\ pinnedGen' = dbGen
    /\ localMetaGen' = 0
    /\ localRowsGen' = 0
    /\ localMeta' = NoMeta
    /\ localRows' = EmptyRows
    /\ validated' = FALSE
    /\ writeDuringAttempt' = FALSE
    /\ rolledBack' = FALSE
    /\ startedWithPublication' = pubValid
    /\ cancelledAfterSuccess' = FALSE
    /\ afterCancelAttempt' = everCancelled
    /\ UNCHANGED <<dbGen, metaAt, rowsAt, pubValid, pubMeta, pubMetaGen,
                    pubRowsGen, pubRows, everCancelled, retryPublished>>

ReadMeta ==
    /\ phase = "readingMeta"
    /\ phase' = "readingRows"
    /\ localMetaGen' = pinnedGen
    /\ localMeta' = metaAt[pinnedGen]
    /\ UNCHANGED <<dbGen, metaAt, rowsAt, pinnedGen, localRowsGen, localRows,
                    validated, pubValid, pubMeta, pubMetaGen, pubRowsGen,
                    pubRows, writeDuringAttempt, rolledBack,
                    startedWithPublication, cancelledAfterSuccess, everCancelled,
                    afterCancelAttempt, retryPublished>>

ReadRows ==
    /\ phase = "readingRows"
    /\ phase' = "validating"
    /\ localRowsGen' \in {pinnedGen, dbGen}
    /\ localRows' = rowsAt[localRowsGen']
    /\ UNCHANGED <<dbGen, metaAt, rowsAt, pinnedGen, localMetaGen, localMeta,
                    validated, pubValid, pubMeta, pubMetaGen, pubRowsGen,
                    pubRows, writeDuringAttempt, rolledBack,
                    startedWithPublication, cancelledAfterSuccess, everCancelled,
                    afterCancelAttempt, retryPublished>>

ValidateMatch ==
    /\ phase = "validating"
    /\ localMetaGen = localRowsGen
    /\ phase' = "ready"
    /\ validated' = TRUE
    /\ UNCHANGED <<dbGen, metaAt, rowsAt, pinnedGen, localMetaGen, localRowsGen,
                    localMeta, localRows, pubValid, pubMeta, pubMetaGen,
                    pubRowsGen, pubRows, writeDuringAttempt, rolledBack,
                    startedWithPublication, cancelledAfterSuccess, everCancelled,
                    afterCancelAttempt, retryPublished>>

ValidateMismatch ==
    /\ phase = "validating"
    /\ localMetaGen # localRowsGen
    /\ phase' = "invalid"
    /\ validated' = FALSE
    /\ UNCHANGED <<dbGen, metaAt, rowsAt, pinnedGen, localMetaGen, localRowsGen,
                    localMeta, localRows, pubValid, pubMeta, pubMetaGen,
                    pubRowsGen, pubRows, writeDuringAttempt, rolledBack,
                    startedWithPublication, cancelledAfterSuccess, everCancelled,
                    afterCancelAttempt, retryPublished>>

Publish ==
    /\ phase = "ready"
    /\ validated
    /\ phase' = "done"
    /\ validated' = FALSE
    /\ pubValid' = TRUE
    /\ pubMeta' = localMeta
    /\ pubMetaGen' = localMetaGen
    /\ pubRowsGen' = localRowsGen
    /\ pubRows' = ExportRows(localRowsGen, localRows)
    /\ retryPublished' = (retryPublished \/ afterCancelAttempt)
    /\ UNCHANGED <<dbGen, metaAt, rowsAt, pinnedGen, localMetaGen, localRowsGen,
                    localMeta, localRows, writeDuringAttempt, rolledBack,
                    startedWithPublication, cancelledAfterSuccess, everCancelled, afterCancelAttempt>>

Cancel ==
    /\ phase \in ActivePhases
    /\ phase' = "cancelled"
    /\ rolledBack' = TRUE
    /\ cancelledAfterSuccess' = startedWithPublication
    /\ everCancelled' = TRUE
    /\ pinnedGen' = 0
    /\ localMetaGen' = 0
    /\ localRowsGen' = 0
    /\ localMeta' = NoMeta
    /\ localRows' = EmptyRows
    /\ validated' = FALSE
    /\ writeDuringAttempt' = FALSE
    /\ UNCHANGED <<dbGen, metaAt, rowsAt, pubValid, pubMeta, pubMetaGen,
                    pubRowsGen, pubRows, startedWithPublication,
                    afterCancelAttempt, retryPublished>>

WriterCommit ==
    /\ dbGen < MaxGen
    /\ dbGen' = dbGen + 1
    /\ metaAt' = [metaAt EXCEPT ![dbGen + 1] = MetaAt(dbGen + 1)]
    /\ rowsAt' = [rowsAt EXCEPT ![dbGen + 1] = WriterRows]
    /\ writeDuringAttempt' = (phase \in ActivePhases)
    /\ UNCHANGED <<phase, pinnedGen, localMetaGen, localRowsGen, localMeta,
                    localRows, validated, pubValid, pubMeta, pubMetaGen,
                    pubRowsGen, pubRows, rolledBack, startedWithPublication,
                    cancelledAfterSuccess, everCancelled, afterCancelAttempt,
                    retryPublished>>

Next ==
    \/ StartRead \/ ReadMeta \/ ReadRows \/ ValidateMatch \/ ValidateMismatch
    \/ Publish \/ Cancel \/ WriterCommit

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ dbGen \in 1..MaxGen
    /\ metaAt \in [1..MaxGen -> MetaRecords]
    /\ rowsAt \in [1..MaxGen -> [Keys -> RowStates]]
    /\ pinnedGen \in 0..MaxGen
    /\ localMetaGen \in 0..MaxGen
    /\ localRowsGen \in 0..MaxGen
    /\ localMeta \in {NoMeta} \cup MetaRecords
    /\ localRows \in [Keys -> RowStates]
    /\ validated \in BOOLEAN
    /\ pubValid \in BOOLEAN
    /\ pubMeta \in {NoMeta} \cup MetaRecords
    /\ pubMetaGen \in 0..MaxGen
    /\ pubRowsGen \in 0..MaxGen
    /\ pubRows \in Seq(PubRowSet)
    /\ writeDuringAttempt \in BOOLEAN
    /\ rolledBack \in BOOLEAN
    /\ startedWithPublication \in BOOLEAN
    /\ cancelledAfterSuccess \in BOOLEAN
    /\ everCancelled \in BOOLEAN
    /\ afterCancelAttempt \in BOOLEAN
    /\ retryPublished \in BOOLEAN

SnapshotPinned ==
    phase \in {"readingMeta", "readingRows", "validating", "ready"} =>
        /\ pinnedGen >= 1
        /\ pinnedGen <= dbGen

ReadMetaPinned ==
    phase \in {"readingRows", "validating", "ready"} =>
        /\ localMetaGen = pinnedGen
        /\ localMeta = metaAt[pinnedGen]

ReadRowsPinned ==
    /\ phase \in {"ready", "done"} =>
        /\ localRowsGen = pinnedGen
        /\ localRows = rowsAt[pinnedGen]
    /\ phase = "invalid" => localRowsGen # pinnedGen /\ ~validated

ValidatedOnlyMatching ==
    validated =>
        /\ phase = "ready"
        /\ localMetaGen = localRowsGen
        /\ localMetaGen = pinnedGen
        /\ pinnedGen >= 1
        /\ pinnedGen <= dbGen
        /\ localMeta = metaAt[pinnedGen]
        /\ localRows = rowsAt[pinnedGen]

NoTornPublication ==
    pubValid => pubMetaGen = pubRowsGen

NoStalePublication ==
    pubValid =>
        /\ pubMetaGen >= 1
        /\ pubMetaGen <= dbGen
        /\ pubMeta = metaAt[pubMetaGen]
        /\ pubRows = ExportRows(pubRowsGen, rowsAt[pubRowsGen])

NoPartialPublication ==
    pubValid =>
        /\ Len(pubRows) = Len(Request)
        /\ Len(pubRows) = 2
        /\ pubRows[1].key = Request[1]
        /\ pubRows[2].key = Request[2]
        /\ pubRows[1].state = rowsAt[pubRowsGen][Request[1]]
        /\ pubRows[2].state = rowsAt[pubRowsGen][Request[2]]

PublicationAtomic ==
    pubValid =>
        /\ pubMetaGen = pubRowsGen
        /\ pubMetaGen >= 1
        /\ pubMetaGen <= dbGen
        /\ pubMeta = metaAt[pubMetaGen]
        /\ pubRowsGen = pubMetaGen
        /\ Len(pubRows) = Len(Request)
        /\ pubRows = ExportRows(pubRowsGen, rowsAt[pubRowsGen])

PublishedPinMatchesSnapshot ==
    phase = "done" /\ pubValid => pubMetaGen = pinnedGen

OrderedScopesRetained ==
    pubValid =>
        /\ Len(pubRows) = 2
        /\ pubRows[1].key = Request[1]
        /\ pubRows[2].key = Request[2]

NoLostAbsentScopes ==
    pubValid =>
        \A i \in 1..Len(Request) :
            rowsAt[pubRowsGen][Request[i]] = "absent" =>
                /\ i <= Len(pubRows)
                /\ pubRows[i].key = Request[i]
                /\ pubRows[i].state = "absent"

ObservationEvidenceExact ==
    pubValid =>
        /\ Len(pubRows) = Len(Request)
        /\ \A i \in 1..Len(Request) :
            /\ pubRows[i].key = Request[i]
            /\ pubRows[i].state = rowsAt[pubRowsGen][Request[i]]
            /\ (pubRows[i].state = "absent" => pubRows[i].observed_at = 0)
            /\ (pubRows[i].state \in {"failed", "unobserved"} =>
                pubRows[i].observed_at = pubRowsGen)

CancelRollback ==
    phase = "cancelled" =>
        /\ rolledBack
        /\ pinnedGen = 0
        /\ localMetaGen = 0
        /\ localRowsGen = 0
        /\ localMeta = NoMeta
        /\ localRows = EmptyRows
        /\ ~validated
        /\ ~writeDuringAttempt

CancelWithoutPriorSuccessUnpublished ==
    phase = "cancelled" /\ ~startedWithPublication => ~pubValid

RollbackKeepsPriorPublication ==
    phase = "cancelled" /\ startedWithPublication => pubValid

RetryAfterCancel ==
    retryPublished => everCancelled /\ pubValid

ReachedHappy ==
    /\ phase = "done"
    /\ pubValid
    /\ writeDuringAttempt
    /\ pubMetaGen = pinnedGen
    /\ pubMetaGen < dbGen
    /\ pubRows = ExportRows(pubMetaGen, rowsAt[pubMetaGen])

ReachedEdge ==
    /\ phase = "done"
    /\ pubValid
    /\ Len(pubRows) = 2
    /\ rowsAt[pubRowsGen][Request[1]] = "absent"
    /\ rowsAt[pubRowsGen][Request[2]] = "absent"
    /\ pubRows[1].key = Request[1]
    /\ pubRows[2].key = Request[2]
    /\ pubRows[1].state = "absent"
    /\ pubRows[2].state = "absent"

ReachedFailure ==
    /\ phase = "cancelled"
    /\ rolledBack
    /\ cancelledAfterSuccess
    /\ pubValid
    /\ retryPublished
    /\ pubRows = ExportRows(pubRowsGen, rowsAt[pubRowsGen])

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====
