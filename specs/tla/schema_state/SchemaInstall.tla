------------------------------ MODULE SchemaInstall ------------------------------

EXTENDS Naturals, FiniteSets

CONSTANTS
    MaxCrashes,
    Mode,
    Mutant

Installers == {"i1", "i2"}
Digests    == {"d1", "d2"}
Dig(i) == IF Mode = "mismatch" /\ i = "i2" THEN "d2" ELSE "d1"

Batches  == {{"k1", "k2"}, {"k3"}}
Kinds    == UNION Batches

ExtSteps == {"legacy", "dispersed", "cursor", "edge", "tagsrc"}

Phases == {"idle", "fresh", "populate", "ext", "publish", "done", "refused"}

VARIABLES
    stored,
    kinds,
    ext,
    published,
    phase,
    crashes

vars == <<stored, kinds, ext, published, phase, crashes>>

PlanFor(i) ==
    IF stored = "none" THEN "fresh"
    ELSE IF published THEN "refused"
    ELSE IF stored = Dig(i) THEN "populate"
    ELSE "refused"

Init ==
    /\ stored = "none"
    /\ kinds = {}
    /\ ext = {}
    /\ published = FALSE
    /\ phase = [i \in Installers |-> "idle"]
    /\ crashes = 0

Read(i) ==
    /\ phase[i] = "idle"
    /\ phase' = [phase EXCEPT ![i] = PlanFor(i)]
    /\ UNCHANGED <<stored, kinds, ext, published, crashes>>

FreshCommit(i) ==
    /\ phase[i] = "fresh"
    /\ IF stored = "none" \/ Mutant = "OverwriteDigest"
       THEN /\ stored' = Dig(i)
            /\ phase' = [phase EXCEPT ![i] = "populate"]
       ELSE IF stored = Dig(i)
       THEN /\ stored' = stored
            /\ phase' = [phase EXCEPT ![i] = "populate"]
       ELSE /\ stored' = stored
            /\ phase' = [phase EXCEPT ![i] = "refused"]
    /\ UNCHANGED <<kinds, ext, published, crashes>>

Populate(i) ==
    /\ phase[i] = "populate"
    /\ \E b \in Batches :
         /\ ~(b \subseteq kinds)
         /\ kinds' = kinds \cup b
    /\ UNCHANGED <<stored, ext, published, phase, crashes>>

PopulateDone(i) ==
    /\ phase[i] = "populate"
    /\ kinds = Kinds
    /\ phase' = [phase EXCEPT ![i] = "ext"]
    /\ UNCHANGED <<stored, kinds, ext, published, crashes>>

ExtStep(i, s) ==
    /\ phase[i] = "ext"
    /\ s \notin ext
    /\ ext' = ext \cup {s}
    /\ UNCHANGED <<stored, kinds, published, phase, crashes>>

ExtDone(i) ==
    /\ phase[i] = "ext"
    /\ ext = ExtSteps
    /\ phase' = [phase EXCEPT ![i] = "publish"]
    /\ UNCHANGED <<stored, kinds, ext, published, crashes>>

Publish(i) ==
    /\ \/ phase[i] = "publish"
       \/ (Mutant = "PublishFirst" /\ phase[i] = "populate")
    /\ published' = TRUE
    /\ phase' = [phase EXCEPT ![i] = "done"]
    /\ UNCHANGED <<stored, kinds, ext, crashes>>

Crash(i) ==
    /\ phase[i] \in {"fresh", "populate", "ext", "publish"}
    /\ crashes < MaxCrashes
    /\ phase' = [phase EXCEPT ![i] = "idle"]
    /\ crashes' = crashes + 1
    /\ UNCHANGED <<stored, kinds, ext, published>>

Progress(i) ==
    \/ Read(i)
    \/ FreshCommit(i)
    \/ Populate(i)
    \/ PopulateDone(i)
    \/ (\E s \in ExtSteps : ExtStep(i, s))
    \/ ExtDone(i)
    \/ Publish(i)

Next == \E i \in Installers : Progress(i) \/ Crash(i)

Spec == Init /\ [][Next]_vars /\ \A i \in Installers : WF_vars(Progress(i))

-----------------------------------------------------------------------------

TypeOK ==
    /\ stored \in Digests \cup {"none"}
    /\ kinds \subseteq Kinds
    /\ ext \subseteq ExtSteps
    /\ published \in BOOLEAN
    /\ phase \in [Installers -> Phases]
    /\ crashes \in 0..MaxCrashes

BatchAtomic == \A b \in Batches : (b \cap kinds # {}) => b \subseteq kinds

ReadyComplete ==
    published => (stored \in Digests /\ kinds = Kinds /\ ext = ExtSteps)

DigestMatch ==
    \A i \in Installers : phase[i] = "done" => (published /\ stored = Dig(i))

NoOverwrite == [][stored # "none" => stored' = stored]_vars

EventuallyPublished == <>published

=============================================================================
