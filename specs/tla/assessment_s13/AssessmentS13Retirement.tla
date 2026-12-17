---- MODULE AssessmentS13Retirement ----
EXTENDS AssessmentS13

VARIABLES scenario, misses

retirementVars == <<vars, scenario, misses>>

MissKinds == {"resource", "member"}
Scenarios == [seedCursor : {0, PreseededToken}, ending : {"page", "finish", "partial"},
              checkpointAt : {"open", "settled"}, sharedAuthority : BOOLEAN]

AuthorityKey(scope) == IF scenario.sharedAuthority THEN "root" ELSE scope
SeedHasCompletePrefix(seedCursor) == seedCursor = 0
CompletedScope(scope) == IF scope = "root" THEN outcome = "complete" ELSE childWork = "complete"
CompletePrefix(scope) == IF scope = "root" THEN prefixAuthority ELSE SeedHasCompletePrefix(ChildStart)
AuthorityContributors(key) ==
    {scope \in Scopes : ScopeGeneration(scope) > 0 /\ AuthorityKey(scope) = key}
RetirementEligible(key) ==
    LET contributors == AuthorityContributors(key)
    IN /\ contributors # {}
       /\ \A scope \in contributors : CompletedScope(scope) /\ CompletePrefix(scope)

RetirementInit ==
    /\ scenario \in Scenarios
    /\ QueueInit({scenario.seedCursor})
    /\ misses \in [MissKinds -> 0..1]

RetirementTypeOK ==
    /\ scenario \in Scenarios
    /\ misses \in [MissKinds -> 0..2]

SettleRoot ==
    IF ~MatchingRequest("root") THEN OfferCurrent("root")
    ELSE CASE scenario.ending = "page" -> SubmitDone /\ rows' = 0
           [] scenario.ending = "finish" -> FinishRoot
           [] OTHER -> SettlePartial

CollectPrefix ==
    IF generation = 0 THEN Claim
    ELSE IF digestHistory = {}
         THEN IF ~MatchingRequest("root") THEN OfferCurrent("root")
              ELSE /\ SubmitPage
                   /\ nextToken' = EmptyToken
                   /\ Child' = AdmittedChild("pending")
         ELSE IF childWork = "pending"
              THEN IF childGeneration = 0 THEN ClaimChild
                   ELSE IF ~MatchingRequest("child") THEN OfferCurrent("child")
                   ELSE FinishChild
              ELSE Claim

BeforeCheckpoint ==
    IF generation < 2 THEN CollectPrefix /\ UNCHANGED RestoreVars
    ELSE IF scenario.checkpointAt = "open" \/ outcome # "open" THEN CaptureCheckpoint
    ELSE SettleRoot /\ UNCHANGED RestoreVars

AfterRestore ==
    /\ UNCHANGED RestoreVars
    /\ IF outcome = "open" THEN SettleRoot
       ELSE IF stage = "open" THEN Freeze
       ELSE RefusePartial

PublishAndApplyMisses ==
    /\ UNCHANGED RestoreVars
    /\ Publish
    /\ misses' = IF RetirementEligible("root")
                 THEN [kind \in MissKinds |-> IF misses[kind] < 2 THEN misses[kind] + 1
                                             ELSE misses[kind]]
                 ELSE misses

RetirementNext ==
    /\ UNCHANGED scenario
    /\ IF stage = "frozen" /\ publication = "none" /\ CompleteSweep
       THEN PublishAndApplyMisses
       ELSE /\ UNCHANGED misses
            /\ IF checkpointContent = NoCheckpoint THEN BeforeCheckpoint
               ELSE IF restoreStatus = "unvalidated"
                    THEN IF FreshQueue THEN RestoreAccept ELSE RestartQueue
                    ELSE IF publication # "none" THEN UNCHANGED vars ELSE AfterRestore

RetirementSpec ==
    /\ RetirementInit
    /\ [][RetirementNext]_retirementVars
    /\ WF_retirementVars(RetirementNext)

RetirementProgress ==
    <>(publication = (IF scenario.ending = "partial" THEN "withheld" ELSE "published"))

SharedIncompletePrefixProgress ==
    (scenario.sharedAuthority /\ scenario.seedCursor = 0 /\ scenario.ending # "partial") =>
        <>(restoreStatus = "accepted" /\ publication = "published"
           /\ RootRetirementEligible /\ childWork = "complete" /\ childToken = ChildStart
           /\ AuthorityContributors("root") = Scopes /\ ~RetirementEligible("root"))

RecoveredPrefixSafety ==
    /\ (generation > 0 => prefixAuthority = SeedHasCompletePrefix(scenario.seedCursor))
    /\ (checkpointManifest # NoCheckpoint =>
         /\ checkpointManifest.stagedRows = RowsPerPage
         /\ checkpointManifest.digestHistory # {}
         /\ (checkpointManifest.outcome = "open" <=> scenario.checkpointAt = "open"))
    /\ (restoreStatus = "accepted" =>
         /\ stagedRows = RowsPerPage
         /\ Cardinality(digestHistory) = 1
         /\ childWork = "complete" /\ childToken = ChildStart)
    /\ (outcome # "open" =>
         /\ outcome = (IF scenario.ending = "partial" THEN "partial" ELSE "complete")
         /\ token = (IF scenario.ending = "page" THEN 0 ELSE EmptyToken))
    /\ (publication = "published" => restoreStatus = "accepted" /\ publishedRows = RowsPerPage)

MissEffects ==
    IF /\ publication = "none" /\ publication' = "published"
       /\ scenario.seedCursor = 0 /\ ~scenario.sharedAuthority
    THEN \A kind \in MissKinds : misses'[kind] = misses[kind] + 1
    ELSE UNCHANGED misses

RetirementTransitionSafety == [][MissEffects]_retirementVars

====
