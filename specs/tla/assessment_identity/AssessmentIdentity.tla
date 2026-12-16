---- MODULE AssessmentIdentity ----
EXTENDS Naturals
VARIABLES phase, major, partition, catalog, reads, attempt, expectedPartition, expectedCatalog
expected == <<expectedPartition, expectedCatalog>>
vars == <<phase, major, partition, catalog, reads, attempt, expectedPartition, expectedCatalog>>
Majors == {0, 1, 2, 65535}
Partitions == {"aws", "aws-cn", "aws-us-gov"}
Init ==
    /\ phase = "header" /\ attempt = 1 /\ reads = 0
    /\ expectedPartition \in Partitions /\ expectedCatalog \in {0,1}
    /\ major \in Majors /\ partition \in Partitions /\ catalog \in {0,1}
Check ==
    /\ phase = "header"
    /\ phase' = IF major = 1 /\ partition = expectedPartition /\ catalog = expectedCatalog
                THEN "admitted" ELSE "rejected"
    /\ UNCHANGED <<major, partition, catalog, reads, attempt>>
ReadPayload ==
    /\ phase = "admitted" /\ phase' = "read" /\ reads' = reads + 1
    /\ UNCHANGED <<major, partition, catalog, attempt>>
Reopen ==
    /\ phase = "read" /\ attempt = 1 /\ attempt' = 2 /\ phase' = "header"
    /\ major' \in Majors /\ partition' \in Partitions /\ catalog' \in {0,1}
    /\ UNCHANGED reads
Terminal == (phase = "rejected" \/ (phase = "read" /\ attempt = 2)) /\ UNCHANGED vars
Next == (Check \/ ReadPayload \/ Reopen \/ Terminal) /\ UNCHANGED expected
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"header", "admitted", "rejected", "read"}
    /\ attempt \in 1..2 /\ reads \in 0..2
    /\ expectedPartition \in Partitions /\ expectedCatalog \in {0,1}
    /\ major \in Majors /\ partition \in Partitions /\ catalog \in {0,1}
OnlyMatchingHeader == phase # "header" =>
    (phase = "rejected" <=> major # 1 \/ catalog # expectedCatalog \/ partition # expectedPartition)
NoPrematureRead == IF phase = "read" THEN reads = attempt ELSE reads + 1 = attempt
NotReachedHappy == ~(phase = "read" /\ reads = 2)
NotReachedFailure == ~(phase = "rejected" /\ major = 2 /\ partition = expectedPartition /\ catalog = expectedCatalog /\ reads = 1)
NotReachedEdge == ~(phase = "rejected" /\ major = 1 /\ partition = expectedPartition /\ catalog # expectedCatalog /\ reads = 1)
====
