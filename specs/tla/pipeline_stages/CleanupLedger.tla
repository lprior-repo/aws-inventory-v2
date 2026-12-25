---- MODULE CleanupLedger ----
(*
Model of cmdb-bench database-ledger cleanup: parse the per-worker db-names
ledger, settle confirmed owners, and refuse destructive drops for unconfirmed
names. Mirrors crates/cmdb-bench/src/suite/process/cleanup.rs.

Sources (aws-inventory-v2):
  cleanup.rs:143-218   ledger_names(): tab-separated "state\tname" records; caps
                        at 440 events / 220 distinct names; torn UTF-8, missing
                        tab, incomplete trailing record, unknown state, foreign
                        owner, and Owned-without-Pending all raise an issue.
  cleanup.rs:196-198   a later pending record overrides owned conservatively.
  cleanup.rs:220-267   settle_registered(): remove_owned() settles creation then
                        DROPs each confirmed owner; pending names are settled
                        but never dropped; remaining pending databases that still
                        exist yield "cleanup incomplete".
  cleanup.rs:288-312   owns(): harness prefix inv_t_ plus pid/time/random gates.

Modelling notes:
  - Two candidate databases {a, b}; both pass owns(), so ownership gates reduce
    to the ledger's pending-before-owned ordering.
  - "st" is the parsed ownership map. An issue latches parsing early; settle
    still runs over the partially parsed map, exactly as the source does.
  - settle_creation success per name is nondeterministic; an owned name is
    dropped only when its creation settle succeeds. Pending names are never
    dropped, and a pending name whose database still exists is reported
    incomplete rather than removed.
*)
EXTENDS Naturals

Names == {"a", "b"}
Ownership == {"none", "pending", "owned"}
Phases == {"parse", "settle", "done"}
Outcomes == {"notrun", "failed", "incomplete", "ok"}

VARIABLES
    phase,
    rec,            \* records parsed so far (0..3)
    st,             \* [Names -> Ownership] parsed ownership map
    issue,          \* ledger parse raised a refusal
    hadPending,     \* at least one pending record was seen
    settled,        \* names whose creation settle succeeded
    dropped,        \* names actually DROPped
    ownedFail,      \* a confirmed owner's settle or DROP failed
    pendingFail,    \* a pending name's creation settle failed
    remaining,      \* a pending database still exists after settlement
    settleDone,
    outcome

vars == <<phase, rec, st, issue, hadPending, settled, dropped,
           ownedFail, pendingFail, remaining, settleDone, outcome>>

Init ==
    /\ phase = "parse"
    /\ rec = 0
    /\ st = [n \in Names |-> "none"]
    /\ issue = FALSE
    /\ hadPending = FALSE
    /\ settled = {}
    /\ dropped = {}
    /\ ownedFail = FALSE
    /\ pendingFail = FALSE
    /\ remaining = FALSE
    /\ settleDone = FALSE
    /\ outcome = "notrun"

\* ledger_names(): process one "state\tname" record. pending records are always
\* accepted (and override a prior owned conservatively); owned requires a prior
\* pending registration; unknown state, a missing tab, and torn records latch an
\* issue and stop parsing.
ParseStep ==
    /\ phase = "parse"
    /\ ~issue
    /\ rec < 3
    /\ \E n \in Names, k \in {"pending", "owned", "unknown", "notab"} :
        /\ CASE k = "pending"
                 -> st' = [st EXCEPT ![n] = "pending"]
                    /\ issue' = FALSE
           [] k = "owned" /\ st[n] = "pending"
                 -> st' = [st EXCEPT ![n] = "owned"]
                    /\ issue' = FALSE
           [] k = "owned" /\ st[n] # "pending"
                 -> st' = st
                    /\ issue' = TRUE
           [] k = "unknown"
                 -> st' = st
                    /\ issue' = TRUE
           [] k = "notab"
                 -> st' = st
                    /\ issue' = TRUE
        /\ rec' = rec + 1
        /\ hadPending' = (hadPending \/ k = "pending")
        /\ UNCHANGED <<phase, settled, dropped, ownedFail, pendingFail,
                       remaining, settleDone, outcome>>

