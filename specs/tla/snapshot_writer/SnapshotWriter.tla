---- MODULE SnapshotWriter ----
EXTENDS Integers, FiniteSets, TLC

CONSTANTS
    Writers,
    Variant,
    MaxVersion,
    Faults,
    Sizes,
    StoredTimes,
    Scopes,
    RawOrders,
    InitDirChoices,
    EncoderModes,
    MaxClock,
    DirCap,
    MaxFiles,
    MaxSealIter,
    MaxCrashes

VARIABLES
    db, ver, clock, enc, vis, lock, crashes, initOK,
    pc, reason, pin, verA, verB, dA, dB, started, finished, cand, seal,
    tmp, tmpDur, touched, base

envVars == <<db, ver, clock, enc, vis, lock, crashes, initOK>>
wVars == <<pc, reason, pin, verA, verB, dA, dB, started, finished, cand, seal,
           tmp, tmpDur, touched, base>>
vars == <<envVars, wVars>>

-----------------------------------------------------------------------------

Coverage == [Scopes -> {"complete", "partial"}]
Data == [fault : Faults, size : Sizes, maxTime : StoredTimes, cov : Coverage,
         tagged : SUBSET Scopes, rawSorted : RawOrders]
Default == [fault |-> "none", size |-> 1, maxTime |-> 1,
            cov |-> [s \in Scopes |-> "complete"], tagged |-> {},
            rawSorted |-> TRUE]
CatalogFaults == {"catalog_other", "catalog_absent"}
BoundFaultsA == {"resources", "section"}
CompleteIn(cov) == {s \in Scopes : cov[s] = "complete"}

Enc(d, p) ==
    IF enc = "monotone"
    THEN 1 + (IF d + p < 3 THEN 1 ELSE 2)
    ELSE IF d % 2 = 0 THEN d + 1 ELSE d - 1

RECURSIVE Fix(_, _, _)
Fix(d, p, k) == IF k = 0 \/ Enc(d, p) = d THEN d ELSE Fix(Enc(d, p), p, k - 1)

Refusal(a, b, st, fin) ==
    IF Variant # "skip_catalog" /\ a.fault \in CatalogFaults THEN "catalog"
    ELSE IF st > fin THEN "clock"
    ELSE IF Variant # "skip_validate_and_bounds"
            /\ (a.fault \in BoundFaultsA \/ b.fault = "scopes") THEN "bounds"
    ELSE IF Variant # "skip_time_check" /\ b.maxTime > fin THEN "future"
    ELSE "none"

Build(a, b, st, fin) ==
    [cat      |-> IF a.fault \in CatalogFaults THEN "mismatch" ELSE "match",
     bound    |-> IF a.fault \in BoundFaultsA \/ b.fault = "scopes" THEN "over" ELSE "ok",
     size     |-> a.size,
     sorted   |-> IF Variant = "skip_sort" THEN a.rawSorted ELSE TRUE,
     hist     |-> IF Variant = "keep_catalog_hash" THEN "catalog" ELSE "none",
     tags     |-> IF Variant = "tags_unfiltered" THEN b.tagged
                  ELSE b.tagged \cap CompleteIn(b.cov),
     cov      |-> b.cov,
     complete |-> IF Variant = "claim_complete" THEN TRUE
                  ELSE CompleteIn(b.cov) = Scopes,
     maxTime  |-> b.maxTime,
     started  |-> st,
     finished |-> fin,
     dir      |-> 0]

FileOpens(f) ==
    /\ f.sorted
    /\ f.bound = "ok"
    /\ f.started <= f.finished
    /\ f.tags \subseteq CompleteIn(f.cov)
    /\ f.complete => CompleteIn(f.cov) = Scopes
    /\ Enc(f.dir, f.size) = f.dir

-----------------------------------------------------------------------------

