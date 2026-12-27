---- MODULE Publication ----
EXTENDS Naturals

CONSTANTS DProcs, IProcs,
          BUG_LINK_BEFORE_SYNC, BUG_NO_LOCK, BUG_RECEIPT_OVERWRITE,
          CRASH

ASSUME DProcs # {} /\ IProcs # {}
ASSUME BUG_LINK_BEFORE_SYNC \in BOOLEAN /\ BUG_NO_LOCK \in BOOLEAN
ASSUME BUG_RECEIPT_OVERWRITE \in BOOLEAN /\ CRASH \in BOOLEAN

DPhases == {"run", "linked", "ok", "err"}
IPhases == {"idle", "locked", "staged", "committed", "failed", "released"}

VARIABLES tmp,
          tsync,
          dph,
          name,
          nameIno,
          ndata,
          ndir,
          staged,
          rsync,
          receipt,
          rtorn,
          rdir,
          holding,
          iph,
          crashed

vars == <<tmp, tsync, dph, name, nameIno, ndata, ndir, staged, rsync,
          receipt, rtorn, rdir, holding, iph, crashed>>

TypeOK ==
    /\ tmp \in [DProcs -> {"none", "partial", "full"}]
    /\ tsync \in [DProcs -> BOOLEAN]
    /\ dph \in [DProcs -> DPhases]
    /\ name \in {"absent", "good", "torn"}
    /\ nameIno \in DProcs \cup {"none"}
    /\ ndata \in BOOLEAN /\ ndir \in BOOLEAN
    /\ staged \subseteq IProcs
    /\ rsync \subseteq IProcs
    /\ receipt \in IProcs \cup {"none"}
    /\ rtorn \in BOOLEAN /\ rdir \in BOOLEAN
    /\ holding \subseteq IProcs
    /\ iph \in [IProcs -> IPhases]
    /\ crashed \in BOOLEAN

Init ==
    /\ tmp = [p \in DProcs |-> "none"]
    /\ tsync = [p \in DProcs |-> FALSE]
    /\ dph = [p \in DProcs |-> "run"]
    /\ name = "absent" /\ nameIno = "none" /\ ndata = FALSE /\ ndir = FALSE
    /\ staged = {} /\ rsync = {}
    /\ receipt = "none" /\ rtorn = FALSE /\ rdir = FALSE
    /\ holding = {}
    /\ iph = [i \in IProcs |-> "idle"]
    /\ crashed = FALSE

Begin(p) ==
    /\ ~crashed /\ dph[p] = "run" /\ tmp[p] = "none"
    /\ tmp' = [tmp EXCEPT ![p] = "partial"]
    /\ UNCHANGED <<tsync, dph, name, nameIno, ndata, ndir, staged, rsync,
                   receipt, rtorn, rdir, holding, iph, crashed>>

Finish(p) ==
    /\ ~crashed /\ dph[p] = "run" /\ tmp[p] = "partial"
    /\ tmp' = [tmp EXCEPT ![p] = "full"]
    /\ UNCHANGED <<tsync, dph, name, nameIno, ndata, ndir, staged, rsync,
                   receipt, rtorn, rdir, holding, iph, crashed>>

Sync(p) ==
    /\ ~crashed /\ dph[p] = "run" /\ tmp[p] \in {"partial", "full"}
    /\ ~tsync[p]
    /\ tsync' = [tsync EXCEPT ![p] = TRUE]
    /\ ndata' = IF nameIno = p THEN TRUE ELSE ndata
    /\ UNCHANGED <<tmp, dph, name, nameIno, ndir, staged, rsync,
                   receipt, rtorn, rdir, holding, iph, crashed>>

Fail(p) ==
    /\ ~crashed /\ dph[p] = "run"
    /\ dph' = [dph EXCEPT ![p] = "err"]
    /\ tmp' = [tmp EXCEPT ![p] = "none"]
    /\ tsync' = [tsync EXCEPT ![p] = FALSE]
    /\ UNCHANGED <<name, nameIno, ndata, ndir, staged, rsync,
                   receipt, rtorn, rdir, holding, iph, crashed>>

Link(p) ==
    /\ ~crashed /\ dph[p] = "run" /\ name = "absent"
    /\ \/ (tmp[p] = "full" /\ tsync[p])
       \/ (BUG_LINK_BEFORE_SYNC /\ tmp[p] \in {"partial", "full"})
    /\ name' = "good"
    /\ nameIno' = p
    /\ ndata' = tsync[p]
    /\ ndir' = FALSE
    /\ dph' = [dph EXCEPT ![p] = "linked"]
    /\ UNCHANGED <<tmp, tsync, staged, rsync, receipt, rtorn, rdir,
                   holding, iph, crashed>>

Exists(p) ==
    /\ ~crashed /\ dph[p] = "run" /\ name # "absent"
    /\ dph' = [dph EXCEPT ![p] = IF name = "good" THEN "ok" ELSE "err"]
    /\ tmp' = [tmp EXCEPT ![p] = "none"]
    /\ tsync' = [tsync EXCEPT ![p] = FALSE]
    /\ UNCHANGED <<name, nameIno, ndata, ndir, staged, rsync,
                   receipt, rtorn, rdir, holding, iph, crashed>>

DirSync(p) ==
    /\ ~crashed /\ dph[p] = "linked" /\ nameIno = p
    /\ dph' = [dph EXCEPT ![p] = "ok"]
    /\ ndir' = TRUE
    /\ UNCHANGED <<tmp, tsync, name, nameIno, ndata, staged, rsync,
                   receipt, rtorn, rdir, holding, iph, crashed>>

