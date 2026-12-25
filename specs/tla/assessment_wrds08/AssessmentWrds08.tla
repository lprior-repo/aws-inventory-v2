---- MODULE AssessmentWrds08 ----
EXTENDS Naturals, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "adverse", "recovery", "dependency", "active", "protected", "retained", "interval-adverse", "owner-adverse", "tomorrow", "owner-unknown", "boundary", "boundary-below", "lookback", "instance-quote"}
Phases == {"idle", "assessed"}
Outcomes == {"unknown", "not-eligible", "finding-unpriced"}
Guidances == {"unknown", "blocked-protection", "blocked-retention", "review-cleanup"}

VARIABLES phase, publication, outcome, evidence, prior, protection, retained, guidance
vars == <<phase, publication, outcome, evidence, prior, protection, retained, guidance>>

Init ==
  /\ Scenario \in Scenarios
  /\ phase = "idle"
  /\ publication = FALSE
  /\ outcome = "unknown"
  /\ prior = "unknown"
  /\ protection = (Scenario = "protected")
  /\ retained = (Scenario = "retained")
  /\ guidance = "unknown"
  /\ evidence = [
      kind |-> TRUE,
      available |-> TRUE,
      tempCloneMarker |-> TRUE,
      ownerKnown |-> (Scenario # "owner-unknown"),
      ownerConfirmed |-> TRUE,
      sourcedExpiry |-> TRUE,
      expiryCoverage |-> TRUE,
      atExpiryThreshold |-> (Scenario = "boundary"),
      oldExpiry |-> (Scenario # "tomorrow" /\ Scenario # "boundary-below" /\ Scenario # "boundary"),
      interval |-> TRUE,
      sufficientLookback |-> (Scenario # "lookback"),
      scope |-> TRUE,
      resourceBound |-> TRUE,
      regionBound |-> TRUE,
      scopeBound |-> TRUE,
      unitBound |-> TRUE,
      currencyBound |-> TRUE,
      sourceDateValid |-> TRUE,
      effectiveDateValid |-> TRUE,
      noDependencies |-> (Scenario # "dependency"),
      quantity |-> TRUE,
      price |-> TRUE,
      quoteBound |-> TRUE,
      exactOffer |-> TRUE,
      indexedRate |-> TRUE,
      currencyUsd |-> TRUE,
      unitGbMonth |-> TRUE,
      datedSource |-> TRUE,
      exactSkuScope |-> TRUE,
      instanceQuote |-> FALSE,
      active |-> FALSE]

RecoveryRejectInvalidQuote ==
  /\ phase = "assessed"
  /\ Scenario = "recovery"
  /\ outcome = "finding-unpriced"
  /\ phase' = "idle"
  /\ prior' = outcome
  /\ evidence' = [evidence EXCEPT !.quoteBound = FALSE,
      !.exactOffer = FALSE, !.indexedRate = FALSE, !.currencyUsd = FALSE,
      !.unitGbMonth = FALSE, !.datedSource = FALSE, !.exactSkuScope = FALSE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ guidance' = "unknown"
  /\ UNCHANGED <<protection, retained>>

RestoreValidQuote ==
  /\ phase = "assessed"
  /\ Scenario = "recovery"
  /\ prior = "finding-unpriced"
  /\ outcome = "unknown"
  /\ ~evidence.quoteBound
  /\ phase' = "idle"
  /\ evidence' = [evidence EXCEPT !.quoteBound = TRUE,
      !.exactOffer = TRUE, !.indexedRate = TRUE, !.currencyUsd = TRUE,
      !.unitGbMonth = TRUE, !.datedSource = TRUE, !.exactSkuScope = TRUE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ guidance' = "unknown"
  /\ UNCHANGED <<prior, protection, retained>>

RevokeDependencyScope ==
  /\ phase = "assessed"
  /\ Scenario = "adverse"
  /\ outcome = "finding-unpriced"
  /\ phase' = "idle"
  /\ prior' = outcome
  /\ evidence' = [evidence EXCEPT !.scope = FALSE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ guidance' = "unknown"
  /\ UNCHANGED <<protection, retained>>

RestoreDependencyScope ==
  /\ phase = "assessed"
  /\ Scenario = "adverse"
  /\ prior = "finding-unpriced"
  /\ outcome = "unknown"
  /\ ~evidence.scope
  /\ phase' = "idle"
  /\ evidence' = [evidence EXCEPT !.scope = TRUE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ guidance' = "unknown"
  /\ UNCHANGED <<prior, protection, retained>>

RevokeObservationInterval ==
  /\ phase = "assessed"
  /\ Scenario = "interval-adverse"
  /\ outcome = "finding-unpriced"
  /\ phase' = "idle"
  /\ prior' = outcome
  /\ evidence' = [evidence EXCEPT !.interval = FALSE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ guidance' = "unknown"
  /\ UNCHANGED <<protection, retained>>

RestoreObservationInterval ==
  /\ phase = "assessed"
  /\ Scenario = "interval-adverse"
  /\ prior = "finding-unpriced"
  /\ outcome = "unknown"
  /\ ~evidence.interval
  /\ phase' = "idle"
  /\ evidence' = [evidence EXCEPT !.interval = TRUE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ guidance' = "unknown"
  /\ UNCHANGED <<prior, protection, retained>>

RevokeOwnerConfirmation ==
  /\ phase = "assessed"
  /\ Scenario = "owner-adverse"
  /\ outcome = "finding-unpriced"
  /\ phase' = "idle"
  /\ prior' = outcome
  /\ evidence' = [evidence EXCEPT !.ownerKnown = TRUE,
      !.ownerConfirmed = FALSE]
  /\ outcome' = "not-eligible"
  /\ publication' = FALSE
  /\ guidance' = "unknown"
  /\ UNCHANGED <<protection, retained>>

RestoreOwnerConfirmation ==
  /\ phase = "assessed"
  /\ Scenario = "owner-adverse"
  /\ prior = "finding-unpriced"
  /\ outcome = "not-eligible"
  /\ ~evidence.ownerConfirmed
  /\ phase' = "idle"
  /\ evidence' = [evidence EXCEPT !.ownerKnown = TRUE,
      !.ownerConfirmed = TRUE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ guidance' = "unknown"
  /\ UNCHANGED <<prior, protection, retained>>

ActivateExpiredCloneCounterexample ==
  /\ phase = "idle"
  /\ Scenario = "active"
  /\ ~evidence.active
  /\ evidence' = [evidence EXCEPT !.active = TRUE]
  /\ UNCHANGED <<phase, publication, outcome, prior, protection, retained, guidance>>

Assess ==
  /\ phase = "idle"
  /\ (Scenario # "active" \/ evidence.active)
  /\ LET e == evidence
     IN /\ evidence' = e
        /\ outcome' =
            IF ~e.kind THEN "not-eligible"
            ELSE IF ~e.available \/ ~e.tempCloneMarker \/ ~e.ownerKnown \/ ~e.sourcedExpiry \/ ~e.expiryCoverage \/ ~e.interval
                     \/ ~e.scope \/ ~e.sufficientLookback \/ ~e.resourceBound \/ ~e.regionBound \/ ~e.scopeBound
                     \/ ~e.unitBound \/ ~e.currencyBound \/ ~e.sourceDateValid \/ ~e.effectiveDateValid
                     \/ ~e.exactOffer \/ ~e.indexedRate \/ ~e.currencyUsd \/ ~e.unitGbMonth
                     \/ ~e.datedSource \/ ~e.exactSkuScope
                     \/ ~e.quantity \/ ~e.price \/ ~e.quoteBound
              THEN "unknown"
            ELSE IF e.instanceQuote THEN "not-eligible"
            ELSE IF ~e.ownerConfirmed THEN "not-eligible"
            ELSE IF e.active \/ ~e.noDependencies \/ ~(e.oldExpiry \/ e.atExpiryThreshold)
              THEN "not-eligible"
            ELSE "finding-unpriced"
        /\ publication' = (outcome' = "finding-unpriced")
        /\ guidance' =
            IF outcome' # "finding-unpriced" THEN "unknown"
            ELSE IF protection THEN "blocked-protection"
            ELSE IF retained THEN "blocked-retention"
            ELSE "review-cleanup"
  /\ phase' = "assessed"
  /\ UNCHANGED <<prior, protection, retained>>

ObserveInstanceQuote ==
  /\ phase = "assessed"
  /\ Scenario = "instance-quote"
  /\ ~evidence.instanceQuote
  /\ phase' = "idle"
  /\ prior' = outcome
  /\ evidence' = [evidence EXCEPT !.instanceQuote = TRUE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ guidance' = "unknown"
  /\ UNCHANGED <<protection, retained>>

Next == Assess \/ RevokeDependencyScope \/ RestoreDependencyScope \/ RecoveryRejectInvalidQuote \/ RestoreValidQuote \/ ActivateExpiredCloneCounterexample \/ RevokeObservationInterval \/ RestoreObservationInterval \/ RevokeOwnerConfirmation \/ RestoreOwnerConfirmation \/ ObserveInstanceQuote \/ (phase = "assessed" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ publication \in BOOLEAN
  /\ outcome \in Outcomes
  /\ prior \in Outcomes
  /\ protection \in BOOLEAN
  /\ retained \in BOOLEAN
  /\ guidance \in Guidances
  /\ evidence \in [kind: BOOLEAN, available: BOOLEAN, tempCloneMarker: BOOLEAN,
      ownerKnown: BOOLEAN, ownerConfirmed: BOOLEAN, sourcedExpiry: BOOLEAN, expiryCoverage: BOOLEAN, atExpiryThreshold: BOOLEAN, oldExpiry: BOOLEAN, interval: BOOLEAN,
      sufficientLookback: BOOLEAN, scope: BOOLEAN, resourceBound: BOOLEAN, regionBound: BOOLEAN, scopeBound: BOOLEAN,
      unitBound: BOOLEAN, currencyBound: BOOLEAN, sourceDateValid: BOOLEAN,
      effectiveDateValid: BOOLEAN, noDependencies: BOOLEAN, quantity: BOOLEAN,
      price: BOOLEAN, quoteBound: BOOLEAN, exactOffer: BOOLEAN, indexedRate: BOOLEAN,
      currencyUsd: BOOLEAN, unitGbMonth: BOOLEAN, datedSource: BOOLEAN, exactSkuScope: BOOLEAN,
      instanceQuote: BOOLEAN, active: BOOLEAN]

NoUnknownPublication == outcome = "finding-unpriced" <=> publication
NoSavingsWithoutInstanceQuote == publication => ~evidence.instanceQuote
GuidanceUnknownWhenUnpublished == ~publication => guidance = "unknown"
DependencyBlocksPublication == Scenario = "dependency" /\ phase = "assessed" => outcome = "not-eligible" /\ ~publication
NotReachedDependency == ~(Scenario = "dependency" /\ phase = "assessed" /\ outcome = "not-eligible" /\ ~publication)
ActiveCloneBlocksPublication == Scenario = "active" /\ evidence.active /\ phase = "assessed" => outcome = "not-eligible" /\ ~publication
OwnerConfirmationBlocksPublication == Scenario = "owner-adverse" /\ phase = "assessed" /\ ~evidence.ownerConfirmed => outcome = "not-eligible" /\ ~publication
OwnerConfirmationUnknown == Scenario = "owner-unknown" /\ phase = "assessed" /\ ~evidence.ownerKnown => outcome = "unknown" /\ ~publication
NotReachedOwnerUnknown == ~(Scenario = "owner-unknown" /\ phase = "assessed" /\ ~evidence.ownerKnown /\ outcome = "unknown" /\ ~publication)
ActiveCounterexampleReached == Scenario = "active" /\ phase = "assessed" /\ evidence.active /\ outcome = "not-eligible" /\ ~publication
NotReachedActiveCounterexample == ~ActiveCounterexampleReached
RequiredEvidenceForSuccess == publication =>
  /\ evidence.resourceBound /\ evidence.regionBound /\ evidence.scopeBound
  /\ evidence.unitBound /\ evidence.currencyBound /\ evidence.sourceDateValid /\ evidence.effectiveDateValid
  /\ evidence.kind /\ evidence.available /\ evidence.tempCloneMarker /\ evidence.ownerKnown /\ evidence.ownerConfirmed /\ evidence.sourcedExpiry /\ evidence.expiryCoverage /\ (evidence.oldExpiry \/ evidence.atExpiryThreshold) /\ evidence.interval
  /\ evidence.scope /\ evidence.sufficientLookback /\ evidence.noDependencies /\ evidence.quantity /\ evidence.price /\ evidence.quoteBound
  /\ evidence.exactOffer /\ evidence.indexedRate /\ evidence.currencyUsd /\ evidence.unitGbMonth
  /\ evidence.datedSource /\ evidence.exactSkuScope
  /\ ~evidence.active
RecoveryClearsPriorSuccess == phase = "assessed" /\ outcome = "unknown" => ~publication
HappyReached == phase = "assessed" /\ outcome = "finding-unpriced" /\ publication
AdverseAfterPriorSuccess == Scenario = "adverse" /\ phase = "assessed" /\ prior = "finding-unpriced" /\ outcome = "unknown" /\ ~publication
AdverseRecovered == Scenario = "adverse" /\ phase = "assessed" /\ prior = "finding-unpriced" /\ outcome = "finding-unpriced" /\ publication
QuoteRecovery == Scenario = "recovery" /\ phase = "assessed" /\ prior = "finding-unpriced" /\ outcome = "finding-unpriced" /\ evidence.quoteBound /\ publication
QuoteRejectedAfterPriorSuccess == Scenario = "recovery" /\ phase = "assessed" /\ prior = "finding-unpriced" /\ outcome = "unknown" /\ ~evidence.quoteBound /\ ~publication
IndexedOfferContractRequired == publication =>
  /\ evidence.exactOffer /\ evidence.indexedRate /\ evidence.datedSource
  /\ evidence.currencyUsd /\ evidence.unitGbMonth /\ evidence.exactSkuScope
  /\ ~evidence.instanceQuote
NotReachedQuoteRecovery == ~QuoteRecovery
NotReachedQuoteRejectedAfterPriorSuccess == ~QuoteRejectedAfterPriorSuccess
NotReachedHappy == ~HappyReached
TomorrowExpiryRejected == Scenario = "tomorrow" /\ phase = "assessed" => outcome = "not-eligible" /\ ~publication
BoundaryAccepted == Scenario = "boundary" /\ phase = "assessed" => outcome = "finding-unpriced" /\ publication
BoundaryBelowRejected == Scenario = "boundary-below" /\ phase = "assessed" => outcome = "not-eligible" /\ ~publication
LookbackIsShort == Scenario = "lookback" => ~evidence.sufficientLookback
NotReachedBoundaryAccepted == ~(Scenario = "boundary" /\ phase = "assessed" /\ outcome = "finding-unpriced" /\ publication)
InsufficientLookbackBlocksPublication == Scenario = "lookback" /\ phase = "assessed" => outcome = "unknown" /\ ~publication
LookbackIsRequiredForPublication == Scenario = "lookback" => ~publication
NotReachedInsufficientLookback == ~(Scenario = "lookback" /\ phase = "assessed" /\ outcome = "unknown" /\ ~publication)
InsufficientLookbackIsUnknown == Scenario = "lookback" /\ phase = "assessed" => outcome = "unknown" /\ ~publication
NotReachedBoundaryBelow == ~(Scenario = "boundary-below" /\ phase = "assessed" /\ outcome = "not-eligible" /\ ~publication)
NotReachedTomorrowExpiryRejected == ~(Scenario = "tomorrow" /\ phase = "assessed" /\ outcome = "not-eligible" /\ ~publication)
NotReachedAdverseAfterSuccess == ~AdverseAfterPriorSuccess
NotReachedAdverseRecovery == ~AdverseRecovered
NotReachedProtectedGuidance == ~(Scenario = "protected" /\ phase = "assessed" /\ outcome = "finding-unpriced" /\ guidance = "blocked-protection" /\ publication)
NotReachedRetainedGuidance == ~(Scenario = "retained" /\ phase = "assessed" /\ outcome = "finding-unpriced" /\ guidance = "blocked-retention" /\ publication)
NotReachedIntervalAdverseAfterSuccess == ~(Scenario = "interval-adverse" /\ phase = "assessed" /\ prior = "finding-unpriced" /\ outcome = "unknown" /\ ~publication)
NotReachedIntervalRecovered == ~(Scenario = "interval-adverse" /\ phase = "assessed" /\ prior = "finding-unpriced" /\ outcome = "finding-unpriced" /\ publication)
NotReachedOwnerAdverseAfterSuccess == ~(Scenario = "owner-adverse" /\ phase = "assessed" /\ prior = "finding-unpriced" /\ outcome = "not-eligible" /\ ~publication)
OwnerConfirmationRecovered == Scenario = "owner-adverse" /\ phase = "assessed" /\ prior = "finding-unpriced" /\ outcome = "finding-unpriced" /\ evidence.ownerKnown /\ evidence.ownerConfirmed /\ publication
NotReachedOwnerRecovered == ~OwnerConfirmationRecovered
GuidanceMatchesFacts == phase = "assessed" /\ outcome = "finding-unpriced" =>
  /\ (guidance = "blocked-protection" <=> protection)
  /\ (guidance = "blocked-retention" <=> (~protection /\ retained))
  /\ (guidance = "review-cleanup" <=> (~protection /\ ~retained))
GuidanceNeverCleanupWhenBlocked == (protection \/ retained) => guidance # "review-cleanup"
BoundaryAtThresholdReached == Scenario = "boundary" /\ phase = "assessed" /\ outcome = "finding-unpriced" /\ publication
BoundaryBelowThresholdReached == Scenario = "boundary-below" /\ phase = "assessed" /\ outcome = "not-eligible" /\ ~publication
NotReachedInstanceQuoteNotPublished == ~(Scenario = "instance-quote" /\ phase = "assessed" /\ evidence.instanceQuote /\ outcome = "not-eligible" /\ ~publication)
====