\* Parsing ends once the record budget is exhausted or an issue latched; settle
\* runs over whatever was confirmed.
ToSettle ==
    /\ phase = "parse"
    /\ (issue \/ rec = 3)
    /\ phase' = "settle"
    /\ UNCHANGED <<rec, st, issue, hadPending, settled, dropped, ownedFail,
                   pendingFail, remaining, settleDone, outcome>>

\* settle_registered(): settle each confirmed owner's creation, DROP those that
\* settled, settle each pending name without dropping it, and remember whether a
\* pending database still exists.
SettleAll ==
    /\ phase = "settle"
    /\ ~settleDone
    /\ \E ownOK \in [Names -> BOOLEAN], pendOK \in [Names -> BOOLEAN], rem \in BOOLEAN :
        /\ dropped' = {m \in Names : st[m] = "owned" /\ ownOK[m]}
        /\ settled' = {m \in Names : st[m] = "owned" /\ ownOK[m]}
                    \cup {m \in Names : st[m] = "pending" /\ pendOK[m]}
        /\ ownedFail' = \E m \in Names : st[m] = "owned" /\ ~ownOK[m]
        /\ pendingFail' = \E m \in Names : st[m] = "pending" /\ ~pendOK[m]
        /\ remaining' = rem
        /\ settleDone' = TRUE
        /\ UNCHANGED <<phase, rec, st, issue, hadPending, outcome>>

\* databases_owned(): an issue or any settle failure fails the case; otherwise a
\* surviving pending database is reported incomplete and a clean ledger passes.
FinishSettle ==
    /\ phase = "settle"
    /\ settleDone
    /\ phase' = "done"
    /\ outcome' = IF issue THEN "failed"
                   ELSE IF ownedFail \/ pendingFail THEN "failed"
                   ELSE IF (\E m \in Names : st[m] = "pending") /\ remaining
                        THEN "incomplete"
                   ELSE "ok"
    /\ UNCHANGED <<rec, st, issue, hadPending, settled, dropped, ownedFail,
                   pendingFail, remaining, settleDone>>

Terminated == phase = "done" /\ UNCHANGED vars

Next ==
    \/ ParseStep \/ ToSettle \/ SettleAll \/ FinishSettle \/ Terminated

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

\* ---------------------------------------------------------------- type

TypeOK ==
    /\ phase \in Phases
    /\ rec \in {0, 1, 2, 3}
    /\ st \in [Names -> Ownership]
    /\ issue \in BOOLEAN
    /\ hadPending \in BOOLEAN
    /\ \A m \in settled : m \in Names
    /\ \A m \in dropped : m \in Names
    /\ ownedFail \in BOOLEAN
    /\ pendingFail \in BOOLEAN
    /\ remaining \in BOOLEAN
    /\ settleDone \in BOOLEAN
    /\ outcome \in Outcomes

\* ---------------------------------------------------------------- safety

\* A pending name is never dropped; only confirmed owners are.
PendingNeverDropped ==
    \A m \in Names : st[m] = "pending" => ~(m \in dropped)

\* A dropped owner must have had its creation settle succeed first.
OwnedDropNeedsSettlement ==
    \A m \in Names : m \in dropped => m \in settled

\* Only an owned name can be dropped.
DroppedImpliesOwned ==
    \A m \in Names : m \in dropped => st[m] = "owned"

\* An owned confirmation requires a prior pending registration.
OwnedNeedsPriorPending ==
    \A m \in Names : st[m] = "owned" => hadPending

\* A latched ledger issue fails the case once it is recorded.
IssueMeansFailure ==
    phase = "done" => (issue => outcome = "failed")

\* ---------------------------------------------------------------- liveness

EventuallyDone == <>(phase = "done")

====