---- MODULE TagAccumulation ----
EXTENDS Naturals, FiniteSets, TLC

Keys == {"k1", "k2"}
Values == {"v1", "v2"}
Absent == "absent"
Owner == "own"
Other == "other"
NumPages == 3
MaxCrashes == 2

TagMaps == [Keys -> Values \cup {Absent}]
AllAbsent == [k \in Keys |-> Absent]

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

Foreign == [has |-> TRUE, owner |-> Other, tags |-> AllAbsent, missing |-> FALSE, next |-> 2]

Conflict(a, r) == \E k \in Keys : a[k] # Absent /\ r[k] # Absent /\ a[k] # r[k]
Merge(a, r) == [k \in Keys |-> IF a[k] = Absent THEN r[k] ELSE a[k]]

Observe(terminal, missing, tags) ==
    IF terminal /\ ~missing THEN "Complete"
    ELSE IF terminal /\ (\A k \in Keys : tags[k] = Absent) THEN "Unobserved"
    ELSE "Partial"

VARIABLES
    script,
    fetched,
    status,
    pg,
    acc,
    ckpt,
    token,
    obs,
    store,
    crashes

vars == <<script, fetched, status, pg, acc, ckpt, token, obs, store, crashes>>

PrefixTags(n) ==
    [k \in Keys |->
        IF \E i \in 1..n : script[i].tags[k] # Absent
        THEN (CHOOSE v \in Values : \E i \in 1..n : script[i].tags[k] = v)
        ELSE Absent]
PrefixMissing(n) == \E i \in 1..n : script[i].cov # "Complete"
ScriptConflicts == \E i, j \in 1..NumPages : i < j /\ Conflict(script[i].tags, script[j].tags)

Init ==
    /\ script = [i \in 1..NumPages |-> DummyResp]
    /\ fetched = [i \in 1..NumPages |-> FALSE]
    /\ status = "Running"
    /\ pg = 1
    /\ acc = FreshAcc
    /\ ckpt = NoCkpt
    /\ token = NoCkpt
    /\ obs = [cov |-> "absent", tags |-> AllAbsent]
    /\ store = [cov |-> "absent", tags |-> AllAbsent]
    /\ crashes = 0

Fetch ==
    /\ status = "Running"
    /\ ~fetched[pg]
    /\ \E r \in Resp :
        /\ script' = [script EXCEPT ![pg] = r]
        /\ fetched' = [fetched EXCEPT ![pg] = TRUE]
    /\ UNCHANGED <<status, pg, acc, ckpt, token, obs, store, crashes>>

ProcConflict ==
    /\ status = "Running"
    /\ fetched[pg]
    /\ Conflict(acc.tags, script[pg].tags)
    /\ status' = "Error"
    /\ UNCHANGED <<script, fetched, pg, acc, ckpt, token, obs, store, crashes>>

ProcMore ==
    /\ status = "Running"
    /\ fetched[pg]
    /\ ~Conflict(acc.tags, script[pg].tags)
    /\ pg < NumPages
    /\ acc' = [owner |-> acc.owner,
               tags |-> Merge(acc.tags, script[pg].tags),
               missing |-> acc.missing \/ (script[pg].cov # "Complete")]
    /\ pg' = pg + 1
    /\ ckpt' = [has |-> TRUE,
                owner |-> acc.owner,
                tags |-> Merge(acc.tags, script[pg].tags),
                missing |-> acc.missing \/ (script[pg].cov # "Complete"),
                next |-> pg + 1]
    /\ store' = [cov |-> Observe(FALSE, acc.missing \/ (script[pg].cov # "Complete"),
                                 Merge(acc.tags, script[pg].tags)),
                 tags |-> store.tags]
    /\ UNCHANGED <<script, fetched, status, token, obs, crashes>>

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

Crash ==
    /\ status = "Running"
    /\ crashes < MaxCrashes
    /\ status' = "Crashed"
    /\ acc' = FreshAcc
    /\ crashes' = crashes + 1
    /\ token' \in {ckpt, Foreign}
    /\ UNCHANGED <<script, fetched, pg, ckpt, obs, store>>

ResumeFresh ==
    /\ status = "Crashed"
    /\ ~token.has
    /\ status' = "Running"
    /\ acc' = FreshAcc
    /\ pg' = 1
    /\ UNCHANGED <<script, fetched, ckpt, token, obs, store, crashes>>

ResumeOwned ==
    /\ status = "Crashed"
    /\ token.has
    /\ token.owner = Owner
    /\ status' = "Running"
    /\ acc' = [owner |-> token.owner, tags |-> token.tags, missing |-> token.missing]
    /\ pg' = token.next
    /\ UNCHANGED <<script, fetched, ckpt, token, obs, store, crashes>>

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

Inv_OwnerMatch == status = "Running" => acc.owner = Owner

Inv_CkptOwner == ckpt.has => ckpt.owner = Owner

Inv_AccRefinesPrefix ==
    status = "Running" =>
        (acc.tags = PrefixTags(pg - 1) /\ acc.missing = PrefixMissing(pg - 1))

Inv_CompleteOnlyIfAllComplete ==
    status = "Done" => (obs.cov = "Complete" => \A i \in 1..NumPages : script[i].cov = "Complete")

Inv_NoConflictInDone == status = "Done" => ~ScriptConflicts

Inv_ResultEqualsNoCrash ==
    status = "Done" =>
        (obs.tags = PrefixTags(NumPages)
         /\ obs.cov = Observe(TRUE, PrefixMissing(NumPages), PrefixTags(NumPages)))

Inv_StoreMatches ==
    status = "Done" =>
        (store.cov = obs.cov /\ (obs.cov = "Complete" => store.tags = obs.tags))

MissingMonotone ==
    [][ (ckpt.has /\ ckpt.missing) => (ckpt'.has /\ ckpt'.missing) ]_vars

====
