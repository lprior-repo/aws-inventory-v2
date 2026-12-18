---- MODULE AssessmentAiq11 ----
EXTENDS Naturals

Phases == {"preview", "approved", "recovered-approved", "declined", "local-done", "recovered-done", "provider-done", "cancelled", "recovered", "boundary"}
VARIABLES phase, planMatches, revisionPinned, localReads, providerReads, providerRequested, consent, fieldsAuthorized, complete, cited, published, providerAvailable, identifiersMinimized, cancelled
vars == <<phase, planMatches, revisionPinned, localReads, providerReads, providerRequested, consent, fieldsAuthorized, complete, cited, published, providerAvailable, identifiersMinimized, cancelled>>

Init ==
  /\ phase = "preview"
  /\ planMatches = TRUE
  /\ revisionPinned = TRUE
  /\ localReads = 0
  /\ providerReads = 0
  /\ providerRequested = FALSE
  /\ consent = FALSE
  /\ fieldsAuthorized = FALSE
  /\ complete = FALSE
  /\ cited = FALSE
  /\ published = FALSE
  /\ providerAvailable = FALSE
  /\ identifiersMinimized = FALSE
  /\ cancelled = FALSE

ApproveLocal ==
  /\ phase \in {"preview", "recovered"}
  /\ planMatches
  /\ revisionPinned
  /\ phase' = IF phase = "recovered" THEN "recovered-approved" ELSE "approved"
  /\ providerRequested' = FALSE
  /\ consent' = FALSE
  /\ fieldsAuthorized' = FALSE
  /\ UNCHANGED <<planMatches, revisionPinned, localReads, providerReads, complete, cited, published, providerAvailable, identifiersMinimized, cancelled>>

ApproveProvider ==
  /\ phase \in {"preview", "recovered"}
  /\ planMatches
  /\ revisionPinned
  /\ phase' = IF phase = "recovered" THEN "recovered-approved" ELSE "approved"
  /\ providerRequested' = TRUE
  /\ consent' = FALSE
  /\ fieldsAuthorized' = FALSE
  /\ UNCHANGED <<planMatches, revisionPinned, localReads, providerReads, complete, cited, published, providerAvailable, identifiersMinimized, cancelled>>

GrantProviderConsent ==
  /\ phase \in {"approved", "recovered-approved"}
  /\ providerRequested
  /\ ~consent
  /\ phase' = phase
  /\ consent' = TRUE
  /\ fieldsAuthorized' = TRUE
  /\ UNCHANGED <<planMatches, revisionPinned, localReads, providerReads, providerRequested, complete, cited, published, providerAvailable, identifiersMinimized, cancelled>>

ChangeProviderAvailability ==
  /\ phase \in {"preview", "approved", "recovered", "recovered-approved"}
  /\ providerAvailable' = ~providerAvailable
  /\ UNCHANGED <<phase, planMatches, revisionPinned, localReads, providerReads, providerRequested, consent, fieldsAuthorized, complete, cited, published, identifiersMinimized, cancelled>>

ReviewAgain ==
  /\ phase \in {"local-done", "provider-done", "recovered-done"}
  /\ phase' = "preview"
  /\ localReads' = 0
  /\ providerReads' = 0
  /\ providerRequested' = FALSE
  /\ consent' = FALSE
  /\ fieldsAuthorized' = FALSE
  /\ complete' = FALSE
  /\ cited' = FALSE
  /\ published' = FALSE
  /\ cancelled' = FALSE
  /\ identifiersMinimized' = FALSE
  /\ UNCHANGED <<planMatches, revisionPinned, providerAvailable>>

Decline ==
  /\ phase = "preview"
  /\ phase' = "declined"
  /\ localReads' = localReads
  /\ providerReads' = providerReads
  /\ UNCHANGED <<planMatches, revisionPinned, providerRequested, consent, fieldsAuthorized, complete, cited, published, providerAvailable, identifiersMinimized, cancelled>>

