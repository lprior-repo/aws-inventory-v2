---- MODULE GraphClearVsCopy ----
EXTENDS Naturals
CONSTANTS InitialGraph, SourcePages, ClearBudget, CopyBudget, Mode
VARIABLES vertices, remaining, initialThisClear, phase, history, cleared, copied
vars == <<vertices,remaining,initialThisClear,phase,history,cleared,copied>>

Init == /\ vertices = InitialGraph /\ remaining = ClearBudget
        /\ initialThisClear = InitialGraph /\ phase = "Retry"
        /\ history = {} /\ cleared = FALSE /\ copied = FALSE

Start == /\ phase = "Retry" /\ phase' = "Clear"
         /\ initialThisClear' = vertices /\ remaining' = ClearBudget
         /\ cleared' = FALSE /\ copied' = FALSE
         /\ UNCHANGED <<vertices,history>>

DeletePage == /\ phase = "Clear" /\ vertices > 0 /\ remaining > 0
              /\ vertices' = vertices - 1 /\ remaining' = remaining - 1
              /\ UNCHANGED <<initialThisClear,phase,history,cleared,copied>>

EmptyProbe == /\ phase = "Clear" /\ vertices = 0
              /\ phase' = "Copy" /\ cleared' = TRUE
              /\ UNCHANGED <<vertices,remaining,initialThisClear,history,copied>>

ClearLimit == /\ phase = "Clear" /\ remaining = 0 /\ vertices > 0
              /\ IF Mode \in {"DirtyCopy", "FalseEmptyProbe"}
                    THEN /\ phase' = "Copy" /\ UNCHANGED <<vertices,history>>
                         /\ cleared' = (Mode = "FalseEmptyProbe")
                    ELSE /\ phase' = "Retry" /\ history' = history \cup {"ClearLimit"}
                         /\ vertices' = IF Mode = "RollbackDeletes" THEN initialThisClear ELSE vertices
                         /\ UNCHANGED cleared
              /\ UNCHANGED <<remaining,initialThisClear,copied>>

Copy == /\ phase = "Copy"
        /\ IF SourcePages <= CopyBudget
              THEN /\ vertices' = SourcePages /\ copied' = TRUE /\ phase' = "Finish"
                   /\ UNCHANGED history
              ELSE /\ vertices' = CopyBudget /\ copied' = FALSE /\ phase' = "Retry"
                   /\ history' = history \cup {"CopyIncomplete"}
        /\ UNCHANGED <<remaining,initialThisClear,cleared>>

Ack == /\ phase = "Finish" /\ phase' = "Ack"
       /\ UNCHANGED <<vertices,remaining,initialThisClear,history,cleared,copied>>

Next == Start \/ DeletePage \/ EmptyProbe \/ ClearLimit \/ Copy \/ Ack
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

MaxPages == IF InitialGraph > SourcePages THEN InitialGraph ELSE SourcePages
TypeOK == /\ vertices \in 0..MaxPages /\ initialThisClear \in 0..MaxPages
          /\ remaining \in 0..ClearBudget /\ phase \in {"Retry","Clear","Copy","Finish","Ack"}
          /\ history \subseteq {"ClearLimit","CopyIncomplete"} /\ cleared \in BOOLEAN /\ copied \in BOOLEAN
NoCopyBeforeEmpty == /\ phase \in {"Copy","Finish","Ack"} => cleared
                     /\ phase = "Copy" => vertices = 0
AckNeedsCopy == phase = "Ack" => copied /\ vertices = SourcePages
EventuallyAcknowledged == <>(phase = "Ack")
NoObservedClearLimit == "ClearLimit" \notin history
NoObservedCopyIncomplete == "CopyIncomplete" \notin history
====
