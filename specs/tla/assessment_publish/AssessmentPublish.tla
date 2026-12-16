---- MODULE AssessmentPublish ----
EXTENDS FiniteSets
CONSTANTS Sections
VARIABLES phase, staged, digest, synced, current
vars == <<phase, staged, digest, synced, current>>
Phases == {"start", "staged1", "staged2", "sealblocked", "sealed", "synced", "replaced", "digestfail", "crash-postseal"}
DigestStates == {"none", "match", "mismatch"}
Init ==
  /\ phase = "start"
  /\ staged = {}
  /\ digest = "none"
  /\ synced = FALSE
  /\ current = "old"
StageFirst ==
  /\ phase = "start"
  /\ \E s \in Sections : phase' = "staged1" /\ staged' = {s}
  /\ UNCHANGED <<digest, synced, current>>
StageSecond ==
  /\ phase \in {"staged1", "sealblocked"}
  /\ digest # "mismatch"
  /\ phase' = "staged2" /\ staged' = Sections
  /\ digest' = "none"
  /\ UNCHANGED <<synced, current>>
VerifyDigest ==
  /\ phase \in {"staged1", "staged2"} /\ digest = "none"
  /\ \/ digest' = "match"
     \/ digest' = "mismatch"
  /\ UNCHANGED <<phase, staged, synced, current>>
Seal ==
  /\ phase \in {"staged1", "staged2"} /\ digest = "match" /\ staged = Sections
  /\ phase' = "sealed"
  /\ UNCHANGED <<staged, digest, synced, current>>
SealRejected ==
  /\ phase \in {"staged1", "staged2"} /\ digest = "match" /\ staged # Sections
  /\ phase' = "sealblocked"
  /\ UNCHANGED <<staged, digest, synced, current>>
DigestFail ==
  /\ phase \in {"staged1", "staged2", "sealblocked"} /\ digest = "mismatch"
  /\ phase' = "digestfail"
  /\ UNCHANGED <<staged, digest, synced, current>>
Sync ==
  /\ phase = "sealed"
  /\ phase' = "synced" /\ synced' = TRUE
  /\ UNCHANGED <<staged, digest, current>>
Replace ==
  /\ phase = "synced"
  /\ phase' = "replaced" /\ current' = "new"
  /\ UNCHANGED <<staged, digest, synced>>
Crash ==
  /\ phase \in {"sealed", "synced"}
  /\ phase' = "crash-postseal"
  /\ UNCHANGED <<staged, digest, synced, current>>
Stutter ==
  /\ phase \in {"replaced", "digestfail", "crash-postseal"}
  /\ UNCHANGED vars
Next ==
  \/ StageFirst \/ StageSecond \/ VerifyDigest \/ Seal \/ SealRejected
  \/ DigestFail \/ Sync \/ Replace \/ Crash \/ Stutter
Spec == Init /\ [][Next]_vars
TypeOK ==
  /\ phase \in Phases
  /\ staged \subseteq Sections
  /\ digest \in DigestStates
  /\ synced \in BOOLEAN
  /\ current \in {"old", "new"}
SealGate ==
  /\ phase \in {"sealed", "synced", "replaced"} => staged = Sections /\ digest = "match"
SealBlockedImpliesIncomplete ==
  /\ phase = "sealblocked" => staged # Sections
PublishChain ==
  /\ phase = "replaced" => staged = Sections /\ digest = "match" /\ synced
AtomicReplace ==
  /\ (current = "new" <=> phase = "replaced")
  /\ (phase = "staged2" /\ digest = "match" => staged = Sections)
CrashKeepsPreviousGood ==
  /\ phase = "crash-postseal" => current = "old"
DigestFailKeepsPreviousGood ==
  /\ phase = "digestfail" => current = "old"
ReachedHappy == phase = "replaced"
ReachedFailure == phase = "digestfail" /\ digest = "mismatch"
ReachedEdge == phase = "crash-postseal" /\ current = "old"
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====