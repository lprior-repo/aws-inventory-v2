---------------- MODULE AssessmentAib01 ----------------
EXTENDS Naturals, Integers

CONSTANT Mode

VARIABLES phase, account, region, service, usage, amount, resource, outcome
vars == <<phase, account, region, service, usage, amount, resource, outcome>>

Init ==
    /\ phase = "input"
    /\ account = "none"
    /\ region = "none"
    /\ service = "none"
    /\ usage = "none"
    /\ amount = 0
    /\ resource = "unknown"
    /\ outcome = "pending"

ValidLine ==
    /\ Mode = "happy"
    /\ phase = "input"
    /\ phase' = "happy"
    /\ account' = "P"
    /\ region' = "us-east-1"
    /\ service' = "EC2"
    /\ usage' = "BoxUsage"
    /\ amount' = 12300000000
    /\ resource' = "i-0123"
    /\ outcome' = "accepted"

MissingAmount ==
    /\ Mode = "failure"
    /\ phase = "input"
    /\ phase' = "failure"
    /\ account' = "P"
    /\ region' = "us-east-1"
    /\ service' = "EC2"
    /\ usage' = "BoxUsage"
    /\ amount' = 0
    /\ resource' = "i-0123"
    /\ outcome' = "rejected"

AbsentResource ==
    /\ Mode = "edge"
    /\ phase = "input"
    /\ phase' = "edge"
    /\ account' = "P"
    /\ region' = "us-east-1"
    /\ service' = "EC2"
    /\ usage' = "BoxUsage"
    /\ amount' = -100000000
    /\ resource' = "absent"
    /\ outcome' = "accepted"

Next == ValidLine \/ MissingAmount \/ AbsentResource \/ UNCHANGED vars
Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"input", "happy", "failure", "edge"}
    /\ account \in {"none", "P"}
    /\ region \in {"none", "us-east-1"}
    /\ service \in {"none", "EC2"}
    /\ usage \in {"none", "BoxUsage"}
    /\ amount \in Int
    /\ resource \in {"unknown", "i-0123", "absent"}
    /\ outcome \in {"pending", "accepted", "rejected"}
NotReachedHappy == phase # "happy"
NotReachedFailure == phase # "failure"
NotReachedEdge == phase # "edge"

======================================================