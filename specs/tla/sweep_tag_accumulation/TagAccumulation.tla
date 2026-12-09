---- MODULE TagAccumulation ----
(***************************************************************************
Model of the tag-endpoint multi-page accumulation with coverage and
crash-resume. Source (aws-inventory-v2 repo):

  page prepare / finish : crates/sweep/src/execution/page/tag_endpoint.rs
  accumulation           : crates/sweep/src/execution/page/tag_endpoint/accumulation.rs
  page commit / cursor   : crates/sweep/src/execution/page.rs, engine inventory.rs (PageCommit)
  tag_observations write : crates/engine/src/inventory/postgres/commit/tags.rs

Each action carries the file:line it models. "Fetch" models the HTTP page
response (execute_page, page.rs:250); the response for page i is fixed on
first fetch so that a re-fetch after a crash sees the same data (replay
consistency). The result of a crash-free run is therefore a pure function of
the fixed responses, which Inv_ResultEqualsNoCrash checks.

TLC cannot compare a string with a record, so "absent" sentinels are
records carrying a boolean has flag (ckpt, token) or a fetched array.
***************************************************************************)
EXTENDS Naturals, FiniteSets, TLC

\* ---- bounded domain -------------------------------------------------------
Keys == {"k1", "k2"}
Values == {"v1", "v2"}
Absent == "absent"          \* a tag slot with no value for that key
Owner == "own"              \* digest of the trusted parent (lease.scope().parent())
Other == "other"            \* digest of a foreign parent (mismatched token)
NumPages == 3               \* pages in a full enumeration (terminal at NumPages)
MaxCrashes == 2

TagMaps == [Keys -> Values \cup {Absent}]
AllAbsent == [k \in Keys |-> Absent]

\* A page response after tag_observation (record/tags.rs:9-25): a page is either
\* Unobserved with no tags (record/tags.rs:19-20) or Complete/Partial with a tag map.
Resp == [cov : {"Complete", "Partial"}, tags : TagMaps]
        \cup {[cov |-> "Unobserved", tags |-> AllAbsent]}

AccRec == [owner : {Owner, Other}, tags : TagMaps, missing : BOOLEAN]
CkptRec == [has : BOOLEAN, owner : {Owner, Other}, tags : TagMaps,
            missing : BOOLEAN, next : 1..(NumPages + 1)]
ObsRec == [cov : {"absent", "Complete", "Partial", "Unobserved"}, tags : TagMaps]
StoreRec == [cov : {"absent", "Complete", "Partial", "Unobserved"}, tags : TagMaps]

NoCkpt == [has |-> FALSE, owner |-> Owner, tags |-> AllAbsent, missing |-> FALSE, next |-> 1]
FreshAcc == [owner |-> Owner, tags |-> AllAbsent, missing |-> FALSE]
DummyResp == [cov |-> "Unobserved", tags |-> AllAbsent]

\* A token minted for a different parent (cursor/lease from another work item).
Foreign == [has |-> TRUE, owner |-> Other, tags |-> AllAbsent, missing |-> FALSE, next |-> 2]

\* ---- pure operators (the reference semantics) ----------------------------
\* accumulation.rs:130-147 merge_tag: same key + same value is a no-op,
\* same key + different value is an error, new key is inserted.
Conflict(a, r) == \E k \in Keys : a[k] # Absent /\ r[k] # Absent /\ a[k] # r[k]
Merge(a, r) == [k \in Keys |-> IF a[k] = Absent THEN r[k] ELSE a[k]]

\* accumulation.rs:63-71 observation(terminal):
\*   (true,false,_) -> Complete; (true,true,true) -> Unobserved; otherwise Partial.
Observe(terminal, missing, tags) ==
    IF terminal /\ ~missing THEN "Complete"
    ELSE IF terminal /\ (\A k \in Keys : tags[k] = Absent) THEN "Unobserved"
    ELSE "Partial"

\* ---- state -----------------------------------------------------------------
VARIABLES
    script,    \* [1..NumPages -> Resp]: response per page, fixed once fetched
    fetched,   \* [1..NumPages -> BOOLEAN]
    status,    \* "Running" | "Crashed" | "Done" | "Error"
    pg,        \* next page index to process
    acc,       \* in-memory Accumulation (accumulation.rs:10-14); reset on crash
    ckpt,      \* durable checkpoint pending snapshot (accumulation.rs:73-104); has=FALSE if absent
    token,     \* lease token presented on resume: durable ckpt, or a foreign token
    obs,       \* terminal TagObservation (tag_endpoint.rs:49-68 finish); meaningful when Done
    store,     \* tag_observations row for this resource (tags.rs:48-60, LOAD/persist)
    crashes    \* crash budget used

vars == <<script, fetched, status, pg, acc, ckpt, token, obs, store, crashes>>