Name(e) == <<e.origin, e.f>>
Put(V, e) == {x \in V : Name(x) # Name(e)} \cup {e}
Drop(V, e) == {x \in V : Name(x) # Name(e)}
EntryOpens(e) == e.content = "full" /\ FileOpens(e.f)

RECURSIVE Sum(_)
Sum(S) == IF S = {} THEN 0
          ELSE LET e == CHOOSE x \in S : TRUE IN e.f.size + Sum(S \ {e})

SameContent(f, g) ==
    [f EXCEPT !.started = 0, !.finished = 0] = [g EXCEPT !.started = 0, !.finished = 0]

Latest(V) == {e \in V : \A x \in V : x.f.finished <= e.f.finished}

DistinctDigests(V) ==
    \A e1, e2 \in V :
        (e1 # e2 /\ e1.content = "full" /\ e2.content = "full") => e1.f # e2.f

DirAccepts(V) ==
    /\ \A e \in V : EntryOpens(e)
    /\ Sum(V) <= DirCap
    /\ Cardinality(V) <= MaxFiles
    /\ DistinctDigests(V)

Unchanged(V, f) ==
    CASE Variant = "byte_dedup"    -> \E e \in V : e.f = f
      [] Variant = "unchanged_any" -> \E e \in V : SameContent(e.f, f)
      [] OTHER -> Latest(V) # {} /\ \A e \in Latest(V) : SameContent(e.f, f)
Admission(V, f) ==
    IF ~DirAccepts(V) THEN "history_invalid"
    ELSE IF Unchanged(V, f) THEN "unchanged"
    ELSE IF Variant \notin {"skip_monotone", "byte_dedup"}
            /\ \E e \in V : e.f.finished >= f.finished THEN "stale"
    ELSE IF Variant # "ignore_count" /\ Cardinality(V) + 1 > MaxFiles THEN "count"
    ELSE IF Variant # "ignore_budget" /\ Sum(V) + f.size > DirCap THEN "budget"
    ELSE "ok"

PreFile(d) == LET f == [Build(d, d, 1, 1) EXCEPT !.complete = CompleteIn(d.cov) = Scopes]
              IN [f EXCEPT !.dir = Fix(0, f.size, MaxSealIter)]
PreEntry(d, content) ==
    [origin |-> "pre", f |-> PreFile(d), src |-> <<0, 0>>,
     content |-> content, dcontent |-> content, durName |-> TRUE]
InitDir(choice, d) ==
    CASE choice = "empty" -> {}
      [] choice = "copy"  -> {PreEntry(d, "full")}
      [] choice = "other" -> {PreEntry(Default, "full")}
      [] choice = "bad"   -> {PreEntry(d, "partial")}

WriterEntry(w, content, dcontent) ==
    [origin |-> "writer", f |-> cand[w], src |-> <<verA[w], verB[w]>>,
     content |-> content, dcontent |-> dcontent, durName |-> FALSE]
Mine(w) == {e \in vis : e.origin = "writer" /\ e.f = cand[w]}

-----------------------------------------------------------------------------
Terminal == {"published", "unchanged", "refused", "busy", "io_failed",
             "durability_unknown", "crashed"}
PostBuild == {"seal", "validate", "admit", "lock", "sync_unchanged", "create",
              "write1", "write2", "fsync", "rename", "postcheck", "fsyncdir",
              "published", "durability_unknown", "unchanged"}
PostSeal == PostBuild \ {"seal"}
PCs == Terminal \cup PostBuild \cup {"idle", "readA", "readB", "build"}
Unlock(w) == lock' = IF lock = w THEN "none" ELSE lock

Init ==
    /\ db \in {[v \in 1..MaxVersion |-> IF v = 1 THEN d ELSE Default] : d \in Data}
    /\ ver = 1
    /\ clock = 1
    /\ enc \in EncoderModes
    /\ \E choice \in InitDirChoices : vis = InitDir(choice, db[1])
    /\ initOK = DirAccepts(vis)
    /\ lock = "none"
    /\ crashes = 0
    /\ pc = [w \in Writers |-> "idle"]
    /\ reason = [w \in Writers |-> "none"]
    /\ pin = [w \in Writers |-> 0]
    /\ verA = [w \in Writers |-> 0]
    /\ verB = [w \in Writers |-> 0]
    /\ dA = [w \in Writers |-> Default]
    /\ dB = [w \in Writers |-> Default]
    /\ started = [w \in Writers |-> 0]
    /\ finished = [w \in Writers |-> 0]
    /\ cand = [w \in Writers |-> Build(Default, Default, 0, 0)]
    /\ seal = [w \in Writers |-> [d |-> 0, iter |-> 0]]
    /\ tmp = [w \in Writers |-> "none"]
    /\ tmpDur = [w \in Writers |-> "none"]
    /\ touched = [w \in Writers |-> FALSE]
    /\ base = [w \in Writers |-> {}]

Start(w) ==
    /\ pc[w] = "idle"
    /\ pc' = [pc EXCEPT ![w] = "readA"]
    /\ pin' = [pin EXCEPT ![w] = ver]
    /\ started' = [started EXCEPT ![w] = clock]
    /\ UNCHANGED <<envVars, reason, verA, verB, dA, dB, finished, cand, seal,
                   tmp, tmpDur, touched, base>>

ReadVersion(w) == IF Variant = "torn_read" THEN ver ELSE pin[w]

ReadA(w) ==
    /\ pc[w] = "readA"
    /\ verA' = [verA EXCEPT ![w] = ReadVersion(w)]
    /\ dA' = [dA EXCEPT ![w] = db[ReadVersion(w)]]
    /\ pc' = [pc EXCEPT ![w] = "readB"]
    /\ UNCHANGED <<envVars, reason, pin, verB, dB, started, finished, cand,
                   seal, tmp, tmpDur, touched, base>>

ReadB(w) ==
    /\ pc[w] = "readB"
    /\ verB' = [verB EXCEPT ![w] = ReadVersion(w)]
    /\ dB' = [dB EXCEPT ![w] = db[ReadVersion(w)]]
    /\ finished' = [finished EXCEPT ![w] = clock]
    /\ pc' = [pc EXCEPT ![w] = "build"]
    /\ UNCHANGED <<envVars, reason, pin, verA, dA, started, cand, seal, tmp,
                   tmpDur, touched, base>>

BuildStep(w) ==
    /\ pc[w] = "build"
    /\ LET r == Refusal(dA[w], dB[w], started[w], finished[w]) IN
       IF r # "none"
       THEN /\ pc' = [pc EXCEPT ![w] = "refused"]
            /\ reason' = [reason EXCEPT ![w] = r]
            /\ UNCHANGED <<cand, seal>>
       ELSE /\ cand' = [cand EXCEPT ![w] = Build(dA[w], dB[w], started[w], finished[w])]
            /\ seal' = [seal EXCEPT ![w] = [d |-> 0, iter |-> 0]]
            /\ pc' = [pc EXCEPT ![w] = "seal"]
            /\ UNCHANGED reason
    /\ UNCHANGED <<envVars, pin, verA, verB, dA, dB, started, finished, tmp,
                   tmpDur, touched, base>>

SealStep(w) ==
    /\ pc[w] = "seal"
    /\ LET nd == Enc(seal[w].d, cand[w].size) IN
       IF nd = seal[w].d \/ Variant = "unchecked_seal"
       THEN /\ cand' = [cand EXCEPT ![w].dir = nd]
            /\ pc' = [pc EXCEPT ![w] = "validate"]
            /\ UNCHANGED <<seal, reason>>
       ELSE IF Variant # "unbounded_seal" /\ seal[w].iter + 1 >= MaxSealIter
       THEN /\ pc' = [pc EXCEPT ![w] = "refused"]
            /\ reason' = [reason EXCEPT ![w] = "seal"]
            /\ UNCHANGED <<cand, seal>>
       ELSE /\ seal' = [seal EXCEPT ![w] =
                   [d |-> nd,
                    iter |-> IF Variant = "unbounded_seal" THEN 0 ELSE seal[w].iter + 1]]
            /\ UNCHANGED <<cand, pc, reason>>
    /\ UNCHANGED <<envVars, pin, verA, verB, dA, dB, started, finished, tmp,
                   tmpDur, touched, base>>

Validate(w) ==
    /\ pc[w] = "validate"
    /\ IF Variant = "skip_validate_and_bounds" \/ FileOpens(cand[w])
       THEN /\ pc' = [pc EXCEPT ![w] =
                   IF Variant = "check_outside_lock" THEN "admit" ELSE "lock"]
            /\ UNCHANGED reason
       ELSE /\ pc' = [pc EXCEPT ![w] = "refused"]
            /\ reason' = [reason EXCEPT ![w] = "invalid"]
    /\ UNCHANGED <<envVars, pin, verA, verB, dA, dB, started, finished, cand,
                   seal, tmp, tmpDur, touched, base>>

AdmitUnlocked(w) ==
    /\ pc[w] = "admit"
    /\ LET a == Admission(vis, cand[w]) IN
       /\ pc' = [pc EXCEPT ![w] = CASE a = "ok" -> "lock"
                                    [] a = "unchanged" -> "unchanged"
                                    [] OTHER -> "refused"]
       /\ reason' = [reason EXCEPT ![w] = IF a \in {"ok", "unchanged"} THEN "none" ELSE a]
    /\ base' = [base EXCEPT ![w] = {e.f : e \in Latest(vis)}]
    /\ UNCHANGED <<envVars, pin, verA, verB, dA, dB, started, finished, cand,
                   seal, tmp, tmpDur, touched>>

