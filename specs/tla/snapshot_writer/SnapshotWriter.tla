---- MODULE SnapshotWriter ----
\* Bounded design model of `aws-inventory snapshot`: read the stored inventory
\* from PostgreSQL in one REPEATABLE READ READ ONLY transaction, build and seal
\* one `.snap` file, and publish it atomically into a caller-selected history
\* directory that `aws-inventory sql --local-history` (h05 + q06/q01) reads.
\*
\* Planned source map (see README.md for line-level detail):
\*   pure decisions  src/snapshot_command/plan.rs   (Refusal, Build, Seal, Admission)
\*   thin I/O shell  src/snapshot_command.rs        (read txn, clock, directory listing)
\*   locked publish  crates/assessment/src/snapshot/s08.rs (publish_new: admission
\*                   under the directory lock, temp, fsync, rename, fsync dir)
\*   reader          src/asof_sql_command.rs, history/h05.rs, snapshot/snap.rs
EXTENDS Integers, FiniteSets, TLC

CONSTANTS
    Writers,        \* concurrent `aws-inventory snapshot` processes on one DIR
    Variant,        \* "source" or one negative-control mutation (README)
    MaxVersion,     \* committed PostgreSQL versions (1 = no concurrent writer)
    Faults,         \* stored-data defects that must cause a refusal
    Sizes,          \* abstract file sizes (one unit ~ 21.3 MiB of 64 MiB)
    StoredTimes,    \* largest stored observation time in a version
    Scopes,         \* account x region scopes of the sweep product
    RawOrders,      \* whether PostgreSQL's kind-by-kind scan is globally sorted
    InitDirChoices, \* "empty"; "copy" (valid prior file of the stored data);
                    \* "other" (valid prior file of Default data); "bad" (any
                    \* prior state HistoryIndex::build rejects: torn file,
                    \* symlink or directory named *.snap, other catalog)
    EncoderModes,   \* "monotone" (real CBOR widths) or "oscillating" (adversary)
    MaxClock,       \* wall clock values; the clock may move backwards
    DirCap,         \* h05 MAX_HISTORY_INPUT_BYTES in size units
    MaxFiles,       \* h05 MAX_HISTORY_SNAPSHOTS
    MaxSealIter,    \* seal fixed-point iteration cap (16 in Rust)
    MaxCrashes      \* process kills plus power losses

VARIABLES
    db, ver, clock, enc, vis, lock, crashes, initOK,
    pc, reason, pin, verA, verB, dA, dB, started, finished, cand, seal,
    tmp, tmpDur, touched, base

envVars == <<db, ver, clock, enc, vis, lock, crashes, initOK>>
wVars == <<pc, reason, pin, verA, verB, dA, dB, started, finished, cand, seal,
           tmp, tmpDur, touched, base>>
vars == <<envVars, wVars>>

-----------------------------------------------------------------------------
\* Stored data and the pure build.

Coverage == [Scopes -> {"complete", "partial"}]
Data == [fault : Faults, size : Sizes, maxTime : StoredTimes, cov : Coverage,
         tagged : SUBSET Scopes, rawSorted : RawOrders]
Default == [fault |-> "none", size |-> 1, maxTime |-> 1,
            cov |-> [s \in Scopes |-> "complete"], tagged |-> {},
            rawSorted |-> TRUE]
