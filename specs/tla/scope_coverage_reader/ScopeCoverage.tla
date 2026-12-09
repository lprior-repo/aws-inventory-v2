---- MODULE ScopeCoverage ----
EXTENDS Integers, FiniteSets, TLC
CONSTANT Fault
VARIABLES history, work, phase, heldHistory, heldWork, before, report

A == "a"
B == "b"
Rows == {
    [scope |-> A, outcome |-> "complete", observed |-> 1, start |-> 1, sweep |-> 1],
    [scope |-> A, outcome |-> "partial", observed |-> 2, start |-> 2, sweep |-> 2],
    [scope |-> A, outcome |-> "unobserved", observed |-> 1, start |-> 3, sweep |-> 3],
    [scope |-> B, outcome |-> "complete", observed |-> 3, start |-> 3, sweep |-> 4],
    [scope |-> A, outcome |-> "complete", observed |-> 3, start |-> 3, sweep |-> 5]}
Modes == {"all", "missing", "empty"}
Limits == 1..2
InitialHistory == {r \in Rows : r.sweep = 1}
Max(a,b) == IF a > b THEN a ELSE b
Rank(r, raw) == IF ~raw /\ r.outcome = "unobserved"
                THEN Max(r.start,r.observed) ELSE r.observed
Newer(r,s,raw) == \/ Rank(r,raw) > Rank(s,raw)
                  \/ Rank(r,raw) = Rank(s,raw) /\ r.sweep > s.sweep
Latest(h,raw) == {r \in h : ~\E s \in h : s.scope = r.scope /\ Newer(s,r,raw)}
CompleteAt(h, key) ==
    LET ts == {r.observed : r \in {q \in h : q.scope = key /\ q.outcome = "complete"}}
    IN IF ts = {} THEN 0 ELSE CHOOSE t \in ts : \A u \in ts : t >= u
Age(r) == Max(0,2-r.observed)
Displayed(h,l) == {[selected |-> r, lastComplete |-> CompleteAt(h,r.scope), age |-> Age(r)] : r \in l}
Matches(l,m) == {r \in l : m = "all" \/ (m = "missing" /\ r.outcome = "unobserved")}
Older(r,s) == r.observed < s.observed \/ (r.observed = s.observed /\ r.scope = A /\ s.scope = B)
Page(m,n) == {r \in m : Cardinality({s \in m : Older(s,r)}) < n}
Count(l) == [total |-> Cardinality(l),
             complete |-> Cardinality({r \in l : r.outcome = "complete"}),
             partial |-> Cardinality({r \in l : r.outcome = "partial"}),
             unobserved |-> Cardinality({r \in l : r.outcome = "unobserved"})]
Observe(h, mode, limit, raw, filterTotals) ==
    LET l == Latest(h,raw)
        m == Matches(l,mode)
    IN [mode |-> mode, limit |-> limit, totals |-> Count(IF filterTotals THEN m ELSE l),
        matching |-> Cardinality(m), listed |-> Displayed(h,Page(m,limit))]
Pending(w) == [queued |-> IF w = "queued" THEN 1 ELSE 0,
               leased |-> IF w = "leased" THEN 1 ELSE 0]
Init == /\ history = InitialHistory /\ work = "queued" /\ phase = "idle"
        /\ heldHistory = {} /\ heldWork = "queued" /\ before = "none" /\ report = "none"
Append(it) == /\ it \in Rows \ history
              /\ history' = history \cup {it}
              /\ UNCHANGED <<work,phase,heldHistory,heldWork,before,report>>
StepWork == /\ work # "done"
            /\ work' = IF work = "queued" THEN "leased" ELSE "done"
            /\ UNCHANGED <<history,phase,heldHistory,heldWork,before,report>>
Begin == /\ phase = "idle" /\ phase' = "history"
         /\ heldHistory' = history /\ heldWork' = work
         /\ UNCHANGED <<history,work,before,report>>
ReadHistory(mode, limit) == /\ phase = "history" /\ phase' = "pending"
                          /\ before' = Observe(heldHistory,mode,limit,Fault = "raw",Fault = "totals")
                          /\ UNCHANGED <<history,work,heldHistory,heldWork,report>>
ReadPending == /\ phase = "pending" /\ phase' = "finished"
               /\ report' = [observations |-> before,
                              pending |-> Pending(IF Fault = "new_snapshot" THEN work ELSE heldWork)]
               /\ UNCHANGED <<history,work,heldHistory,heldWork,before>>
Next == \/ \E it \in Rows : Append(it)
        \/ StepWork \/ Begin \/ \E mode \in Modes, lim \in Limits : ReadHistory(mode,lim)
        \/ ReadPending
Spec == Init /\ [][Next]_<<history,work,phase,heldHistory,heldWork,before,report>>
LatestAndPersistentAge ==
    phase \in {"pending","finished"} =>
      before.listed = Observe(heldHistory,before.mode,before.limit,FALSE,FALSE).listed
SummaryIndependence ==
    phase \in {"pending","finished"} =>
      (before.totals = Count(Latest(heldHistory,FALSE)) /\ before.matching <= before.totals.total)
SameSnapshot == phase = "finished" => report.pending = Pending(heldWork)
NoOmittedRowWitness ==
    ~(phase = "finished" /\ \E entry \in before.listed :
      entry.selected.outcome = "unobserved" /\ entry.lastComplete = 1 /\ entry.age = 1)
NoEmptyFilterWitness ==
    ~(phase = "finished" /\ before.mode = "empty" /\ before.totals.total > 0 /\ before.listed = {})
====