LockStep(w) ==
    /\ pc[w] = "lock"
    /\ IF lock # "none"
       THEN /\ pc' = [pc EXCEPT ![w] = "busy"]
            /\ UNCHANGED <<lock, reason, base>>
       ELSE IF Variant \in {"check_outside_lock", "validate_after_publish"}
       THEN /\ lock' = w
            /\ pc' = [pc EXCEPT ![w] = "create"]
            /\ UNCHANGED reason
            /\ IF Variant = "check_outside_lock" THEN UNCHANGED base
               ELSE base' = [base EXCEPT ![w] = {e.f : e \in Latest(vis)}]
       ELSE LET a == Admission(vis, cand[w]) IN
            /\ base' = [base EXCEPT ![w] = {e.f : e \in Latest(vis)}]
            /\ CASE a = "ok" ->
                       /\ lock' = w
                       /\ pc' = [pc EXCEPT ![w] = "create"]
                       /\ UNCHANGED reason
                 [] a = "unchanged" ->
                       IF Variant = "unchanged_no_sync"
                       THEN /\ pc' = [pc EXCEPT ![w] = "unchanged"]
                            /\ UNCHANGED <<lock, reason>>
                       ELSE /\ lock' = w
                            /\ pc' = [pc EXCEPT ![w] = "sync_unchanged"]
                            /\ UNCHANGED reason
                 [] OTHER ->
                       /\ pc' = [pc EXCEPT ![w] = "refused"]
                       /\ reason' = [reason EXCEPT ![w] = a]
                       /\ UNCHANGED lock
    /\ UNCHANGED <<db, ver, clock, enc, vis, crashes, initOK, pin, verA, verB,
                   dA, dB, started, finished, cand, seal, tmp, tmpDur, touched>>

