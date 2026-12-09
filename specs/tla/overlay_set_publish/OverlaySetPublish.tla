---- MODULE OverlaySetPublish ----
EXTENDS Naturals
CONSTANT EarlyReport
VARIABLES phase, files, stale, report, mode, problem
vars == <<phase, files, stale, report, mode, problem>>

Init ==
  /\ phase = "Start"
  /\ files = [f \in 1..2 |-> "Old"]
  /\ stale = "Present"
  /\ report = "Old"
  /\ mode \in {"Write", "Check", "Print"}
  /\ problem = "None"

Begin ==
  /\ phase = "Start"
  /\ IF mode = "Write"
        THEN /\ phase' = "File1"
             /\ IF EarlyReport THEN report' = "New" ELSE UNCHANGED report
        ELSE /\ phase' = IF mode = "Print" THEN "Done" ELSE "Failed"
             /\ UNCHANGED report
  /\ UNCHANGED <<files, stale, mode, problem>>

Put(n, here, next) ==
  /\ phase = here
  /\ phase' = next
  /\ files' = [files EXCEPT ![n] = "New"]
  /\ UNCHANGED <<stale, report, mode, problem>>

RemoveStale ==
  /\ phase = "Remove"
  /\ phase' = "Report"
  /\ stale' = "Absent"
  /\ UNCHANGED <<files, report, mode, problem>>

PutReport ==
  /\ phase = "Report"
  /\ phase' = "Done"
  /\ report' = "New"
  /\ UNCHANGED <<files, stale, mode, problem>>

WriteFailure ==
  /\ phase \in {"File1", "File2", "Remove", "Report"}
  /\ phase' = "Failed"
  /\ problem' = phase
  /\ UNCHANGED <<files, stale, report, mode>>

Next ==
  \/ Begin
  \/ Put(1, "File1", "File2")
  \/ Put(2, "File2", "Remove")
  \/ RemoveStale
  \/ PutReport
  \/ WriteFailure

Spec == Init /\ [][Next]_vars
Ordered == \/ report = "Old"
           \/ /\ files[1] = "New"
               /\ files[2] = "New"
               /\ stale = "Absent"
WriteSuccessComplete ==
  mode = "Write" /\ phase = "Done" =>
    report = "New" /\ files[1] = "New" /\ files[2] = "New" /\ stale = "Absent"
ReadOnlyModes == mode # "Write" =>
  report = "Old" /\ files[1] = "Old" /\ files[2] = "Old" /\ stale = "Present"
NoPrefixOnFailure == ~(problem = "File2" /\ files[1] = "New" /\ report = "Old")
NoInstalledSetWithoutReport ==
  ~(problem = "Report" /\ files[1] = "New" /\ files[2] = "New"
                      /\ stale = "Absent" /\ report = "Old")
NoRemoveFailureAfterFiles ==
  ~(problem = "Remove" /\ files[1] = "New" /\ files[2] = "New" /\ stale = "Present")
====