CatalogFaults == {"catalog_other", "catalog_absent"}
\* Read in the first half of the transaction (catalog, records) ...
BoundFaultsA == {"resources", "section"}
\* ... and in the second half (history, tags, scope coverage): "scopes" stands
\* for every second-half refusal (more than s02::MAX_SWEEP_COVERAGE = 4,096
\* folded (account, region, service, operation) entries from the paged
\* latest_scope_outcomes read, no observed scope at all, page_row_slice
\* truncated, > 100 tags on one resource); the code reports them with finer
\* reasons.  (Amended: scope_freshness's 1,000-key cap no longer applies.)
CompleteIn(cov) == {s \in Scopes : cov[s] = "complete"}

\* Encoded directory length for a guessed directory length d and payload p.
\* Monotone: CBOR integer width grows with the offsets it encodes.
Enc(d, p) ==
    IF enc = "monotone"
    THEN 1 + (IF d + p < 3 THEN 1 ELSE 2)
    ELSE IF d % 2 = 0 THEN d + 1 ELSE d - 1

RECURSIVE Fix(_, _, _)
Fix(d, p, k) == IF k = 0 \/ Enc(d, p) = d THEN d ELSE Fix(Enc(d, p), p, k - 1)

\* plan::refusal: first failing check wins; nothing is ever truncated.
Refusal(a, b, st, fin) ==
    IF Variant # "skip_catalog" /\ a.fault \in CatalogFaults THEN "catalog"
    ELSE IF st > fin THEN "clock"
    ELSE IF Variant # "skip_validate_and_bounds"
            /\ (a.fault \in BoundFaultsA \/ b.fault = "scopes") THEN "bounds"
    ELSE IF Variant # "skip_time_check" /\ b.maxTime > fin THEN "future"
    ELSE "none"

\* plan::build: the file content is a pure function of what was read and of
\* (started, finished); equal inputs give byte-identical files.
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

\* snap::open under the reader's expected identity (built from the same
\* --catalog file the writer used, so the identity section always matches).
FileOpens(f) ==
    /\ f.sorted
    /\ f.bound = "ok"
    /\ f.started <= f.finished
    /\ f.tags \subseteq CompleteIn(f.cov)
    /\ f.complete => CompleteIn(f.cov) = Scopes
    /\ Enc(f.dir, f.size) = f.dir

-----------------------------------------------------------------------------
\* Directory entries. A `.snap` entry's name embeds its digest, so the name is
\* (origin, content). Temp files are never `.snap` entries.