SyncUnchanged(w) ==
    /\ pc[w] = "sync_unchanged"
    /\ vis' = {[e EXCEPT !.durName = TRUE] : e \in vis}
    /\ pc' = [pc EXCEPT ![w] = "unchanged"]
    /\ Unlock(w)
    /\ UNCHANGED <<db, ver, clock, enc, crashes, initOK, reason, pin, verA,
                   verB, dA, dB, started, finished, cand, seal, tmp, tmpDur,
                   touched, base>>

Create(w) ==
    /\ pc[w] = "create"
    /\ tmp' = [tmp EXCEPT ![w] = "empty"]
    /\ IF Variant = "direct_write"
       THEN /\ vis' = Put(vis, WriterEntry(w, "empty", "none"))
            /\ touched' = [touched EXCEPT ![w] = TRUE]
       ELSE UNCHANGED <<vis, touched>>
    /\ pc' = [pc EXCEPT ![w] = "write1"]
    /\ UNCHANGED <<db, ver, clock, enc, lock, crashes, initOK, reason, pin,
                   verA, verB, dA, dB, started, finished, cand, seal, tmpDur, base>>

WriteChunk(w, from, to, content) ==
    /\ pc[w] = from
    /\ tmp' = [tmp EXCEPT ![w] = content]
    /\ IF Variant = "direct_write"
       THEN vis' = Put(vis, WriterEntry(w, content, tmpDur[w]))
       ELSE UNCHANGED vis
    /\ pc' = [pc EXCEPT ![w] = to]
    /\ UNCHANGED <<db, ver, clock, enc, lock, crashes, initOK, reason, pin,
                   verA, verB, dA, dB, started, finished, cand, seal, tmpDur,
                   touched, base>>

FsyncFile(w) ==
    /\ pc[w] = "fsync"
    /\ tmpDur' = [tmpDur EXCEPT ![w] =
                     IF Variant = "skip_file_sync" THEN tmpDur[w] ELSE tmp[w]]
    /\ IF Variant = "direct_write"
       THEN vis' = Put(vis, WriterEntry(w, tmp[w], tmp[w]))
       ELSE UNCHANGED vis
    /\ pc' = [pc EXCEPT ![w] = "rename"]
    /\ UNCHANGED <<db, ver, clock, enc, lock, crashes, initOK, reason, pin,
                   verA, verB, dA, dB, started, finished, cand, seal, tmp,
                   touched, base>>

