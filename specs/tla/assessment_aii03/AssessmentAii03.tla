---- MODULE AssessmentAii03 ----
EXTENDS Naturals

VARIABLES phase, inputKind, inputLogical, inputType, inputPhysical,
          outputLogical, outputType, outputPhysical
vars == <<phase, inputKind, inputLogical, inputType, inputPhysical,
          outputLogical, outputType, outputPhysical>>

Kinds == {"valid", "empty", "malformed", "invalid-type"}
Phases == {"ready", "parsed", "rejected"}

Init ==
    /\ phase = "ready"
    /\ inputKind \in Kinds
    /\ inputLogical = "Bucket"
    /\ inputType = "AWS::S3::Bucket"
    /\ inputPhysical \in {"bucket-1", "none"}
    /\ outputLogical = "none"
    /\ outputType = "none"
    /\ outputPhysical = "none"

ParseDeclaration ==
    /\ phase = "ready"
    /\ inputKind = "valid"
    /\ phase' = "parsed"
    /\ outputLogical' = inputLogical
    /\ outputType' = inputType
    /\ outputPhysical' = inputPhysical
    /\ UNCHANGED <<inputKind, inputLogical, inputType, inputPhysical>>

ParseEmpty ==
    /\ phase = "ready"
    /\ inputKind = "empty"
    /\ phase' = "parsed"
    /\ outputLogical' = "empty"
    /\ outputType' = "empty"
    /\ outputPhysical' = "none"
    /\ UNCHANGED <<inputKind, inputLogical, inputType, inputPhysical>>

RejectMalformed ==
    /\ phase = "ready"
    /\ inputKind \in {"malformed", "invalid-type"}
    /\ phase' = "rejected"
    /\ outputLogical' = "none"
    /\ outputType' = "none"
    /\ outputPhysical' = "none"
    /\ UNCHANGED <<inputKind, inputLogical, inputType, inputPhysical>>

TerminalStutter ==
    /\ phase \in {"parsed", "rejected"}
    /\ UNCHANGED vars

Next == ParseDeclaration \/ ParseEmpty \/ RejectMalformed \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in Phases
    /\ inputKind \in Kinds
    /\ inputPhysical \in {"bucket-1", "none"}
    /\ outputPhysical \in {"bucket-1", "none"}

PreservesDeclaration ==
    phase = "parsed" /\ inputKind = "valid" =>
        outputLogical = inputLogical /\ outputType = inputType /\ outputPhysical = inputPhysical

RejectsAtomically ==
    phase = "rejected" =>
        outputLogical = "none" /\ outputType = "none" /\ outputPhysical = "none"

EmptyIsValid == phase = "parsed" /\ inputKind = "empty" => outputLogical = "empty"
NotReachedHappy == ~(phase = "parsed" /\ inputKind = "valid" /\ outputLogical = "Bucket")
NotReachedFailure == ~(phase = "rejected" /\ inputKind = "malformed" /\ outputLogical = "none")
NotReachedEdge == ~(phase = "parsed" /\ inputKind = "empty" /\ outputLogical = "empty")
====