StartLocal ==
  /\ phase \in {"approved", "recovered-approved"}
  /\ planMatches
  /\ revisionPinned
  /\ localReads = 0
  /\ ~consent
  /\ ~cancelled
  /\ phase' = IF phase = "recovered-approved" THEN "recovered-done" ELSE "local-done"
  /\ localReads' = 1
  /\ complete' = TRUE
  /\ cited' = TRUE
  /\ published' = TRUE
  /\ UNCHANGED <<planMatches, revisionPinned, providerReads, providerRequested, consent, fieldsAuthorized, providerAvailable, identifiersMinimized, cancelled>>

RequestProvider ==
  /\ phase \in {"approved", "recovered-approved"}
  /\ planMatches
  /\ revisionPinned
  /\ providerRequested
  /\ consent
  /\ fieldsAuthorized
  /\ providerAvailable
  /\ localReads = 0
  /\ ~cancelled
  /\ phase' = IF phase = "recovered-approved" THEN "recovered-done" ELSE "provider-done"
  /\ localReads' = 1
  /\ providerReads' = 1
  /\ identifiersMinimized' = TRUE
  /\ complete' = TRUE
  /\ cited' = TRUE
  /\ published' = TRUE
  /\ UNCHANGED <<planMatches, revisionPinned, providerRequested, consent, fieldsAuthorized, providerAvailable, cancelled>>

ProviderOffline ==
  /\ phase \in {"approved", "recovered-approved"}
  /\ planMatches
  /\ revisionPinned
  /\ providerRequested
  /\ consent
  /\ ~providerAvailable
  /\ localReads = 0
  /\ ~cancelled
  /\ phase' = IF phase = "recovered-approved" THEN "recovered-done" ELSE "local-done"
  /\ localReads' = 1
  /\ providerReads' = providerReads
  /\ complete' = TRUE
  /\ cited' = TRUE
  /\ published' = TRUE
  /\ UNCHANGED <<planMatches, revisionPinned, providerRequested, consent, fieldsAuthorized, providerAvailable, identifiersMinimized, cancelled>>

CancelBeforeRead ==
  /\ phase \in {"preview", "approved", "recovered-approved"}
  /\ phase' = "cancelled"
  /\ localReads' = localReads
  /\ providerReads' = providerReads
  /\ complete' = FALSE
  /\ cited' = FALSE
  /\ published' = FALSE
  /\ cancelled' = TRUE
  /\ UNCHANGED <<planMatches, revisionPinned, providerRequested, consent, fieldsAuthorized, providerAvailable, identifiersMinimized>>

Recover ==
  /\ phase \in {"declined", "cancelled"}
  /\ phase' = "recovered"
  /\ planMatches' = TRUE
  /\ revisionPinned' = TRUE
  /\ localReads' = 0
  /\ providerReads' = 0
  /\ providerRequested' = FALSE
  /\ consent' = FALSE
  /\ fieldsAuthorized' = FALSE
  /\ complete' = FALSE
  /\ cited' = FALSE
  /\ published' = FALSE
  /\ cancelled' = FALSE
  /\ identifiersMinimized' = FALSE
  /\ UNCHANGED providerAvailable

Boundary ==
  /\ phase = "preview"
  /\ phase' = "boundary"
  /\ planMatches' = FALSE
  /\ revisionPinned' = FALSE
  /\ localReads' = localReads
  /\ providerReads' = providerReads
  /\ UNCHANGED <<consent, fieldsAuthorized, providerRequested, complete, cited, published, providerAvailable, identifiersMinimized, cancelled>>

Terminal ==
  /\ phase \in {"declined", "local-done", "recovered-done", "provider-done", "cancelled", "recovered", "boundary"}
  /\ UNCHANGED vars