Rename(w) ==
    /\ pc[w] = "rename"
    /\ IF Variant = "direct_write"
       THEN UNCHANGED <<vis, touched>>
       ELSE /\ vis' = Put(vis, WriterEntry(w, tmp[w], tmpDur[w]))
            /\ touched' = [touched EXCEPT ![w] = TRUE]
    /\ pc' = [pc EXCEPT ![w] =
                 IF Variant = "validate_after_publish" THEN "postcheck" ELSE "fsyncdir"]
    /\ UNCHANGED <<db, ver, clock, enc, lock, crashes, initOK, reason, pin,
                   verA, verB, dA, dB, started, finished, cand, seal, tmp,
                   tmpDur, base>>

PostCheck(w) ==
    /\ pc[w] = "postcheck"
    /\ LET a == Admission(vis \ Mine(w), cand[w]) IN
       IF a = "ok"
       THEN /\ pc' = [pc EXCEPT ![w] = "fsyncdir"]
            /\ UNCHANGED <<vis, lock, reason>>
       ELSE /\ vis' = vis \ Mine(w)
            /\ pc' = [pc EXCEPT ![w] = "refused"]
            /\ reason' = [reason EXCEPT ![w] = a]
            /\ Unlock(w)
    /\ UNCHANGED <<db, ver, clock, enc, crashes, initOK, pin, verA, verB, dA,
                   dB, started, finished, cand, seal, tmp, tmpDur, touched, base>>

FsyncDir(w) ==
    /\ pc[w] = "fsyncdir"
    /\ IF Variant = "skip_dir_sync"
       THEN UNCHANGED vis
       ELSE vis' = {[e EXCEPT !.durName = TRUE] : e \in vis}
    /\ pc' = [pc EXCEPT ![w] = "published"]
    /\ Unlock(w)
    /\ UNCHANGED <<db, ver, clock, enc, crashes, initOK, reason, pin, verA,
                   verB, dA, dB, started, finished, cand, seal, tmp, tmpDur,
                   touched, base>>

IoFail(w) ==
    /\ pc[w] \in {"create", "write1", "write2", "fsync", "rename", "sync_unchanged"}
    /\ pc' = [pc EXCEPT ![w] = "io_failed"]
    /\ tmp' = [tmp EXCEPT ![w] = "none"]
    /\ Unlock(w)
    /\ UNCHANGED <<db, ver, clock, enc, vis, crashes, initOK, reason, pin,
                   verA, verB, dA, dB, started, finished, cand, seal, tmpDur,
                   touched, base>>

DirSyncFail(w) ==
    /\ pc[w] = "fsyncdir"
    /\ pc' = [pc EXCEPT ![w] = "durability_unknown"]
    /\ Unlock(w)
    /\ UNCHANGED <<db, ver, clock, enc, vis, crashes, initOK, reason, pin,
                   verA, verB, dA, dB, started, finished, cand, seal, tmp,
                   tmpDur, touched, base>>

WStep(w) ==
    \/ Start(w) \/ ReadA(w) \/ ReadB(w) \/ BuildStep(w) \/ SealStep(w)
    \/ Validate(w) \/ AdmitUnlocked(w) \/ LockStep(w) \/ SyncUnchanged(w)
    \/ Create(w) \/ WriteChunk(w, "write1", "write2", "partial")
    \/ WriteChunk(w, "write2", "fsync", "full") \/ FsyncFile(w) \/ Rename(w)
    \/ PostCheck(w) \/ FsyncDir(w) \/ IoFail(w) \/ DirSyncFail(w)

Kill(w) ==
    /\ pc[w] \notin Terminal
    /\ crashes < MaxCrashes
    /\ crashes' = crashes + 1
    /\ pc' = [pc EXCEPT ![w] = "crashed"]
    /\ Unlock(w)
    /\ UNCHANGED <<db, ver, clock, enc, vis, initOK, reason, pin, verA, verB,
                   dA, dB, started, finished, cand, seal, tmp, tmpDur, touched, base>>

PowerLoss ==
    /\ crashes < MaxCrashes
    /\ crashes' = crashes + 1
    /\ \E keep \in SUBSET {e \in vis : ~e.durName} :
          vis' = {[e EXCEPT !.content = e.dcontent, !.durName = TRUE] :
                     e \in {x \in vis : x.durName} \cup keep}
    /\ pc' = [w \in Writers |-> IF pc[w] \in Terminal THEN pc[w] ELSE "crashed"]
    /\ lock' = "none"
    /\ UNCHANGED <<db, ver, clock, enc, initOK, reason, pin, verA, verB, dA,
                   dB, started, finished, cand, seal, tmp, tmpDur, touched, base>>

