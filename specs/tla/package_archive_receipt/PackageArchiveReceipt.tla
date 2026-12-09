---- MODULE PackageArchiveReceipt ----
EXTENDS Naturals, FiniteSets
CONSTANTS Fault, SameBytes
ASSUME Fault \in {"None", "Reread", "SkipVerify", "EarlyAck", "EarlyReplace"}

VARIABLES phase, src, captured, rootManifest, temporary, archived, verified, hashed, persisted
vars == <<phase, src, captured, rootManifest, temporary, archived, verified, hashed, persisted>>
Files == {"A", "B"}
Unknown == 0
Old == 1
Current == 2
Changed == 3
Image == [Files -> Unknown..Changed]
Empty == [f \in Files |-> Unknown]
Before == [f \in Files |-> Old]
Complete(img) == \A f \in Files : img[f] # Unknown

Init ==
    /\ phase = "Read" /\ src = (IF SameBytes THEN Before ELSE [f \in Files |-> Current])
    /\ captured = Empty /\ temporary = Empty
    /\ rootManifest = Before /\ archived = Before
    /\ verified = FALSE /\ hashed = FALSE /\ persisted = FALSE

Change == /\ ~SameBytes /\ phase \notin {"Done", "Failed"}
          /\ src # [f \in Files |-> Changed]
          /\ src' = [f \in Files |-> Changed]
          /\ UNCHANGED <<phase, captured, rootManifest, temporary, archived, verified, hashed, persisted>>

Read(f) == /\ phase = "Read" /\ f \in Files /\ captured[f] = Unknown
           /\ captured' = [captured EXCEPT ![f] = src[f]]
           /\ UNCHANGED <<phase, src, rootManifest, temporary, archived, verified, hashed, persisted>>

InstallManifest ==
    /\ phase = "Read" /\ Complete(captured)
    /\ phase' = "Write" /\ rootManifest' = captured
    /\ UNCHANGED <<src, captured, temporary, archived, verified, hashed, persisted>>

WriteTemp ==
    /\ phase = "Write" /\ phase' = "Verify"
    /\ temporary' = IF Fault = "Reread" THEN src ELSE captured
    /\ UNCHANGED <<src, captured, rootManifest, archived, verified, hashed, persisted>>

Verify ==
    /\ phase = "Verify" /\ temporary = captured /\ phase' = "Hash"
    /\ verified' = TRUE
    /\ UNCHANGED <<src, captured, rootManifest, temporary, archived, hashed, persisted>>
SkipVerification ==
    /\ Fault = "SkipVerify" /\ phase = "Verify" /\ phase' = "Hash"
    /\ UNCHANGED <<src, captured, rootManifest, temporary, archived, verified, hashed, persisted>>

Receipt ==
    /\ phase = "Hash" /\ phase' = "Publish" /\ hashed' = TRUE
    /\ UNCHANGED <<src, captured, rootManifest, temporary, archived, verified, persisted>>

Publish ==
    /\ phase = "Publish" /\ phase' = "Done" /\ archived' = temporary
    /\ persisted' = TRUE
    /\ UNCHANGED <<src, captured, rootManifest, temporary, verified, hashed>>

ReturnBeforePersist ==
    /\ Fault = "EarlyAck" /\ phase = "Publish" /\ phase' = "Done"
    /\ UNCHANGED <<src, captured, rootManifest, temporary, archived, verified, hashed, persisted>>

Fail ==
    /\ phase \notin {"Done", "Failed"} /\ phase' = "Failed"
    /\ archived' = IF Fault = "EarlyReplace" /\ phase = "Publish" THEN temporary ELSE archived
    /\ UNCHANGED <<src, captured, rootManifest, temporary, verified, hashed, persisted>>

Next == Change \/ (\E f \in Files : Read(f)) \/ InstallManifest \/ WriteTemp
        \/ Verify \/ SkipVerification \/ Receipt \/ Publish \/ ReturnBeforePersist \/ Fail

Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ phase \in {"Read", "Write", "Verify", "Hash", "Publish", "Failed", "Done"}
    /\ src \in Image /\ captured \in Image /\ rootManifest \in Image
    /\ temporary \in Image /\ archived \in Image
    /\ verified \in BOOLEAN /\ hashed \in BOOLEAN /\ persisted \in BOOLEAN
TempFromCapture == phase \in {"Verify", "Hash", "Publish", "Done"} => temporary = captured
SuccessHasVerifiedPersist == phase = "Done" =>
    verified /\ hashed /\ persisted /\ archived = rootManifest /\ rootManifest = captured
FailurePreservesArchive == phase = "Failed" => archived = Before

NeverSuccess == phase # "Done"
NeverFailedAfterManifest == phase # "Failed" \/ rootManifest = Before
NeverFailedAfterHash == phase # "Failed" \/ ~hashed
NeverMixedCapture == phase # "Done" \/ Cardinality({captured[f] : f \in Files}) = 1
====
