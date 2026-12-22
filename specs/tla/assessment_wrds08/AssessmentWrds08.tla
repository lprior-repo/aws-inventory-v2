---- MODULE AssessmentWrds08 ----
EXTENDS Naturals, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "adverse", "boundary", "recovery", "dependency", "active"}
Phases == {"idle", "assessed"}
Outcomes == {"unknown", "not-eligible", "priced", "below"}

VARIABLES phase, publication, outcome, evidence, prior
vars == <<phase, publication, outcome, evidence, prior>>

Init ==
  /\ Scenario \in Scenarios
  /\ phase = "idle"
  /\ publication = FALSE
  /\ outcome = "unknown"
  /\ prior = "unknown"
  /\ evidence = [
      kind |-> TRUE,
      deployed |-> TRUE,
      available |-> TRUE,
      tempCloneMarker |-> TRUE,
      sourcedExpiry |-> TRUE,
      expiryCoverage |-> TRUE,
      oldExpiry |-> TRUE,
      interval |-> TRUE,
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
      active |-> FALSE,
      atThreshold |-> (Scenario # "boundary")]

Begin ==
  /\ phase = "assessed"
  /\ Scenario = "boundary"
  /\ outcome = "below"
  /\ phase' = "idle"
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ evidence' = [evidence EXCEPT !.atThreshold = TRUE]
  /\ UNCHANGED prior

RecoveryRejectInvalidQuote ==
  /\ phase = "assessed"
  /\ Scenario = "recovery"
  /\ outcome = "priced"
  /\ phase' = "idle"
  /\ prior' = outcome
  /\ evidence' = [evidence EXCEPT !.quoteBound = FALSE,
      !.exactOffer = FALSE, !.indexedRate = FALSE, !.currencyUsd = FALSE,
      !.unitGbMonth = FALSE, !.datedSource = FALSE, !.exactSkuScope = FALSE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE

RestoreValidQuote ==
  /\ phase = "assessed"
  /\ Scenario = "recovery"
  /\ prior = "priced"
  /\ outcome = "unknown"
  /\ ~evidence.quoteBound
  /\ phase' = "idle"
  /\ evidence' = [evidence EXCEPT !.quoteBound = TRUE,
      !.exactOffer = TRUE, !.indexedRate = TRUE, !.currencyUsd = TRUE,
      !.unitGbMonth = TRUE, !.datedSource = TRUE, !.exactSkuScope = TRUE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ UNCHANGED prior

RevokeDependencyScope ==
  /\ phase = "assessed"
  /\ Scenario = "adverse"
  /\ outcome = "priced"
  /\ phase' = "idle"
  /\ prior' = outcome
  /\ evidence' = [evidence EXCEPT !.scope = FALSE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE

RestoreDependencyScope ==
  /\ phase = "assessed"
  /\ Scenario = "adverse"
  /\ prior = "priced"
  /\ outcome = "unknown"
  /\ ~evidence.scope
  /\ phase' = "idle"
  /\ evidence' = [evidence EXCEPT !.scope = TRUE]
  /\ outcome' = "unknown"
  /\ publication' = FALSE
  /\ UNCHANGED prior

ActivateExpiredCloneCounterexample ==
  /\ phase = "idle"
  /\ Scenario = "active"
  /\ ~evidence.active
  /\ evidence' = [evidence EXCEPT !.active = TRUE]
  /\ UNCHANGED <<phase, publication, outcome, prior>>

Assess ==
  /\ phase = "idle"
  /\ (Scenario # "active" \/ evidence.active)
  /\ LET e == evidence
     IN /\ evidence' = e
        /\ outcome' =
            IF ~e.kind THEN "not-eligible"
            ELSE IF ~e.deployed \/ ~e.available \/ ~e.tempCloneMarker \/ ~e.sourcedExpiry \/ ~e.expiryCoverage \/ ~e.interval
                     \/ ~e.scope \/ ~e.resourceBound \/ ~e.regionBound \/ ~e.scopeBound
                     \/ ~e.unitBound \/ ~e.currencyBound \/ ~e.sourceDateValid \/ ~e.effectiveDateValid
                     \/ ~e.exactOffer \/ ~e.indexedRate \/ ~e.currencyUsd \/ ~e.unitGbMonth
                     \/ ~e.datedSource \/ ~e.exactSkuScope
                     \/ ~e.quantity \/ ~e.price \/ ~e.quoteBound
              THEN "unknown"
            ELSE IF e.active \/ ~e.noDependencies \/ ~e.oldExpiry
              THEN "not-eligible"
            ELSE IF e.atThreshold THEN "priced" ELSE "below"
        /\ publication' = (outcome' = "priced")
  /\ phase' = "assessed"
  /\ UNCHANGED prior

Next == Assess \/ Begin \/ RevokeDependencyScope \/ RestoreDependencyScope \/ RecoveryRejectInvalidQuote \/ RestoreValidQuote \/ ActivateExpiredCloneCounterexample \/ (phase = "assessed" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ phase \in Phases
  /\ publication \in BOOLEAN
  /\ outcome \in Outcomes
  /\ prior \in Outcomes
  /\ evidence \in [kind: BOOLEAN, deployed: BOOLEAN, available: BOOLEAN,
      tempCloneMarker: BOOLEAN, sourcedExpiry: BOOLEAN, expiryCoverage: BOOLEAN, oldExpiry: BOOLEAN, interval: BOOLEAN,
      scope: BOOLEAN, resourceBound: BOOLEAN, regionBound: BOOLEAN, scopeBound: BOOLEAN,
      unitBound: BOOLEAN, currencyBound: BOOLEAN, sourceDateValid: BOOLEAN,
      effectiveDateValid: BOOLEAN, noDependencies: BOOLEAN, quantity: BOOLEAN,
      price: BOOLEAN, quoteBound: BOOLEAN, exactOffer: BOOLEAN, indexedRate: BOOLEAN,
      currencyUsd: BOOLEAN, unitGbMonth: BOOLEAN, datedSource: BOOLEAN, exactSkuScope: BOOLEAN,
      active: BOOLEAN, atThreshold: BOOLEAN]

NoUnknownPublication == outcome = "priced" <=> publication
DependencyBlocksPublication == Scenario = "dependency" /\ phase = "assessed" => outcome = "not-eligible" /\ ~publication
ActiveCloneBlocksPublication == Scenario = "active" /\ evidence.active /\ phase = "assessed" => outcome = "not-eligible" /\ ~publication
ActiveCounterexampleReached == Scenario = "active" /\ phase = "assessed" /\ evidence.active /\ outcome = "not-eligible" /\ ~publication
NotReachedActiveCounterexample == ~ActiveCounterexampleReached
RequiredEvidenceForSuccess == publication =>
  /\ evidence.resourceBound /\ evidence.regionBound /\ evidence.scopeBound
  /\ evidence.unitBound /\ evidence.currencyBound /\ evidence.sourceDateValid /\ evidence.effectiveDateValid
  /\ evidence.kind /\ evidence.deployed     /\ evidence.available /\ evidence.tempCloneMarker /\ evidence.sourcedExpiry /\ evidence.expiryCoverage /\ evidence.oldExpiry /\ evidence.interval
  /\ evidence.scope   /\ evidence.noDependencies /\ evidence.quantity /\ evidence.price /\ evidence.quoteBound
  /\ evidence.exactOffer /\ evidence.indexedRate /\ evidence.currencyUsd /\ evidence.unitGbMonth
  /\ evidence.datedSource /\ evidence.exactSkuScope
  /\ ~evidence.active /\ evidence.atThreshold
RecoveryClearsPriorSuccess == phase = "assessed" /\ outcome = "unknown" => ~publication
BoundaryBelowUnpriced == Scenario = "boundary" /\ outcome = "below" => ~publication
BoundaryBelowThreshold == Scenario = "boundary" /\ phase = "assessed" /\ outcome = "below" /\ ~publication
BoundaryAtThreshold == Scenario = "boundary" /\ phase = "assessed" /\ outcome = "priced" /\ evidence.atThreshold /\ publication
HappyReached == phase = "assessed" /\ outcome = "priced" /\ publication
AdverseAfterPriorSuccess == Scenario = "adverse" /\ phase = "assessed" /\ prior = "priced" /\ outcome = "unknown" /\ ~publication
AdverseRecovered == Scenario = "adverse" /\ phase = "assessed" /\ prior = "priced" /\ outcome = "priced" /\ publication
QuoteRecovery == Scenario = "recovery" /\ phase = "assessed" /\ prior = "priced" /\ outcome = "priced" /\ evidence.quoteBound /\ publication
QuoteRejectedAfterPriorSuccess == Scenario = "recovery" /\ phase = "assessed" /\ prior = "priced" /\ outcome = "unknown" /\ ~evidence.quoteBound /\ ~publication
IndexedOfferContractRequired == publication =>
  /\ evidence.exactOffer /\ evidence.indexedRate /\ evidence.datedSource
  /\ evidence.currencyUsd /\ evidence.unitGbMonth /\ evidence.exactSkuScope
NotReachedQuoteRecovery == ~QuoteRecovery
NotReachedQuoteRejectedAfterPriorSuccess == ~QuoteRejectedAfterPriorSuccess
BoundaryReached == phase = "assessed" /\ outcome = "priced" /\ publication
NotReachedHappy == ~HappyReached
NotReachedAdverseAfterSuccess == ~AdverseAfterPriorSuccess
NotReachedAdverseRecovery == ~AdverseRecovered
NotReachedBoundary == ~BoundaryReached
NotReachedBoundaryBelow == ~BoundaryBelowThreshold
====