Lock(i) ==
    /\ ~crashed /\ iph[i] = "idle"
    /\ (BUG_NO_LOCK \/ holding = {})
    /\ holding' = holding \cup {i}
    /\ iph' = [iph EXCEPT ![i] = "locked"]
    /\ UNCHANGED <<tmp, tsync, dph, name, nameIno, ndata, ndir, staged, rsync,
                   receipt, rtorn, rdir, crashed>>

Stage(i) ==
    /\ ~crashed /\ iph[i] = "locked" /\ i \in holding
    /\ staged' = staged \cup {i}
    /\ iph' = [iph EXCEPT ![i] = "staged"]
    /\ UNCHANGED <<tmp, tsync, dph, name, nameIno, ndata, ndir, rsync,
                   receipt, rtorn, rdir, holding, crashed>>

WriteSync(i) ==
    /\ ~crashed /\ i \in staged /\ i \notin rsync
    /\ rsync' = rsync \cup {i}
    /\ UNCHANGED <<tmp, tsync, dph, name, nameIno, ndata, ndir, staged,
                   receipt, rtorn, rdir, holding, iph, crashed>>

Commit(i) ==
    /\ ~crashed /\ iph[i] = "staged" /\ i \in holding /\ receipt = "none"
    /\ \/ i \in rsync
       \/ BUG_LINK_BEFORE_SYNC
    /\ receipt' = i
    /\ rtorn' = (i \notin rsync)
    /\ rdir' = FALSE
    /\ iph' = [iph EXCEPT ![i] = "committed"]
    /\ UNCHANGED <<tmp, tsync, dph, name, nameIno, ndata, ndir, staged, rsync,
                   holding, crashed>>

CommitOverwrite(i) ==
    /\ ~crashed /\ BUG_RECEIPT_OVERWRITE /\ iph[i] = "staged" /\ i \in holding
    /\ receipt # "none"
    /\ i \in rsync
    /\ receipt' = i
    /\ rtorn' = FALSE
    /\ rdir' = FALSE
    /\ iph' = [iph EXCEPT ![i] = "committed"]
    /\ UNCHANGED <<tmp, tsync, dph, name, nameIno, ndata, ndir, staged, rsync,
                   holding, crashed>>

Conflict(i) ==
    /\ ~crashed /\ ~BUG_RECEIPT_OVERWRITE
    /\ iph[i] = "staged" /\ i \in holding /\ receipt # "none"
    /\ iph' = [iph EXCEPT ![i] = "failed"]
    /\ UNCHANGED <<tmp, tsync, dph, name, nameIno, ndata, ndir, staged, rsync,
                   receipt, rtorn, rdir, holding, crashed>>

ReceiptDirSync(i) ==
    /\ ~crashed /\ iph[i] = "committed" /\ receipt = i /\ ~rdir
    /\ rdir' = TRUE
    /\ UNCHANGED <<tmp, tsync, dph, name, nameIno, ndata, ndir, staged, rsync,
                   receipt, rtorn, holding, iph, crashed>>

Unlock(i) ==
    /\ ~crashed /\ i \in holding
    /\ \/ (iph[i] = "committed" /\ rdir)
       \/ iph[i] = "failed"
    /\ holding' = holding \ {i}
    /\ iph' = [iph EXCEPT ![i] = "released"]
    /\ UNCHANGED <<tmp, tsync, dph, name, nameIno, ndata, ndir, staged, rsync,
                   receipt, rtorn, rdir, crashed>>

PowerLoss ==
    /\ CRASH /\ ~crashed
    /\ \E nn \in {name, "absent", "torn"} :
        /\ \/ nn = name
           \/ (nn = "absent" /\ ~ndir)
           \/ (nn = "torn" /\ name = "good" /\ ~ndata)
        /\ name' = nn
    /\ \E r \in {receipt, "none"} :
        /\ \/ r = receipt
           \/ (r = "none" /\ ~rdir)
        /\ receipt' = r
    /\ rtorn' = (receipt' # "none" /\ rtorn)
    /\ crashed' = TRUE
    /\ tmp' = [p \in DProcs |-> "none"]
    /\ tsync' = [p \in DProcs |-> FALSE]
    /\ UNCHANGED <<dph, nameIno, ndata, ndir, staged, rsync, rdir, holding, iph>>

allDone == (\A p \in DProcs : dph[p] \in {"ok", "err"})
           /\ (\A i \in IProcs : iph[i] \in {"idle", "released", "failed"})

Terminated == (crashed \/ allDone) /\ UNCHANGED vars

Next ==
    \/ \E p \in DProcs :
        Begin(p) \/ Finish(p) \/ Sync(p) \/ Fail(p) \/ Link(p) \/ Exists(p) \/ DirSync(p)
    \/ \E i \in IProcs :
        Lock(i) \/ Stage(i) \/ WriteSync(i) \/ Commit(i) \/ CommitOverwrite(i)
        \/ Conflict(i) \/ ReceiptDirSync(i) \/ Unlock(i)
    \/ PowerLoss
    \/ Terminated

Spec == Init /\ [][Next]_vars

NoTornName == name # "torn"
NoTornReceipt == ~rtorn
MutualExclusion == \A i, j \in holding : i = j
DownloadOkHasGood == \A p \in DProcs : (dph[p] = "ok" /\ ~crashed) => name = "good"
ReceiptOfCommitted == \A i \in IProcs : (iph[i] = "committed" /\ ~crashed) => receipt = i

GoodStable == [][(name = "good") => (name' = "good" \/ crashed')]_vars
ReceiptStable == [][(receipt # "none" /\ ~crashed') => (receipt' = receipt)]_vars
====