Next == ApproveLocal \/ ApproveProvider \/ GrantProviderConsent \/ ChangeProviderAvailability \/ ReviewAgain \/ Decline \/ StartLocal \/ RequestProvider \/ ProviderOffline \/ CancelBeforeRead \/ Recover \/ Boundary \/ Terminal
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ planMatches \in BOOLEAN
  /\ revisionPinned \in BOOLEAN
  /\ localReads \in 0..1
  /\ providerReads \in 0..1
  /\ providerRequested \in BOOLEAN
  /\ consent \in BOOLEAN
  /\ fieldsAuthorized \in BOOLEAN
  /\ complete \in BOOLEAN
  /\ cited \in BOOLEAN
  /\ published \in BOOLEAN
  /\ providerAvailable \in BOOLEAN
  /\ identifiersMinimized \in BOOLEAN
  /\ cancelled \in BOOLEAN

NoReadBeforeApproval == (localReads > 0 \/ providerReads > 0) => phase \in {"local-done", "recovered-done", "provider-done"}
ProviderConsentRequiresProviderRequest == consent => providerRequested
FieldsRequireProviderConsent == fieldsAuthorized => providerRequested /\ consent
DeclinedHasNoEffects == phase = "declined" => localReads = 0 /\ providerReads = 0 /\ ~published
ProviderRequiresConsent == providerReads = 1 => consent /\ providerAvailable /\ localReads = 1 /\ cited /\ complete
ProviderIdentifierMinimized == providerReads = 1 => identifiersMinimized /\ planMatches /\ revisionPinned
ProviderFieldsRequireConsent == providerReads = 1 => providerRequested /\ consent /\ fieldsAuthorized
PublishedEvidenceIsComplete == published => complete /\ cited /\ revisionPinned
CancelledHasNoPublication == cancelled => ~published /\ ~cited
LocalRecoveryRemainsAvailable == (phase \in {"local-done", "recovered-done"} /\ ~providerAvailable) => complete /\ cited /\ localReads = 1

ReachedApprovedLocal == phase = "local-done" /\ localReads = 1 /\ providerReads = 0 /\ complete /\ cited /\ published /\ revisionPinned
ReachedDecline == phase = "declined" /\ localReads = 0 /\ providerReads = 0 /\ ~published
ReachedCancelledBeforeRead == phase = "cancelled" /\ localReads = 0 /\ providerReads = 0 /\ cancelled /\ ~published /\ ~cited
ReachedProviderOffline == phase = "local-done" /\ localReads = 1 /\ providerReads = 0 /\ cited /\ consent /\ ~providerAvailable /\ published /\ complete
ReachedLocalNoConsent == phase = "local-done" /\ localReads = 1 /\ providerReads = 0 /\ providerRequested /\ ~consent /\ published /\ cited /\ complete
ReachedRecovery == phase = "recovered-done" /\ planMatches /\ revisionPinned /\ localReads = 1 /\ providerReads = 0 /\ complete /\ cited /\ published /\ ~cancelled
ReachedRecoveryWithConsent == phase = "recovered-done" /\ planMatches /\ revisionPinned /\ localReads = 1 /\ providerReads = 1 /\ consent /\ identifiersMinimized /\ complete /\ cited /\ published /\ ~cancelled
ReachedBoundary == phase = "boundary" /\ ~planMatches /\ ~revisionPinned /\ localReads = 0
NotReachedHappy == ~ReachedApprovedLocal
NotReachedAdverse == ~ReachedDecline
NotReachedProviderOffline == ~ReachedProviderOffline
NotReachedLocalNoConsent == ~ReachedLocalNoConsent
NotReachedRecovery == ~ReachedRecovery
NotReachedRecoveryWithConsent == ~ReachedRecoveryWithConsent
NotReachedCancelled == ~ReachedCancelledBeforeRead
NotReachedBoundary == ~ReachedBoundary
ProviderDeniedHasLocalCompletion == ReachedLocalNoConsent => published /\ localReads = 1 /\ providerReads = 0
====