\* Result of the crash-free reference run over the fixed responses.
PrefixTags(n) ==
    [k \in Keys |->
        IF \E i \in 1..n : script[i].tags[k] # Absent
        THEN (CHOOSE v \in Values : \E i \in 1..n : script[i].tags[k] = v)
        ELSE Absent]
PrefixMissing(n) == \E i \in 1..n : script[i].cov # "Complete"
ScriptConflicts == \E i, j \in 1..NumPages : i < j /\ Conflict(script[i].tags, script[j].tags)

\* ---- actions ---------------------------------------------------------------
Init ==
    /\ script = [i \in 1..NumPages |-> DummyResp]
    /\ fetched = [i \in 1..NumPages |-> FALSE]
    /\ status = "Running"
    /\ pg = 1
    /\ acc = FreshAcc                                   \* accumulation.rs:19-22 (no token)
    /\ ckpt = NoCkpt
    /\ token = NoCkpt
    /\ obs = [cov |-> "absent", tags |-> AllAbsent]
    /\ store = [cov |-> "absent", tags |-> AllAbsent]
    /\ crashes = 0

\* Page response arrives from the endpoint, fixed for all later attempts.
\* Source: page.rs:250-270 execute_page; tag_endpoint.rs:36 validate_completion.
Fetch ==
    /\ status = "Running"
    /\ ~fetched[pg]
    /\ \E r \in Resp :
        /\ script' = [script EXCEPT ![pg] = r]
        /\ fetched' = [fetched EXCEPT ![pg] = TRUE]
    /\ UNCHANGED <<status, pg, acc, ckpt, token, obs, store, crashes>>

\* Page append rejected: conflicting value for a key already accumulated.
\* accumulation.rs:130-137 (merge_tag) propagated through append (accumulation.rs:48-61)
\* and prepare_page (tag_endpoint.rs:39). No checkpoint is written for this page.
ProcConflict ==
    /\ status = "Running"
    /\ fetched[pg]
    /\ Conflict(acc.tags, script[pg].tags)
    /\ status' = "Error"
    /\ UNCHANGED <<script, fetched, pg, acc, ckpt, token, obs, store, crashes>>

\* Non-terminal page: append, checkpoint (accumulation.rs:73-86 via tag_endpoint.rs:49-68
\* finish with next = Some), and the Partial observation written in the same PageCommit
\* (inventory.rs:124-135 PageCommit carries next_token and tags together).
ProcMore ==
    /\ status = "Running"
    /\ fetched[pg]
    /\ ~Conflict(acc.tags, script[pg].tags)
    /\ pg < NumPages
    /\ acc' = [owner |-> acc.owner,
               tags |-> Merge(acc.tags, script[pg].tags),
               missing |-> acc.missing \/ (script[pg].cov # "Complete")]   \* accumulation.rs:54 missing |= incomplete
    /\ pg' = pg + 1
    /\ ckpt' = [has |-> TRUE,
                owner |-> acc.owner,
                tags |-> Merge(acc.tags, script[pg].tags),
                missing |-> acc.missing \/ (script[pg].cov # "Complete"),
                next |-> pg + 1]
    /\ store' = [cov |-> Observe(FALSE, acc.missing \/ (script[pg].cov # "Complete"),
                                 Merge(acc.tags, script[pg].tags)),
                 tags |-> store.tags]          \* tags.rs:174 selects only Complete; coverage upserted (LOAD)
    /\ UNCHANGED <<script, fetched, status, token, obs, crashes>>

\* Terminal page: no checkpoint, terminal observation emitted. Source:
\* tag_endpoint.rs:49-50 (observation(next.is_none())), accumulation.rs:63-71,
\* tags.rs:174 (only Complete rows replace tag rows), tags.rs:20-28 (LOAD upsert).
ProcTerminal ==
    /\ status = "Running"
    /\ fetched[pg]
    /\ ~Conflict(acc.tags, script[pg].tags)
    /\ pg = NumPages
    /\ acc' = [owner |-> acc.owner,
               tags |-> Merge(acc.tags, script[pg].tags),
               missing |-> acc.missing \/ (script[pg].cov # "Complete")]
    /\ obs' = [cov |-> Observe(TRUE, acc.missing \/ (script[pg].cov # "Complete"),
                               Merge(acc.tags, script[pg].tags)),
               tags |-> Merge(acc.tags, script[pg].tags)]
    /\ store' = [cov |-> Observe(TRUE, acc.missing \/ (script[pg].cov # "Complete"),
                                 Merge(acc.tags, script[pg].tags)),
                 tags |-> IF Observe(TRUE, acc.missing \/ (script[pg].cov # "Complete"),
                                     Merge(acc.tags, script[pg].tags)) = "Complete"
                          THEN Merge(acc.tags, script[pg].tags)
                          ELSE store.tags]
    /\ status' = "Done"
    /\ UNCHANGED <<script, fetched, pg, ckpt, token, crashes>>

