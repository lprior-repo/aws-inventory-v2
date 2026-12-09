---- MODULE CatalogBootstrapReceipt ----
EXTENDS Naturals

CONSTANTS Cached, SkipManifest
ASSUME /\ Cached \in BOOLEAN /\ SkipManifest \in BOOLEAN
VARIABLES step, files, checked, embedded, atEmbed
vars == <<step, files, checked, embedded, atEmbed>>

None == 0
Old == 1
New == 2
Slots == {"prefix", "catalog", "relations", "iam", "lock", "manifest"}
Empty == [s \in Slots |-> None]
Complete == [s \in Slots |-> New]
Stages == {"Verify", "Prefix", "Compile", "Relations", "Iam",
           "Lock", "Hash", "Manifest", "Done", "Failed"}

Init ==
    /\ step = "Verify"
    /\ files = [s \in Slots |-> IF Cached THEN Old ELSE None]
    /\ checked = FALSE
    /\ embedded = None
    /\ atEmbed = Empty

Advance(from, to) ==
    /\ step = from /\ step' = to
    /\ UNCHANGED <<files, checked, embedded, atEmbed>>
Publish(from, to, slot) ==
    /\ step = from /\ step' = to
    /\ files' = [files EXCEPT ![slot] = New]
    /\ UNCHANGED <<checked, embedded, atEmbed>>

HashCurrent ==
    /\ \A slot \in (Slots \ {"manifest"}) : files[slot] = New
    /\ Advance("Hash", "Manifest")
CompleteBootstrap == Publish("Manifest", "Done", "manifest")
OmitManifest == /\ SkipManifest /\ Advance("Manifest", "Done")
Fail ==
    /\ step \in (Stages \ {"Done", "Failed"})
    /\ step' = "Failed"
    /\ UNCHANGED <<files, checked, embedded, atEmbed>>

CheckBuild ==
    /\ ~checked /\ files.catalog # None
    /\ checked' = TRUE
    /\ UNCHANGED <<step, files, embedded, atEmbed>>
Embed ==
    /\ checked /\ embedded = None /\ files.catalog # None
    /\ embedded' = files.catalog /\ atEmbed' = files
    /\ UNCHANGED <<step, files, checked>>

Next ==
    \/ Advance("Verify", "Prefix")
    \/ Publish("Prefix", "Compile", "prefix")
    \/ Publish("Compile", "Relations", "catalog")
    \/ Publish("Relations", "Iam", "relations")
    \/ Publish("Iam", "Lock", "iam")
    \/ Publish("Lock", "Hash", "lock")
    \/ HashCurrent
    \/ CompleteBootstrap
    \/ OmitManifest
    \/ Fail
    \/ CheckBuild
    \/ Embed

Spec == Init /\ [][Next]_vars
TypeOK ==
    /\ step \in Stages /\ checked \in BOOLEAN /\ embedded \in None..New
    /\ files \in [Slots -> None..New] /\ atEmbed \in [Slots -> None..New]
SuccessIsCoherent == step = "Done" => files = Complete
EmbeddedNeedsFile == embedded # None => checked /\ atEmbed.catalog = embedded
NeverSucceeded == step # "Done"
NeverEmbedsOld == embedded # Old
NeverEmbedsIncompleteNew == embedded # New \/ atEmbed = Complete
NeverFailedAfterCatalog == step # "Failed" \/ files.catalog # New
====