Commit ==
    /\ ver < MaxVersion
    /\ \E d \in Data : db' = [db EXCEPT ![ver + 1] = d]
    /\ ver' = ver + 1
    /\ UNCHANGED <<clock, enc, vis, lock, crashes, initOK, wVars>>

Tick ==
    /\ \E t \in (1..MaxClock) \ {clock} : clock' = t
    /\ UNCHANGED <<db, ver, enc, vis, lock, crashes, initOK, wVars>>

Done ==
    /\ \A w \in Writers : pc[w] \in Terminal
    /\ UNCHANGED vars

Next ==
    \/ \E w \in Writers : WStep(w) \/ Kill(w)
    \/ PowerLoss \/ Commit \/ Tick \/ Done

Spec == Init /\ [][Next]_vars
FairSpec == Spec /\ \A w \in Writers : WF_vars(WStep(w))

-----------------------------------------------------------------------------

WriterEntries == {e \in vis : e.origin = "writer"}

TypeOK ==
    /\ ver \in 1..MaxVersion
    /\ clock \in 1..MaxClock
    /\ crashes \in 0..MaxCrashes
    /\ lock \in Writers \cup {"none"}
    /\ \A w \in Writers : pc[w] \in PCs
    /\ \A e \in vis : e.content \in {"none", "empty", "partial", "full"}

VisibleOpens == \A e \in WriterEntries : EntryOpens(e)
NoPartialFile == \A e \in WriterEntries : e.content = "full"
DirectoryReadable == initOK => DirAccepts(vis)
DirBudget == Sum(vis) <= DirCap
FileCount == Cardinality(vis) <= MaxFiles
NoDuplicateDigest == DistinctDigests(vis)
CatalogMatches == \A e \in WriterEntries : e.f.cat = "match"
TimesBounded ==
    \A e \in WriterEntries : e.f.maxTime <= e.f.finished /\ e.f.started <= e.f.finished
VerifiedHashes == \A e \in WriterEntries : e.f.hist = "none"
ConsistentRead == \A e \in WriterEntries : e.src[1] = e.src[2]
CandidateSorted == \A w \in Writers : pc[w] \in PostBuild => cand[w].sorted
CandidateTagsAdmitted ==
    \A w \in Writers : pc[w] \in PostBuild =>
        /\ cand[w].tags \subseteq CompleteIn(cand[w].cov)
        /\ cand[w].complete = (CompleteIn(cand[w].cov) = Scopes)
SealStable ==
    \A w \in Writers : pc[w] \in PostSeal => Enc(cand[w].dir, cand[w].size) = cand[w].dir
RefusalUnchanged ==
    \A w \in Writers :
        pc[w] \in {"refused", "unchanged", "busy", "io_failed"} => ~touched[w]
PublishedDurable ==
    \A w \in Writers : pc[w] = "published" =>
        \E e \in WriterEntries : e.f = cand[w] /\ e.durName /\ e.dcontent = "full"
UnchangedDurable ==
    \A w \in Writers : pc[w] = "unchanged" =>
        \E e \in vis : e.f \in base[w] /\ SameContent(e.f, cand[w])
                       /\ e.durName /\ e.dcontent = "full"
UnchangedMatchesLatest ==
    \A w \in Writers : pc[w] = "unchanged" =>
        base[w] # {} /\ \A f \in base[w] : SameContent(f, cand[w])
NoRedundantPublish ==
    \A w \in Writers : pc[w] = "published" =>
        \A f \in base[w] : ~SameContent(f, cand[w])
AppendOnly ==
    [][\A e \in vis' : (\A x \in vis : Name(x) # Name(e)) =>
                       \A x \in vis : x.f.finished < e.f.finished]_vars

NeverPublished == \A w \in Writers : pc[w] # "published"
NeverUnchanged == \A w \in Writers : pc[w] # "unchanged"
NeverStale == \A w \in Writers : reason[w] # "stale"

Termination == \A w \in Writers : <>(pc[w] \in Terminal)
SealTerminates == \A w \in Writers : [](pc[w] = "seal" => <>(pc[w] # "seal"))
====