\* Process/host dies between commits. Volatile accumulation is lost. The lease
\* token is the last durable checkpoint, or a foreign token (mismatched lease).
Crash ==
    /\ status = "Running"
    /\ crashes < MaxCrashes
    /\ status' = "Crashed"
    /\ acc' = FreshAcc                 \* volatile state dropped; overwritten on resume
    /\ crashes' = crashes + 1
    /\ token' \in {ckpt, Foreign}
    /\ UNCHANGED <<script, fetched, pg, ckpt, obs, store>>

\* Fresh start with no token: accumulation.rs:19-23 (restore with None).
ResumeFresh ==
    /\ status = "Crashed"
    /\ ~token.has
    /\ status' = "Running"
    /\ acc' = FreshAcc
    /\ pg' = 1
    /\ UNCHANGED <<script, fetched, ckpt, token, obs, store, crashes>>

\* Restore from checkpoint with matching owner digest: accumulation.rs:17-31
\* (restore -> from_pending), owner check at accumulation.rs:107-114 (validate_owner),
\* sorted_tags / pending_tags at accumulation.rs:116-159. pg resumes at token.next.
ResumeOwned ==
    /\ status = "Crashed"
    /\ token.has
    /\ token.owner = Owner
    /\ status' = "Running"
    /\ acc' = [owner |-> token.owner, tags |-> token.tags, missing |-> token.missing]
    /\ pg' = token.next
    /\ UNCHANGED <<script, fetched, ckpt, token, obs, store, crashes>>

\* Owner digest mismatch: accumulation.rs:107-114 returns Err, nothing restored.
ResumeRejected ==
    /\ status = "Crashed"
    /\ token.has
    /\ token.owner # Owner
    /\ status' = "Error"
    /\ UNCHANGED <<script, fetched, pg, acc, ckpt, token, obs, store, crashes>>

Terminated ==
    /\ status \in {"Done", "Error"}
    /\ UNCHANGED vars

Next ==
    \/ Fetch
    \/ ProcConflict
    \/ ProcMore
    \/ ProcTerminal
    \/ Crash
    \/ ResumeFresh
    \/ ResumeOwned
    \/ ResumeRejected
    \/ Terminated

Spec == Init /\ [][Next]_vars

\* ---- type invariant --------------------------------------------------------
TypeOK ==
    /\ script \in [1..NumPages -> Resp]
    /\ fetched \in [1..NumPages -> BOOLEAN]
    /\ status \in {"Running", "Crashed", "Done", "Error"}
    /\ pg \in 1..NumPages
    /\ acc \in AccRec
    /\ ckpt \in CkptRec
    /\ token \in CkptRec
    /\ obs \in ObsRec
    /\ store \in StoreRec
    /\ crashes \in 0..MaxCrashes

\* ---- safety invariants -----------------------------------------------------
\* Resume only with a matching owner digest: a running accumulation always belongs to the parent.
Inv_OwnerMatch == status = "Running" => acc.owner = Owner

\* Every durable checkpoint is owned by the parent (checkpoints are only written from acc).
Inv_CkptOwner == ckpt.has => ckpt.owner = Owner

\* While running, accumulated tags and missing equal the union / OR over processed pages
\* (no loss on restore; missing is the OR of incomplete pages).
Inv_AccRefinesPrefix ==
    status = "Running" =>
        (acc.tags = PrefixTags(pg - 1) /\ acc.missing = PrefixMissing(pg - 1))

\* Complete only if no page in the run was incomplete.
Inv_CompleteOnlyIfAllComplete ==
    status = "Done" => (obs.cov = "Complete" => \A i \in 1..NumPages : script[i].cov = "Complete")

\* No conflicting value for a key across pages can reach Done (it must be an Error).
Inv_NoConflictInDone == status = "Done" => ~ScriptConflicts

\* Result after crash+resume equals the crash-free reference result over the same responses.
Inv_ResultEqualsNoCrash ==
    status = "Done" =>
        (obs.tags = PrefixTags(NumPages)
         /\ obs.cov = Observe(TRUE, PrefixMissing(NumPages), PrefixTags(NumPages)))

\* The tag_observations row agrees with the terminal observation.
Inv_StoreMatches ==
    status = "Done" =>
        (store.cov = obs.cov /\ (obs.cov = "Complete" => store.tags = obs.tags))

\* ---- temporal property -----------------------------------------------------
\* The durable missing flag never goes from true back to false across any step.
MissingMonotone ==
    [][ (ckpt.has /\ ckpt.missing) => (ckpt'.has /\ ckpt'.missing) ]_vars

====