Name(e) == <<e.origin, e.f>>
Put(V, e) == {x \in V : Name(x) # Name(e)} \cup {e}
Drop(V, e) == {x \in V : Name(x) # Name(e)}
EntryOpens(e) == e.content = "full" /\ FileOpens(e.f)

RECURSIVE Sum(_)
Sum(S) == IF S = {} THEN 0
          ELSE LET e == CHOOSE x \in S : TRUE IN e.f.size + Sum(S \ {e})

\* The coordinator's "unchanged" rule compares everything but the sweep's
\* started_at/finished_at: identity, records, history, tags, coverage,
\* completion (and sweep_id, edges, authority, which the build derives from
\* stored data only, never from the clock).
SameContent(f, g) ==
    [f EXCEPT !.started = 0, !.finished = 0] = [g EXCEPT !.started = 0, !.finished = 0]

\* The entries h05's selector picks for an as-of time at or after every
\* sweep: greatest finished_at (ties are broken by file name order).
Latest(V) == {e \in V : \A x \in V : x.f.finished <= e.f.finished}

DistinctDigests(V) ==
    \A e1, e2 \in V :
        (e1 # e2 /\ e1.content = "full" /\ e2.content = "full") => e1.f # e2.f

\* HistoryIndex::build over every visible `.snap`.
DirAccepts(V) ==
    /\ \A e \in V : EntryOpens(e)
    /\ Sum(V) <= DirCap
    /\ Cardinality(V) <= MaxFiles
    /\ DistinctDigests(V)

\* plan::admission, evaluated on the listing taken under the directory lock.
\* "unchanged": the latest file differs only in its sweep times. "stale": a
\* file at or after our finished_at exists (clock stepped back, or another
\* writer published a newer read); history is append-only, which also rules
\* out a byte-identical duplicate of any older file.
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

\* BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY; started_at = clock.
Start(w) ==
    /\ pc[w] = "idle"
    /\ pc' = [pc EXCEPT ![w] = "readA"]
    /\ pin' = [pin EXCEPT ![w] = ver]
    /\ started' = [started EXCEPT ![w] = clock]
    /\ UNCHANGED <<envVars, reason, verA, verB, dA, dB, finished, cand, seal,
                   tmp, tmpDur, touched, base>>

ReadVersion(w) == IF Variant = "torn_read" THEN ver ELSE pin[w]

\* reviewed_catalog, visit_records_bounded.
ReadA(w) ==
    /\ pc[w] = "readA"
    /\ verA' = [verA EXCEPT ![w] = ReadVersion(w)]
    /\ dA' = [dA EXCEPT ![w] = db[ReadVersion(w)]]
    /\ pc' = [pc EXCEPT ![w] = "readB"]
    /\ UNCHANGED <<envVars, reason, pin, verB, dB, started, finished, cand,
                   seal, tmp, tmpDur, touched, base>>

\* page_row_slice (history, tags), every page of latest_scope_outcomes, all
\* in the one transaction; finished_at = clock.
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

\* One iteration of the directory/offset fixed point.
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

\* snap::open(expected identity, sealed bytes) before any file is created.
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

\* Negative control only: admission on an unlocked listing.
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

\* flock(LOCK_EX | LOCK_NB) on DIR, then admission on the locked listing.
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

\* "unchanged" is reported only after fsync(DIR) makes the matching entry durable.
SyncUnchanged(w) ==
    /\ pc[w] = "sync_unchanged"
    /\ vis' = {[e EXCEPT !.durName = TRUE] : e \in vis}
    /\ pc' = [pc EXCEPT ![w] = "unchanged"]
    /\ Unlock(w)
    /\ UNCHANGED <<db, ver, clock, enc, crashes, initOK, reason, pin, verA,
                   verB, dA, dB, started, finished, cand, seal, tmp, tmpDur,
                   touched, base>>

\* Mode 0600 temp `.tmp0*` / `.stage1*` (no `.snap` extension) in DIR.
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

\* rename(temp, DIR/<finished_at>-<sha256>.snap): atomic, not yet durable.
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

\* Negative control only: check the directory after the file is visible.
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

\* fsync(DIR): every rename so far becomes durable; report "published".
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

\* PublishError::BeforeRename: temp unlinked, DIR unchanged.
IoFail(w) ==
    /\ pc[w] \in {"create", "write1", "write2", "fsync", "rename", "sync_unchanged"}
    /\ pc' = [pc EXCEPT ![w] = "io_failed"]
    /\ tmp' = [tmp EXCEPT ![w] = "none"]
    /\ Unlock(w)
    /\ UNCHANGED <<db, ver, clock, enc, vis, crashes, initOK, reason, pin,
                   verA, verB, dA, dB, started, finished, cand, seal, tmpDur,
                   touched, base>>

\* PublishError::DurabilityUnknown: renamed, fsync(DIR) or read-back failed.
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

\* kill -9: page cache survives, flock is released.
Kill(w) ==
    /\ pc[w] \notin Terminal
    /\ crashes < MaxCrashes
    /\ crashes' = crashes + 1
    /\ pc' = [pc EXCEPT ![w] = "crashed"]
    /\ Unlock(w)
    /\ UNCHANGED <<db, ver, clock, enc, vis, initOK, reason, pin, verA, verB,
                   dA, dB, started, finished, cand, seal, tmp, tmpDur, touched, base>>

\* Power loss: only durable names survive, plus any subset of pending renames;
\* each surviving file holds only its fsynced content.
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

\* Another inventory writer commits a new PostgreSQL version.
Commit ==
    /\ ver < MaxVersion
    /\ \E d \in Data : db' = [db EXCEPT ![ver + 1] = d]
    /\ ver' = ver + 1
    /\ UNCHANGED <<clock, enc, vis, lock, crashes, initOK, wVars>>

\* Wall clock steps, possibly backwards.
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
\* Safety.

WriterEntries == {e \in vis : e.origin = "writer"}

TypeOK ==
    /\ ver \in 1..MaxVersion
    /\ clock \in 1..MaxClock
    /\ crashes \in 0..MaxCrashes
    /\ lock \in Writers \cup {"none"}
    /\ \A w \in Writers : pc[w] \in PCs
    /\ \A e \in vis : e.content \in {"none", "empty", "partial", "full"}

\* Every visible .snap the writer made opens under snap::open.
VisibleOpens == \A e \in WriterEntries : EntryOpens(e)
\* No torn, empty or half-written .snap is ever visible, crash or not.
NoPartialFile == \A e \in WriterEntries : e.content = "full"
\* HistoryIndex::build accepts the whole directory whenever it did initially.
DirectoryReadable == initOK => DirAccepts(vis)
\* h05 MAX_HISTORY_INPUT_BYTES and MAX_HISTORY_SNAPSHOTS.
DirBudget == Sum(vis) <= DirCap
FileCount == Cardinality(vis) <= MaxFiles
\* h05 rejects duplicate file digests.
NoDuplicateDigest == DistinctDigests(vis)
\* The reviewed PostgreSQL catalog matched the --catalog file.
CatalogMatches == \A e \in WriterEntries : e.f.cat = "match"
\* Every stored time included is <= finished_at, and started_at <= finished_at.
TimesBounded ==
    \A e \in WriterEntries : e.f.maxTime <= e.f.finished /\ e.f.started <= e.f.finished
\* History hashes use Exclusions::none(), so q01 can mark rows verified.
VerifiedHashes == \A e \in WriterEntries : e.f.hist = "none"
\* All sections come from one PostgreSQL version.
ConsistentRead == \A e \in WriterEntries : e.src[1] = e.src[2]
\* Pure build obligations (Kani/proptest targets).
CandidateSorted == \A w \in Writers : pc[w] \in PostBuild => cand[w].sorted
CandidateTagsAdmitted ==
    \A w \in Writers : pc[w] \in PostBuild =>
        /\ cand[w].tags \subseteq CompleteIn(cand[w].cov)
        /\ cand[w].complete = (CompleteIn(cand[w].cov) = Scopes)
SealStable ==
    \A w \in Writers : pc[w] \in PostSeal => Enc(cand[w].dir, cand[w].size) = cand[w].dir
\* A refusal, busy, unchanged or pre-rename I/O failure never changed DIR.
RefusalUnchanged ==
    \A w \in Writers :
        pc[w] \in {"refused", "unchanged", "busy", "io_failed"} => ~touched[w]
\* "published" and "unchanged" are only reported for durable, complete files.
PublishedDurable ==
    \A w \in Writers : pc[w] = "published" =>
        \E e \in WriterEntries : e.f = cand[w] /\ e.durName /\ e.dcontent = "full"
UnchangedDurable ==
    \A w \in Writers : pc[w] = "unchanged" =>
        \E e \in vis : e.f \in base[w] /\ SameContent(e.f, cand[w])
                       /\ e.durName /\ e.dcontent = "full"
\* Amendment: "unchanged" only when the file an as-of reader selects (the
\* latest one at admission) has the same content apart from sweep times ...
UnchangedMatchesLatest ==
    \A w \in Writers : pc[w] = "unchanged" =>
        base[w] # {} /\ \A f \in base[w] : SameContent(f, cand[w])
\* ... and never a new file that only restates the latest one's content.
NoRedundantPublish ==
    \A w \in Writers : pc[w] = "published" =>
        \A f \in base[w] : ~SameContent(f, cand[w])
\* Append-only history: a new .snap is strictly later than every visible one,
\* so no as-of answer already given changes and no finished_at is tied.
AppendOnly ==
    [][\A e \in vis' : (\A x \in vis : Name(x) # Name(e)) =>
                       \A x \in vis : x.f.finished < e.f.finished]_vars

\* Reachability probes (each is violated by design in a witness config).
NeverPublished == \A w \in Writers : pc[w] # "published"
NeverUnchanged == \A w \in Writers : pc[w] # "unchanged"
NeverStale == \A w \in Writers : reason[w] # "stale"

\* Liveness under weak fairness of each writer's own steps.
Termination == \A w \in Writers : <>(pc[w] \in Terminal)
SealTerminates == \A w \in Writers : [](pc[w] = "seal" => <>(pc[w] # "seal"))
====
