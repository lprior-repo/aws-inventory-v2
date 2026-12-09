---- MODULE IamArtifactInstall ----
EXTENDS Naturals, FiniteSets
CONSTANTS N, AllowRollbackFailure, SkipRestore
VARIABLES phase, original, staged, installed, live, rollbackErrors
vars == <<phase, original, staged, installed, live, rollbackErrors>>
Files == 1..N
Init ==
    /\ phase = "Stage"
    /\ original \in SUBSET Files
    /\ staged = 0 /\ installed = 0
    /\ live = [i \in Files |-> IF i \in original THEN "old" ELSE "absent"]
    /\ rollbackErrors = {}
OriginalAt(i) == IF i \in original THEN "old" ELSE "absent"
Restored == \A i \in Files : live[i] = OriginalAt(i)
StageOne ==
    /\ phase = "Stage" /\ staged < N
    /\ staged' = staged+1 /\ UNCHANGED <<original,installed,live,rollbackErrors>>
    /\ phase' = IF staged'=N THEN "Install" ELSE "Stage"
StageFailure ==
    /\ phase = "Stage"
    /\ phase' = "StageFailed"
    /\ UNCHANGED <<original,staged,installed,live,rollbackErrors>>
PublishOne ==
    /\ phase = "Install" /\ installed < N
    /\ installed' = installed+1 /\ live' = [live EXCEPT ![installed'] = "new"]
    /\ phase' = IF installed'=N THEN "Succeeded" ELSE "Install"
    /\ UNCHANGED <<original,staged,rollbackErrors>>
PublicationFailure ==
    /\ phase = "Install"
    /\ phase' = IF installed = 0 THEN "PublicationFailed" ELSE "Rollback"
    /\ UNCHANGED <<original,staged,installed,live,rollbackErrors>>
RollbackOne ==
    /\ phase = "Rollback" /\ installed > 0
    /\ \E fail \in BOOLEAN :
       /\ fail => AllowRollbackFailure
       /\ live' = IF fail \/ SkipRestore THEN live ELSE [live EXCEPT ![installed] = OriginalAt(installed)]
       /\ rollbackErrors' = IF fail THEN rollbackErrors \cup {installed} ELSE rollbackErrors
    /\ installed' = installed-1
    /\ phase' = IF installed'=0 THEN "PublicationFailed" ELSE "Rollback"
    /\ UNCHANGED <<original,staged>>
Interrupted ==
    /\ phase \in {"Stage","Install","Rollback"}
    /\ phase' = "Interrupted"
    /\ UNCHANGED <<original,staged,installed,live,rollbackErrors>>
Next == StageOne \/ StageFailure \/ PublishOne \/ PublicationFailure \/ RollbackOne \/ Interrupted
Spec == Init /\ [][Next]_vars
NoLiveChangeBeforeStagingCompletes == staged < N => Restored
SuccessfulInstallIsFresh == phase = "Succeeded" => \A i \in Files : live[i] = "new"
CleanFailureRestores == phase \in {"StageFailed","PublicationFailed"} /\ rollbackErrors = {} => Restored
TerminalFailureIdentifiesUnrestored ==
    phase = "PublicationFailed" => {i \in Files : live[i] # OriginalAt(i)} = rollbackErrors
NoInterruptedMixedGeneration ==
    phase = "Interrupted" => Restored \/ (\A i \in Files : live[i]="new")
NoRollbackFailure == rollbackErrors = {}
====
