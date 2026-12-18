---- MODULE AssessmentAis15 ----
EXTENDS Naturals, FiniteSets

VARIABLES currentPage, cursor, pendingCheckpoint, proposedContinuation,
  tokenHistory,
  accepted,
  evidence,
  readiness,
  pagePayload,
  retries,
  committed,
  fresh,
  completions,
  loopRejected,
  rejectedToken,
  unverifiedRejected,
  rejectedObservation,
  checkpointRejected,
  rejectedCheckpoint,
  childBatchRejected,
  rejectedValidChild,
  rejectedValidEvidence,
  rejectedSecondSource,
  readinessAtChildRejection,
  duplicateChildren,
  prior,
  durableReceipts,
  processRunning

vars == <<currentPage, cursor, pendingCheckpoint, proposedContinuation,
          tokenHistory, accepted, evidence, readiness, pagePayload, retries, committed,
          fresh, completions, loopRejected, rejectedToken,
          unverifiedRejected, rejectedObservation, checkpointRejected,
          rejectedCheckpoint, childBatchRejected, rejectedValidChild,
          rejectedValidEvidence, rejectedSecondSource,
          readinessAtChildRejection, duplicateChildren, prior,
          durableReceipts, processRunning>>

PageA == "PageA"
PageB == "PageB"
PageC == "PageC"
Pages == {PageA, PageB}
ActivePages == Pages \cup {PageC}
NoPage == "NoPage"
ObservationA == "ObservationA"
ObservationB == "ObservationB"
ObservationC == "ObservationC"
SessionObservation == "SessionObservation"
OtherSourceObservationKey == "OtherSourceObservationKey"
NoObservation == "NoObservation"
Observations == {ObservationA, ObservationB, ObservationC,
                 SessionObservation, OtherSourceObservationKey}
ObservationOf(p) == IF p = PageA THEN ObservationA
                    ELSE IF p = PageB THEN ObservationB ELSE ObservationC
Children == {"ChildA", "ChildB"}
ChildA == "ChildA"
ChildB == "ChildB"
SessionSource == "SessionSource"
OtherSource == "OtherSource"
Sources == {SessionSource, OtherSource}
SourceObservation(source) ==
  IF source = SessionSource THEN SessionObservation ELSE OtherSourceObservationKey
ChildKeys == Children
NoChild == "NoChild"
NoSource == "NoSource"
EvidenceValues == {"Unknown", "Partial", "Verified"}
ChildStates == {"Pending", "Unknown", "Partial", "Ready"}
Unknown == "Unknown"
Partial == "Partial"
Verified == "Verified"
Pending == "Pending"
Ready == "Ready"
NoEvidence == "NoEvidence"
NoCursor == "NoCursor"
CursorA == "CursorA"
CursorNext == "CursorNext"
IntegerRequestPath == <<2>>
StringRequestPath == <<1>>
BooleanRequestPath == <<3, 1>>
AlternateStringRequestPath == <<2, 7>>
IntegerTokenType == "Integer"
StringTokenType == "String"
BooleanTokenType == "Boolean"
IntegerTokenValue == 7
StringTokenValue == "page-token"
BooleanTokenValue == TRUE
NoRejectedToken == [tokenState |-> "Rejected", tokenType |-> "None", value |-> "None"]
NoDigest == [digestState |-> "Absent", digestType |-> "None", value |-> "None"]
NoContinuation == [tokenState |-> "Terminal", tokenType |-> "None", value |-> "None"]
TokenA == [digestState |-> "Digest", digestType |-> "Integer", value |-> "TokenA"]
BooleanDigest == [digestState |-> "Digest", digestType |-> "Boolean", value |-> "BooleanDigest"]
StringDigest == [digestState |-> "Digest", digestType |-> "String", value |-> "StringDigest"]
NextDigest == [digestState |-> "Digest", digestType |-> "Integer", value |-> "NextDigest"]
EmptyDigest == [digestState |-> "Digest", digestType |-> "String", value |-> "EmptyDigest"]
Tokens == {TokenA}
Digests == {TokenA, BooleanDigest, StringDigest, NextDigest}
CompletionDigests == {TokenA, BooleanDigest, StringDigest, NextDigest}
NoPayload == [inventoryKeys |-> {},
              tagCoverage |-> {},
              authority |-> "NoPayload",
              scope |-> {},
              edges |-> {},
              retirements |-> {},
              durability |-> "NoPayload"]
PageAPayload ==
  [inventoryKeys |-> {"KeyA"},
   tagCoverage |-> {"TagA"},
   authority |-> "Authoritative",
   scope |-> {"ScopeA"},
   edges |-> {},
   retirements |-> {},
   durability |-> "Durable"]
PageBPayload ==
  [inventoryKeys |-> {"KeyB"},
   tagCoverage |-> {"TagB"},
   authority |-> "Authoritative",
   scope |-> {"ScopeB"},
   edges |-> {"EdgeA"},
   retirements |-> {"RetiredA"},
   durability |-> "Durable"]
PageBMissingInventoryPayload ==
  [inventoryKeys |-> {},
   tagCoverage |-> {"TagB"},
   authority |-> "Authoritative",
   scope |-> {"ScopeB"},
   edges |-> {"EdgeA"},
   retirements |-> {"RetiredA"},
   durability |-> "Durable"]
PageBMissingTagPayload ==
  [inventoryKeys |-> {"KeyB"},
   tagCoverage |-> {},
   authority |-> "Authoritative",
   scope |-> {"ScopeB"},
   edges |-> {"EdgeA"},
   retirements |-> {"RetiredA"},
   durability |-> "Durable"]
PageBWrongAuthorityPayload ==
  [inventoryKeys |-> {"KeyB"},
   tagCoverage |-> {"TagB"},
   authority |-> "NonAuthoritative",
   scope |-> {"ScopeB"},
   edges |-> {"EdgeA"},
   retirements |-> {"RetiredA"},
   durability |-> "Durable"]
PageBMissingScopePayload ==
  [inventoryKeys |-> {"KeyB"},
   tagCoverage |-> {"TagB"},
   authority |-> "Authoritative",
   scope |-> {},
   edges |-> {"EdgeA"},
   retirements |-> {"RetiredA"},
   durability |-> "Durable"]
PageBMissingEdgePayload ==
  [inventoryKeys |-> {"KeyB"},
   tagCoverage |-> {"TagB"},
   authority |-> "Authoritative",
   scope |-> {"ScopeB"},
   edges |-> {},
   retirements |-> {"RetiredA"},
   durability |-> "Durable"]
PageBMissingRetirementPayload ==
  [inventoryKeys |-> {"KeyB"},
   tagCoverage |-> {"TagB"},
   authority |-> "Authoritative",
   scope |-> {"ScopeB"},
   edges |-> {"EdgeA"},
   retirements |-> {},
   durability |-> "Durable"]
PageBNotDurablePayload ==
  [inventoryKeys |-> {"KeyB"},
   tagCoverage |-> {"TagB"},
   authority |-> "Authoritative",
   scope |-> {"ScopeB"},
   edges |-> {"EdgeA"},
   retirements |-> {"RetiredA"},
   durability |-> "NotDurable"]

PageBWrongEdgePayload ==
  [inventoryKeys |-> {"KeyB"},
   tagCoverage |-> {"TagB"},
   authority |-> "Authoritative",
   scope |-> {"ScopeB"},
   edges |-> {"EdgeB"},
   retirements |-> {"RetiredA"},
   durability |-> "Durable"]
PageBWrongRetirementPayload ==
  [inventoryKeys |-> {"KeyB"},
   tagCoverage |-> {"TagB"},
   authority |-> "Authoritative",
   scope |-> {"ScopeB"},
   edges |-> {"EdgeA"},
   retirements |-> {"RetiredB"},
   durability |-> "Durable"]
PageCPayload ==
  [inventoryKeys |-> {},
   tagCoverage |-> {},
   authority |-> "Authoritative",
   scope |-> {},
   edges |-> {},
   retirements |-> {},
   durability |-> "Durable"]

MergeSnapshotPayload(first, second) ==
  [inventoryKeys |-> first.inventoryKeys \cup second.inventoryKeys,
   tagCoverage |-> first.tagCoverage \cup second.tagCoverage,
   authority |-> IF first.authority = second.authority
                  THEN first.authority ELSE "Conflict",
   scope |-> first.scope \cup second.scope,
   edges |-> first.edges \cup second.edges,
   retirements |-> first.retirements \cup second.retirements,
   durability |-> IF first.durability = second.durability
                    THEN first.durability ELSE "Conflict"]

ExpectedSnapshotPayload == MergeSnapshotPayload(
  MergeSnapshotPayload(PageAPayload, PageBPayload), PageCPayload)
PageABProgressPayload == MergeSnapshotPayload(PageAPayload, PageBPayload)

PagePayloads == {PageAPayload, PageBPayload, PageCPayload,
                  PageBMissingInventoryPayload, PageBMissingTagPayload,
                  PageBWrongAuthorityPayload, PageBMissingScopePayload,
                  PageBMissingEdgePayload, PageBWrongEdgePayload,
                  PageBMissingRetirementPayload, PageBWrongRetirementPayload,
                  PageBNotDurablePayload}

PageBPayloads == {PageBPayload, PageBMissingInventoryPayload,
                   PageBMissingTagPayload, PageBWrongAuthorityPayload,
                   PageBMissingScopePayload, PageBMissingEdgePayload,
                   PageBWrongEdgePayload, PageBMissingRetirementPayload,
                   PageBWrongRetirementPayload, PageBNotDurablePayload}
PageCPayloads == {PageCPayload}

EmptyPagePayloads == [p \in ActivePages |-> NoPayload]
PageAProgressPagePayload ==
  [p \in ActivePages |-> IF p = PageA THEN PageAPayload ELSE NoPayload]
CompletedPagePayloads ==
  [p \in ActivePages |->
    IF p = PageA THEN PageAPayload
    ELSE IF p = PageB THEN PageBPayload ELSE NoPayload]
ThreePagePayloads ==
  [p \in ActivePages |->
    IF p = PageA THEN PageAPayload
    ELSE IF p = PageB THEN PageBPayload ELSE PageCPayload]
MergedSnapshotPayload ==
  IF pagePayload[PageA] \in PagePayloads
     /\ pagePayload[PageB] \in PagePayloads
     /\ (PageC \notin accepted \/ pagePayload[PageC] = PageCPayload)
  THEN IF PageC \in accepted
       THEN MergeSnapshotPayload(
              MergeSnapshotPayload(pagePayload[PageA], pagePayload[PageB]),
              pagePayload[PageC])
       ELSE MergeSnapshotPayload(pagePayload[PageA], pagePayload[PageB])
  ELSE NoPayload
PageAProgressPayload ==
  [inventoryKeys |-> {"Partial"},
   tagCoverage |-> {"Partial"},
   authority |-> "Unknown",
   scope |-> {"Partial"},
   edges |-> {"Partial"},
   retirements |-> {"Unknown"},
   durability |-> "Durable"]
SourceSnapshotPayload ==
  [inventoryKeys |-> {"Unknown"},
   tagCoverage |-> {"Unknown"},
   authority |-> "Unknown",
   scope |-> {"Unknown"},
   edges |-> {"Unknown"},
   retirements |-> {"Unknown"},
   durability |-> "Unknown"]
SnapshotPayloads == {ExpectedSnapshotPayload, PageABProgressPayload,
                     PageAProgressPayload, SourceSnapshotPayload}
PayloadValues == SnapshotPayloads \cup {NoPayload}


CheckpointA == [pages |-> 1, cursor |-> CursorA, digest |-> TokenA,
                 FieldOnePresent |-> FALSE, tokenPath |-> IntegerRequestPath,
                 tokenType |-> IntegerTokenType,
                 token |-> [tokenType |-> IntegerTokenType, value |-> IntegerTokenValue]]
CheckpointABoolean == [pages |-> 1, cursor |-> CursorA, digest |-> BooleanDigest,
                       FieldOnePresent |-> FALSE, tokenPath |-> BooleanRequestPath,
                       tokenType |-> BooleanTokenType,
                       token |-> [tokenType |-> BooleanTokenType, value |-> BooleanTokenValue]]
CheckpointAString == [pages |-> 1, cursor |-> CursorA, digest |-> StringDigest,
                      FieldOnePresent |-> FALSE, tokenPath |-> AlternateStringRequestPath,
                      tokenType |-> StringTokenType,
                      token |-> [tokenType |-> StringTokenType, value |-> StringTokenValue]]
CheckpointB == [pages |-> 2, cursor |-> CursorA, digest |-> TokenA,
                 FieldOnePresent |-> FALSE, tokenPath |-> IntegerRequestPath,
                 tokenType |-> IntegerTokenType,
                 token |-> [tokenType |-> IntegerTokenType, value |-> IntegerTokenValue]]
CheckpointBBoolean == [pages |-> 2, cursor |-> CursorA, digest |-> BooleanDigest,
                       FieldOnePresent |-> FALSE, tokenPath |-> BooleanRequestPath,
                       tokenType |-> BooleanTokenType,
                       token |-> [tokenType |-> BooleanTokenType, value |-> BooleanTokenValue]]
CheckpointBString == [pages |-> 2, cursor |-> CursorA, digest |-> StringDigest,
                      FieldOnePresent |-> FALSE, tokenPath |-> AlternateStringRequestPath,
                      tokenType |-> StringTokenType,
                      token |-> [tokenType |-> StringTokenType, value |-> StringTokenValue]]
CheckpointBUnseen == [pages |-> 2, cursor |-> CursorNext, digest |-> NextDigest,
                      FieldOnePresent |-> FALSE, tokenPath |-> IntegerRequestPath,
                      tokenType |-> IntegerTokenType,
                      token |-> [tokenType |-> IntegerTokenType, value |-> IntegerTokenValue]]
EmptyTokenCheckpoint == [pages |-> 1, cursor |-> NoCursor,
                         digest |-> EmptyDigest,
                         FieldOnePresent |-> TRUE, tokenPath |-> StringRequestPath,
                         tokenType |-> StringTokenType,
                         token |-> [tokenType |-> StringTokenType, value |-> ""]]
CheckpointBUnseenBoolean ==
  [pages |-> 2, cursor |-> CursorNext, digest |-> NextDigest,
   FieldOnePresent |-> FALSE, tokenPath |-> BooleanRequestPath,
   tokenType |-> BooleanTokenType,
   token |-> [tokenType |-> BooleanTokenType, value |-> BooleanTokenValue]]
CheckpointBUnseenString ==
  [pages |-> 2, cursor |-> CursorNext, digest |-> NextDigest,
   FieldOnePresent |-> FALSE, tokenPath |-> AlternateStringRequestPath,
   tokenType |-> StringTokenType,
   token |-> [tokenType |-> StringTokenType, value |-> StringTokenValue]]
UnseenContinuationCheckpoints ==
  {CheckpointBUnseen, CheckpointBUnseenBoolean, CheckpointBUnseenString}
ContinuationCheckpoints == {CheckpointA, CheckpointABoolean, CheckpointAString,
                             CheckpointB, CheckpointBBoolean, CheckpointBString}
  \cup UnseenContinuationCheckpoints
InitialContinuationDigests == {TokenA, BooleanDigest, StringDigest}
ThreePageTokenHistories ==
  {{digest, NextDigest} : digest \in InitialContinuationDigests}
CompletionTokenHistories ==
  {{TokenA}, {BooleanDigest}, {StringDigest}} \cup ThreePageTokenHistories
CompletionTokenDigests(history) ==
  IF NextDigest \in history
  THEN {NextDigest}
  ELSE history
CheckpointInputs == ContinuationCheckpoints \cup {EmptyTokenCheckpoint}
NoCheckpoint == [pages |-> 0, cursor |-> NoCursor,
                 digest |-> NoDigest,
                 FieldOnePresent |-> FALSE, tokenPath |-> <<0>>,
                 tokenType |-> "None", token |-> [tokenType |-> "None", value |-> "None"]]
MaxRetry == 3
MaxAcceptedPages == 64
MaxCompletions == 1
NoResult == "NoResult"
Completion == "Completion"
InitialEvidence == [o \in Observations |-> Unknown]
InitialRetries == [o \in Observations |-> MaxRetry]
InitialReadiness == [key \in ChildKeys |-> Pending]
PageAProgressEvidence ==
  [o \in Observations |->
    IF o = ObservationA \/ o = SessionObservation THEN Verified ELSE Unknown]
PageAProgressCheckpoints == {CheckpointA, CheckpointABoolean, CheckpointAString}
PageAProgressSnapshot(checkpoint) ==
  [page |-> PageB,
   cursor |-> checkpoint.cursor,
   pendingCheckpoint |-> checkpoint,
   tokenHistory |-> {checkpoint.digest},
   accepted |-> {PageA},
   pagePayload |-> PageAProgressPagePayload,
   evidence |-> PageAProgressEvidence,
   readiness |-> InitialReadiness,
   retries |-> InitialRetries,
   duplicateChildren |-> {},
   payload |-> PageAProgressPayload]
PageAProgressSnapshots ==
  {PageAProgressSnapshot(checkpoint) :
    checkpoint \in PageAProgressCheckpoints}
PageCProgressCheckpoint == CheckpointBUnseen
PageCProgressCheckpoints == {PageCProgressCheckpoint}
PageCProgressEvidence ==
  [o \in Observations |->
    IF o \in {ObservationA, ObservationB, SessionObservation}
    THEN Verified ELSE Unknown]
PageCProgressSnapshot ==
  [page |-> PageC,
   cursor |-> PageCProgressCheckpoint.cursor,
   pendingCheckpoint |-> PageCProgressCheckpoint,
   tokenHistory |-> {TokenA, NextDigest},
   accepted |-> {PageA, PageB},
   pagePayload |-> CompletedPagePayloads,
   evidence |-> PageCProgressEvidence,
   readiness |-> InitialReadiness,
   retries |-> InitialRetries,
   duplicateChildren |-> {},
   payload |-> PageABProgressPayload]
PageCProgressSnapshots == {PageCProgressSnapshot}
ProgressSnapshots == PageAProgressSnapshots \cup PageCProgressSnapshots
ProgressSnapshot(checkpoint) ==
  IF checkpoint \in PageCProgressCheckpoints
  THEN PageCProgressSnapshot
  ELSE PageAProgressSnapshot(checkpoint)

NoPriorCompletion == [result |-> NoResult, duplicateB |-> FALSE,
                      progressReloaded |-> FALSE,
                      progressCheckpoint |-> NoCheckpoint,
                      tokenDigest |-> NoDigest,
                      tokenHistory |-> {},
                      pagePayload |-> EmptyPagePayloads,
                      evidence |-> InitialEvidence,
                      readiness |-> InitialReadiness,
                      payload |-> NoPayload]

CompletionPagePayloadMaps ==
  {pageData \in [ActivePages -> PagePayloads \cup {NoPayload}] :
    /\ pageData[PageA] = PageAPayload
    /\ pageData[PageB] \in PageBPayloads
    /\ (pageData[PageC] = NoPayload =>
         MergeSnapshotPayload(pageData[PageA], pageData[PageB]) =
           ExpectedSnapshotPayload)
    /\ (pageData[PageC] = PageCPayload =>
         MergeSnapshotPayload(
           MergeSnapshotPayload(pageData[PageA], pageData[PageB]),
           pageData[PageC]) = ExpectedSnapshotPayload)}

CompletionEvidenceMaps ==
  {pageEvidence \in [Observations -> EvidenceValues] :
    /\ pageEvidence[ObservationA] = Verified
    /\ pageEvidence[ObservationB] = Verified
    /\ pageEvidence[SessionObservation] = Verified}

CompletionReadinessMaps ==
  {childReadiness \in [Children -> ChildStates] :
    \A c \in Children : childReadiness[c] = Ready}

CompletionEvidenceMapsForDigest(digest) ==
  {pageEvidence \in CompletionEvidenceMaps :
    /\ (digest = NextDigest => pageEvidence[ObservationC] = Verified)
    /\ (digest # NextDigest => pageEvidence[ObservationC] = Unknown)}
CurrentTokenDigest ==
  IF NextDigest \in tokenHistory
  THEN NextDigest
  ELSE CHOOSE digest \in tokenHistory : TRUE


ReceiptPayload(digest, pageData) ==
  IF digest = NextDigest
  THEN MergeSnapshotPayload(
         MergeSnapshotPayload(pageData[PageA], pageData[PageB]),
         pageData[PageC])
  ELSE MergeSnapshotPayload(pageData[PageA], pageData[PageB])
CompletionReceipt(duplicateBValue, digest, receiptTokenHistory,
                  pageData, pageEvidence, receiptReadiness) ==
  [result |-> Completion,
   duplicateB |-> duplicateBValue,
   progressReloaded |-> FALSE,
   progressCheckpoint |-> NoCheckpoint,
   tokenDigest |-> digest,
   tokenHistory |-> receiptTokenHistory,
   pagePayload |-> pageData,
   evidence |-> pageEvidence,
   readiness |-> receiptReadiness,
   payload |-> ReceiptPayload(digest, pageData)]

CompletionReceiptInputs ==
  {input \in [duplicateBValue : BOOLEAN,
              digest : CompletionDigests,
              tokenHistory : CompletionTokenHistories,
              pageData : CompletionPagePayloadMaps,
              pageEvidence : CompletionEvidenceMaps,
              childReadiness : CompletionReadinessMaps] :
      /\ input.pageEvidence \in CompletionEvidenceMapsForDigest(input.digest)
  /\ (input.digest = NextDigest =>
       /\ input.tokenHistory \in ThreePageTokenHistories
       /\ input.pageData[PageC] = PageCPayload)
  /\ (input.digest # NextDigest =>
       /\ input.tokenHistory = {input.digest}
       /\ input.pageData[PageC] = NoPayload)}

CompletionReceipts ==
  {CompletionReceipt(input.duplicateBValue, input.digest, input.tokenHistory,
                     input.pageData, input.pageEvidence, input.childReadiness) :
     input \in CompletionReceiptInputs}

ReloadedPrior(checkpoint, recoveredPayload, recoveredPages,
              recoveredEvidence, recoveredReadiness) ==
  IF durableReceipts \cap CompletionReceipts # {}
  THEN LET receipt ==
         CHOOSE candidate \in durableReceipts \cap CompletionReceipts : TRUE
       IN [result |-> receipt.result,
           duplicateB |-> receipt.duplicateB,
           progressReloaded |-> TRUE,
           progressCheckpoint |-> checkpoint,
           tokenDigest |-> receipt.tokenDigest,
           tokenHistory |-> receipt.tokenHistory,
           pagePayload |-> receipt.pagePayload,
           evidence |-> receipt.evidence,
           readiness |-> receipt.readiness,
           payload |-> receipt.payload]
  ELSE [result |-> NoResult,
        duplicateB |-> FALSE,
        progressReloaded |-> TRUE,
        progressCheckpoint |-> checkpoint,
        tokenDigest |-> IF checkpoint = NoCheckpoint
                          THEN NoDigest
                          ELSE checkpoint.digest,
        tokenHistory |-> IF checkpoint = NoCheckpoint
                           THEN {}
                           ELSE IF checkpoint \in PageCProgressCheckpoints
                             THEN {TokenA, checkpoint.digest}
                             ELSE {checkpoint.digest},
        pagePayload |-> recoveredPages,
        evidence |-> recoveredEvidence,
        readiness |-> recoveredReadiness,
        payload |-> recoveredPayload]

PriorCompletionReceipt ==
  \E receipt \in durableReceipts \cap CompletionReceipts :
    /\ prior.result = receipt.result
    /\ prior.duplicateB = receipt.duplicateB
     /\ prior.tokenDigest = receipt.tokenDigest
     /\ prior.tokenHistory = receipt.tokenHistory
     /\ prior.pagePayload = receipt.pagePayload
    /\ prior.evidence = receipt.evidence
    /\ prior.readiness = receipt.readiness
    /\ prior.payload = receipt.payload

ReadyChildren == {c \in Children : readiness[c] = Ready}
ChildEvidenceLinked ==
  \A c \in Children : readiness[c] = Ready =>
    evidence[SessionObservation] = Verified

ChildObservationIntegrity ==
  \A c \in Children :
    readiness[c] \in {Partial, Ready} =>
      evidence[SessionObservation] = Verified

ChildSourceIntegrity ==
  /\ readiness \in [Children -> ChildStates]
  /\ (rejectedSecondSource # NoSource =>
       /\ rejectedSecondSource = OtherSource
       /\ evidence[SessionObservation] = Verified
       /\ evidence[SourceObservation(rejectedSecondSource)] = Verified
       /\ readiness = readinessAtChildRejection)

ChildUpdateAllowed(c, updateSource, childEvidence) ==
  /\ c \in Children
  /\ updateSource = SessionSource
  /\ childEvidence \in EvidenceValues
  /\ evidence[SessionObservation] = Verified

ValidUnseenCheckpoint(checkpoint) ==
  /\ checkpoint \in UnseenContinuationCheckpoints
  /\ checkpoint.pages = 2
  /\ checkpoint.cursor = CursorNext
  /\ checkpoint.digest = NextDigest
  /\ ~checkpoint.FieldOnePresent
  /\ (\/ (checkpoint.tokenPath = IntegerRequestPath
          /\ checkpoint.tokenType = IntegerTokenType
          /\ checkpoint.token = [tokenType |-> IntegerTokenType, value |-> IntegerTokenValue])
     \/ (checkpoint.tokenPath = BooleanRequestPath
         /\ checkpoint.tokenType = BooleanTokenType
         /\ checkpoint.token = [tokenType |-> BooleanTokenType, value |-> BooleanTokenValue])
     \/ (checkpoint.tokenPath = AlternateStringRequestPath
         /\ checkpoint.tokenType = StringTokenType
         /\ checkpoint.token = [tokenType |-> StringTokenType, value |-> StringTokenValue]))

ValidUnseenContinuation(checkpoint, sourceCheckpoint) ==
  /\ ValidUnseenCheckpoint(checkpoint)
  /\ checkpoint.tokenPath = sourceCheckpoint.tokenPath
  /\ checkpoint.tokenType = sourceCheckpoint.tokenType
  /\ checkpoint.token = sourceCheckpoint.token

ValidContinuation(checkpoint, sourceCheckpoint) ==
  \/ /\ checkpoint # CheckpointBUnseen
     /\ checkpoint.pages = 2
     /\ checkpoint.cursor = sourceCheckpoint.cursor
     /\ checkpoint.digest = sourceCheckpoint.digest
     /\ checkpoint.FieldOnePresent = sourceCheckpoint.FieldOnePresent
     /\ checkpoint.tokenPath = sourceCheckpoint.tokenPath
     /\ checkpoint.tokenType = sourceCheckpoint.tokenType
     /\ checkpoint.token = sourceCheckpoint.token
  \/ ValidUnseenContinuation(checkpoint, sourceCheckpoint)

ValidPlanCheckpoint(checkpoint) ==
  /\ checkpoint.pages = 1
  /\ checkpoint.cursor = CursorA
  /\ checkpoint.digest \in {TokenA, BooleanDigest, StringDigest}
  /\ ~checkpoint.FieldOnePresent
  /\ (\/ (checkpoint.tokenPath = IntegerRequestPath
          /\ checkpoint.tokenType = IntegerTokenType
          /\ checkpoint.token = [tokenType |-> IntegerTokenType, value |-> IntegerTokenValue])
     \/ (checkpoint.tokenPath = BooleanRequestPath
         /\ checkpoint.tokenType = BooleanTokenType
         /\ checkpoint.token = [tokenType |-> BooleanTokenType, value |-> BooleanTokenValue])
     \/ (checkpoint.tokenPath = AlternateStringRequestPath
         /\ checkpoint.tokenType = StringTokenType
         /\ checkpoint.token = [tokenType |-> StringTokenType, value |-> StringTokenValue]))

Init ==
  /\ currentPage = PageA
  /\ cursor = NoCursor
  /\ pendingCheckpoint = NoCheckpoint
  /\ proposedContinuation = NoRejectedToken
  /\ tokenHistory = {}
  /\ accepted = {}
  /\ evidence = InitialEvidence
  /\ readiness = InitialReadiness
  /\ pagePayload = EmptyPagePayloads
  /\ retries = InitialRetries
  /\ committed = NoResult
  /\ fresh = NoResult

  /\ completions = 0
  /\ loopRejected = FALSE

  /\ rejectedToken = NoDigest
  /\ unverifiedRejected = FALSE
  /\ rejectedObservation = NoObservation
  /\ checkpointRejected = FALSE
  /\ rejectedCheckpoint = NoCheckpoint
  /\ childBatchRejected = FALSE
  /\ rejectedValidChild = NoChild

  /\ rejectedValidEvidence = NoEvidence
  /\ rejectedSecondSource = NoSource
  /\ readinessAtChildRejection = InitialReadiness
  /\ duplicateChildren = {}
  /\ prior = NoPriorCompletion


  /\ durableReceipts = {}
  /\ processRunning = TRUE

RetryObservation(o) ==
  /\ o \in Observations
  /\ currentPage \in ActivePages

  /\ o = ObservationOf(currentPage)
  /\ currentPage \notin accepted
  /\ evidence[o] \in {Unknown, Partial}
  /\ retries[o] > 0
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ retries' = [retries EXCEPT ![o] = @ - 1]
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, evidence,
                 readiness, pagePayload, committed, fresh, completions, loopRejected,

                 rejectedToken, unverifiedRejected, rejectedObservation,
                 checkpointRejected, rejectedCheckpoint, childBatchRejected,
                 rejectedValidChild, rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior, durableReceipts, processRunning>>

PartialObservation(o) ==
  /\ o \in Observations
  /\ currentPage \in ActivePages
  /\ o = ObservationOf(currentPage)
  /\ currentPage \notin accepted
  /\ evidence[o] = Unknown
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ evidence' = [evidence EXCEPT ![o] = Partial]
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, readiness,
                 pagePayload, retries, committed, fresh, completions, loopRejected,

                 rejectedToken, unverifiedRejected, rejectedObservation,
                 checkpointRejected, rejectedCheckpoint, childBatchRejected,
                 rejectedValidChild, rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior, durableReceipts, processRunning>>

VerifyObservation(o) ==
  /\ o \in Observations
  /\ currentPage \in ActivePages
  /\ o = ObservationOf(currentPage)
  /\ currentPage \notin accepted
  /\ evidence[o] \in {Unknown, Partial}
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ evidence' = [evidence EXCEPT ![o] = Verified]
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, readiness,
                 pagePayload, retries, committed, fresh, completions, loopRejected,
                 rejectedToken, unverifiedRejected, rejectedObservation,
                 checkpointRejected, rejectedCheckpoint, childBatchRejected,
                 rejectedValidChild, rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior, durableReceipts, processRunning>>

VerifySessionObservation ==
  /\ currentPage \in ActivePages
  /\ evidence[ObservationOf(currentPage)] = Verified
  /\ evidence[SessionObservation] \in {Unknown, Partial}
  /\ evidence' = [evidence EXCEPT ![SessionObservation] = Verified]
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint, proposedContinuation,
                 tokenHistory, accepted, readiness, pagePayload, retries,
                 committed, fresh, completions, loopRejected, rejectedToken,
                 unverifiedRejected, rejectedObservation, checkpointRejected,
                 rejectedCheckpoint, childBatchRejected, rejectedValidChild,
                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior,
                 durableReceipts, processRunning>>

VerifyChildSourceObservation(source) ==
  /\ source = OtherSource
  /\ evidence[SourceObservation(source)] \in {Unknown, Partial}
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ evidence' = [evidence EXCEPT ![SourceObservation(source)] = Verified]
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint, proposedContinuation,
                 tokenHistory, accepted, readiness, pagePayload, retries,
                 committed, fresh, completions, loopRejected, rejectedToken,
                 unverifiedRejected, rejectedObservation, checkpointRejected,
                 rejectedCheckpoint, childBatchRejected, rejectedValidChild,
                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior,
                 durableReceipts, processRunning>>

RecordPagePayload(p, payload) ==
  /\ p \in ActivePages
  /\ currentPage = p
  /\ evidence[ObservationOf(p)] = Verified
  /\ pagePayload[p] = NoPayload
  /\ IF p = PageA
        THEN payload = PageAPayload
        ELSE IF p = PageB
             THEN payload \in PageBPayloads
             ELSE payload = PageCPayload
  /\ pagePayload' = [pagePayload EXCEPT ![p] = payload]
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, evidence, readiness,
                 retries, committed, fresh, completions, loopRejected,
                 rejectedToken, unverifiedRejected, rejectedObservation,
                 checkpointRejected, rejectedCheckpoint, childBatchRejected,

                 rejectedValidChild, rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior, durableReceipts, processRunning>>

RejectUnverified(o) ==


  /\ o \in Observations
  /\ currentPage \in ActivePages
  /\ o = ObservationOf(currentPage)
  /\ currentPage \notin accepted
  /\ evidence[o] \in {Unknown, Partial}
  /\ retries[o] = 0
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ fresh' = NoResult
  /\ unverifiedRejected' = TRUE
  /\ rejectedObservation' = o
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, evidence, readiness,
                 pagePayload, retries, committed, fresh, completions, loopRejected,

                 rejectedToken, checkpointRejected, rejectedCheckpoint,
                 childBatchRejected, rejectedValidChild, rejectedValidEvidence,
                 rejectedSecondSource, readinessAtChildRejection,
                 duplicateChildren, prior, durableReceipts, processRunning>>

AcceptPageA ==
  /\ currentPage = PageA
  /\ cursor = NoCursor
  /\ evidence[ObservationA] = Verified
  /\ evidence[SessionObservation] = Verified
  /\ pagePayload[PageA] = PageAPayload

  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ currentPage' = PageB
  /\ cursor' = CursorA
  /\ pendingCheckpoint' = CheckpointA
  /\ proposedContinuation' = NoRejectedToken
  /\ tokenHistory' = {TokenA}
  /\ accepted' = accepted \cup {PageA}
  /\ retries' = [retries EXCEPT ![ObservationA] = MaxRetry]
  /\ UNCHANGED <<evidence, readiness, pagePayload, committed, fresh, completions,

                 loopRejected, rejectedToken, unverifiedRejected,
                 rejectedObservation, checkpointRejected, rejectedCheckpoint,
                 childBatchRejected, rejectedValidChild, rejectedValidEvidence,
                 rejectedSecondSource, readinessAtChildRejection,
                 duplicateChildren, prior, durableReceipts, processRunning>>

AcceptPageABoolean ==
  /\ currentPage = PageA
  /\ cursor = NoCursor
  /\ evidence[ObservationA] = Verified
  /\ evidence[SessionObservation] = Verified
  /\ pagePayload[PageA] = PageAPayload

  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ currentPage' = PageB
  /\ cursor' = CursorA
  /\ pendingCheckpoint' = CheckpointABoolean
  /\ proposedContinuation' = NoRejectedToken
  /\ tokenHistory' = {BooleanDigest}
  /\ accepted' = accepted \cup {PageA}
  /\ retries' = [retries EXCEPT ![ObservationA] = MaxRetry]
  /\ UNCHANGED <<evidence, readiness, pagePayload, committed, fresh, completions,

                 loopRejected, rejectedToken, unverifiedRejected,
                 rejectedObservation, checkpointRejected, rejectedCheckpoint,
                 childBatchRejected, rejectedValidChild, rejectedValidEvidence,
                 rejectedSecondSource, readinessAtChildRejection,
                 duplicateChildren, prior, durableReceipts, processRunning>>

AcceptPageAString ==
  /\ currentPage = PageA
  /\ cursor = NoCursor
  /\ evidence[ObservationA] = Verified
  /\ evidence[SessionObservation] = Verified
  /\ pagePayload[PageA] = PageAPayload

  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ currentPage' = PageB
  /\ cursor' = CursorA
  /\ pendingCheckpoint' = CheckpointAString
  /\ proposedContinuation' = NoRejectedToken
  /\ tokenHistory' = {StringDigest}
  /\ accepted' = accepted \cup {PageA}
  /\ retries' = [retries EXCEPT ![ObservationA] = MaxRetry]
  /\ UNCHANGED <<evidence, readiness, pagePayload, committed, fresh, completions,

                 loopRejected, rejectedToken, unverifiedRejected,
                 rejectedObservation, checkpointRejected, rejectedCheckpoint,
                 childBatchRejected, rejectedValidChild, rejectedValidEvidence,
                 rejectedSecondSource, readinessAtChildRejection,
                 duplicateChildren, prior, durableReceipts, processRunning>>

RejectInvalidCheckpointOnPageA ==
  /\ currentPage = PageA
  /\ cursor = NoCursor
  /\ pendingCheckpoint = NoCheckpoint
  /\ accepted = {}
  /\ evidence[ObservationA] = Verified
  /\ pagePayload[PageA] = PageAPayload
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ checkpointRejected' = TRUE
  /\ rejectedCheckpoint' = EmptyTokenCheckpoint
  /\ fresh' = NoResult
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, evidence,
                 readiness, pagePayload, retries, committed, completions,
                 loopRejected, rejectedToken, unverifiedRejected,
                 rejectedObservation, childBatchRejected, rejectedValidChild,
                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior, durableReceipts,
                 processRunning>>

AcceptPageB ==
  /\ currentPage = PageB
  /\ cursor = pendingCheckpoint.cursor
  /\ ValidPlanCheckpoint(pendingCheckpoint)
  /\ pagePayload[PageB] \in PageBPayloads
  /\ evidence[ObservationB] = Verified
  /\ evidence[SessionObservation] = Verified
  /\ proposedContinuation = NoContinuation
  /\ pendingCheckpoint \in PageAProgressCheckpoints
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ currentPage' = NoPage
  /\ cursor' = NoCursor
  /\ pendingCheckpoint' = NoCheckpoint
  /\ accepted' = accepted \cup {PageB}
  /\ retries' = [retries EXCEPT ![ObservationB] = MaxRetry]
  /\ proposedContinuation' = NoRejectedToken
  /\ UNCHANGED <<tokenHistory, evidence, readiness, pagePayload,

                 committed, fresh, completions, loopRejected, rejectedToken,
                 unverifiedRejected, rejectedObservation, checkpointRejected,
                 rejectedCheckpoint, childBatchRejected, rejectedValidChild,
                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior, durableReceipts, processRunning>>

AcceptNonterminalPageB(nextCheckpoint) ==
  /\ currentPage = PageB
  /\ evidence[SessionObservation] = Verified
  /\ cursor = pendingCheckpoint.cursor
  /\ pendingCheckpoint \in PageAProgressCheckpoints
  /\ ValidPlanCheckpoint(pendingCheckpoint)
  /\ ValidUnseenContinuation(nextCheckpoint, pendingCheckpoint)
  /\ pagePayload[PageB] \in PageBPayloads
  /\ proposedContinuation = nextCheckpoint
  /\ evidence[ObservationB] = Verified
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ currentPage' = PageC
  /\ cursor' = CursorNext
  /\ pendingCheckpoint' = nextCheckpoint
  /\ tokenHistory' = {pendingCheckpoint.digest, NextDigest}
  /\ pagePayload' = [pagePayload EXCEPT ![PageC] = NoPayload]
  /\ accepted' = accepted \cup {PageB}
  /\ retries' = [retries EXCEPT ![ObservationB] = MaxRetry]
  /\ proposedContinuation' = NoRejectedToken
  /\ UNCHANGED <<evidence, readiness, pagePayload,
                 committed, fresh, completions, loopRejected, rejectedToken,
                 prior,
                 unverifiedRejected, rejectedObservation, checkpointRejected,
                 rejectedCheckpoint, childBatchRejected, rejectedValidChild,
                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, durableReceipts,
                 processRunning>>

ObserveTerminalPageB ==
  /\ currentPage = PageB
  /\ pendingCheckpoint \in {CheckpointA, CheckpointABoolean, CheckpointAString}
  /\ ValidPlanCheckpoint(pendingCheckpoint)
  /\ evidence[ObservationB] = Verified
  /\ proposedContinuation = NoRejectedToken
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ proposedContinuation' = NoContinuation
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint, tokenHistory,
                 accepted, evidence, readiness, pagePayload, retries, committed,
                 fresh, completions, loopRejected, rejectedToken,
                 unverifiedRejected, rejectedObservation, checkpointRejected,
                 rejectedCheckpoint, childBatchRejected, rejectedValidChild,
                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior,
                 durableReceipts, processRunning>>

ObserveTerminalPageC ==
  /\ currentPage = PageC
  /\ ValidUnseenCheckpoint(pendingCheckpoint)
  /\ evidence[ObservationC] = Verified
  /\ proposedContinuation = NoRejectedToken
  /\ proposedContinuation' = NoContinuation
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint, tokenHistory,
                 accepted, evidence, readiness, pagePayload, retries, committed,
                 fresh, completions, loopRejected, rejectedToken,
                 unverifiedRejected, rejectedObservation, checkpointRejected,
                 rejectedCheckpoint, childBatchRejected, rejectedValidChild,
                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior,
                 durableReceipts, processRunning>>

AcceptPageC ==
  /\ currentPage = PageC
  /\ cursor = pendingCheckpoint.cursor
  /\ ValidUnseenCheckpoint(pendingCheckpoint)
  /\ pagePayload[PageB] \in PageBPayloads
  /\ pagePayload[PageC] = PageCPayload
  /\ evidence[ObservationC] = Verified
  /\ evidence[SessionObservation] = Verified
  /\ proposedContinuation = NoContinuation
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ currentPage' = NoPage
  /\ cursor' = NoCursor
  /\ pendingCheckpoint' = NoCheckpoint
  /\ retries' = [retries EXCEPT ![ObservationC] = MaxRetry]
  /\ proposedContinuation' = NoRejectedToken
  /\ accepted' = accepted \cup {PageC}
  /\ UNCHANGED <<tokenHistory, evidence, readiness, pagePayload,
                 committed, fresh, completions, loopRejected, rejectedToken,
                 unverifiedRejected, rejectedObservation, checkpointRejected,
                 rejectedCheckpoint, childBatchRejected, rejectedValidChild,
                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior,
                 durableReceipts, processRunning>>
ObserveContinuation(checkpoint) ==
  /\ checkpoint \in ContinuationCheckpoints
  /\ currentPage = PageB
  /\ pendingCheckpoint \in {CheckpointA, CheckpointABoolean, CheckpointAString}
  /\ ValidPlanCheckpoint(pendingCheckpoint)
  /\ ValidContinuation(checkpoint, pendingCheckpoint)
  /\ evidence[ObservationB] = Verified
  /\ proposedContinuation = NoRejectedToken
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ proposedContinuation' = checkpoint
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint, tokenHistory,
                 accepted, evidence, readiness, pagePayload, retries, committed, fresh,

                 completions, loopRejected, rejectedToken,
                 unverifiedRejected, rejectedObservation, checkpointRejected,
                 rejectedCheckpoint, childBatchRejected, rejectedValidChild,
                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior, durableReceipts, processRunning>>

RejectTokenLoop ==
  /\ currentPage = PageB
  /\ proposedContinuation \in ContinuationCheckpoints

  /\ proposedContinuation.digest \in tokenHistory
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ fresh' = NoResult
  /\ loopRejected' = TRUE
  /\ rejectedToken' = proposedContinuation.digest
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, evidence,
                 readiness, pagePayload, retries, committed, completions,
                 unverifiedRejected, rejectedObservation, checkpointRejected,

                 rejectedCheckpoint, childBatchRejected, rejectedValidChild,
                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior, durableReceipts, processRunning>>

RejectWrongSourceChildUpdate(c, updateSource) ==
  /\ c \in Children
  /\ currentPage \in ActivePages
  /\ updateSource \in Sources \ {SessionSource}
  /\ evidence[SessionObservation] = Verified
  /\ evidence[SourceObservation(updateSource)] = Verified
  /\ readiness[c] # Ready
  /\ committed = NoResult
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ readinessAtChildRejection' = readiness
  /\ childBatchRejected' = TRUE
  /\ rejectedValidChild' = c
  /\ rejectedValidEvidence' = Verified
  /\ rejectedSecondSource' = updateSource
  /\ fresh' = NoResult
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint, proposedContinuation,
                 tokenHistory, accepted, evidence, readiness, pagePayload, retries,
                 committed, completions, loopRejected, rejectedToken,
                 unverifiedRejected, rejectedObservation, checkpointRejected,
                 rejectedCheckpoint, duplicateChildren, prior, durableReceipts,
                 processRunning>>

UpdateChild(c, updateSource, childEvidence) ==
  /\ ChildUpdateAllowed(c, updateSource, childEvidence)
  /\ (currentPage \in ActivePages
      \/ (currentPage = NoPage
          /\ accepted \in {Pages, {PageA, PageB, PageC}}
          /\ committed = NoResult
          /\ fresh = NoResult
          /\ completions = 0))
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ readiness' = [readiness EXCEPT ![c] =
       IF @ = Ready THEN Ready
       ELSE IF childEvidence = Verified THEN Ready
       ELSE IF childEvidence = Partial THEN Partial
       ELSE IF @ = Pending THEN Unknown
       ELSE @]
  /\ duplicateChildren' =
       IF readiness[c] = Ready /\ childEvidence = Verified
       THEN duplicateChildren \cup {c}
       ELSE duplicateChildren

  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, evidence,
                 pagePayload, retries, committed, fresh, completions, loopRejected,
                 rejectedToken, unverifiedRejected, rejectedObservation,
                 checkpointRejected, rejectedCheckpoint, childBatchRejected,
                 rejectedValidChild, rejectedValidEvidence,
                 rejectedSecondSource, readinessAtChildRejection,
                 prior, durableReceipts, processRunning>>

RejectMixedChildBatch(validChild, validEvidence, firstSource, invalidSource) ==
  /\ currentPage \in ActivePages
  /\ validChild \in Children
  /\ validEvidence = Verified
  /\ firstSource = SessionSource
  /\ evidence[SessionObservation] = Verified
  /\ readiness[validChild] # Ready
  /\ invalidSource \in Sources \ {SessionSource}
  /\ evidence[SourceObservation(invalidSource)] = Verified
  /\ committed = NoResult
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ readinessAtChildRejection' = readiness
  /\ childBatchRejected' = TRUE
  /\ rejectedValidChild' = validChild
  /\ rejectedValidEvidence' = validEvidence
  /\ rejectedSecondSource' = invalidSource
  /\ fresh' = NoResult
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint, proposedContinuation,
                 tokenHistory, accepted, evidence, readiness, pagePayload, retries, committed,
                 completions, loopRejected, rejectedToken, unverifiedRejected,
                 rejectedObservation, checkpointRejected, rejectedCheckpoint,
                 duplicateChildren, prior, durableReceipts, processRunning>>

PublishCompletion ==
  /\ currentPage = NoPage
  /\ pendingCheckpoint = NoCheckpoint
  /\ cursor = NoCursor

  /\ accepted \in {Pages, {PageA, PageB, PageC}}
  /\ ReadyChildren = Children
  /\ MergedSnapshotPayload = ExpectedSnapshotPayload
  /\ committed = NoResult

  /\ completions = 0
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ fresh' = Completion
  /\ committed' = Completion
  /\ completions' = completions + 1
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, evidence,
                 readiness, pagePayload, retries, loopRejected, rejectedToken,
                 unverifiedRejected, rejectedObservation, checkpointRejected,
                 rejectedCheckpoint, childBatchRejected, rejectedValidChild,

                 rejectedValidEvidence, rejectedSecondSource,
                 readinessAtChildRejection, duplicateChildren, prior, durableReceipts, processRunning>>

FreshProcessState ==
  /\ currentPage' = PageA
  /\ cursor' = NoCursor
  /\ pendingCheckpoint' = NoCheckpoint
  /\ pagePayload' = EmptyPagePayloads

  /\ proposedContinuation' = NoRejectedToken
  /\ tokenHistory' = {}
  /\ accepted' = {}
  /\ evidence' = InitialEvidence
  /\ readiness' = InitialReadiness
  /\ retries' = InitialRetries
  /\ committed' = NoResult
  /\ fresh' = NoResult
  /\ completions' = 0
  /\ loopRejected' = FALSE
  /\ rejectedToken' = NoDigest
  /\ unverifiedRejected' = FALSE
  /\ rejectedObservation' = NoObservation
  /\ checkpointRejected' = FALSE
  /\ rejectedCheckpoint' = NoCheckpoint
  /\ childBatchRejected' = FALSE
  /\ rejectedValidChild' = NoChild
  /\ rejectedValidEvidence' = NoEvidence
  /\ rejectedSecondSource' = NoSource
  /\ readinessAtChildRejection' = InitialReadiness
  /\ duplicateChildren' = {}

ReloadedCompletionState(receipt) ==
  /\ prior' = receipt
  /\ currentPage' = NoPage
  /\ cursor' = NoCursor
  /\ pendingCheckpoint' = NoCheckpoint
  /\ proposedContinuation' = NoRejectedToken
  /\ tokenHistory' = receipt.tokenHistory
  /\ accepted' = IF receipt.tokenHistory \in ThreePageTokenHistories
                   THEN {PageA, PageB, PageC} ELSE Pages
  /\ evidence' = receipt.evidence
  /\ readiness' = receipt.readiness
  /\ pagePayload' = receipt.pagePayload
  /\ retries' = InitialRetries
  /\ committed' = Completion
  /\ fresh' = Completion
  /\ completions' = 1
  /\ loopRejected' = FALSE
  /\ rejectedToken' = NoDigest
  /\ unverifiedRejected' = FALSE
  /\ rejectedObservation' = NoObservation
  /\ checkpointRejected' = FALSE
  /\ rejectedCheckpoint' = NoCheckpoint
  /\ childBatchRejected' = FALSE
  /\ rejectedValidChild' = NoChild
  /\ rejectedValidEvidence' = NoEvidence
  /\ rejectedSecondSource' = NoSource
  /\ readinessAtChildRejection' = InitialReadiness
  /\ duplicateChildren' =
       IF receipt.duplicateB THEN {ChildB} ELSE {}

PersistCompletionReceipt ==


  /\ processRunning
  /\ committed = Completion
  /\ completions = 1
  /\ MergedSnapshotPayload = ExpectedSnapshotPayload
  /\ CompletionReceipt(
       (ChildB \in duplicateChildren),
       CurrentTokenDigest,
       tokenHistory,
       pagePayload,
       evidence,
       readiness) \notin durableReceipts


       /\ durableReceipts' =
       (durableReceipts \ ProgressSnapshots) \cup
       {CompletionReceipt(
          (ChildB \in duplicateChildren),
          CurrentTokenDigest,
          tokenHistory,
          pagePayload,
          evidence,
          readiness)}
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,

                 proposedContinuation, tokenHistory, accepted, evidence,
                 readiness, pagePayload, retries, committed, fresh, completions, loopRejected,
                 rejectedToken, unverifiedRejected,
                 rejectedObservation, checkpointRejected, rejectedCheckpoint,
                 childBatchRejected, rejectedValidChild, rejectedValidEvidence,
                 rejectedSecondSource, readinessAtChildRejection,
                 duplicateChildren, prior, processRunning>>

BeginSubsequentSnapshot ==
  /\ processRunning
  /\ prior.result = Completion
  /\ currentPage = NoPage
  /\ committed = Completion
  /\ completions = 1
  /\ PriorCompletionReceipt
  /\ FreshProcessState
  /\ UNCHANGED <<prior, durableReceipts, processRunning>>

PersistPageCProgress ==
  /\ processRunning
  /\ currentPage = PageC
  /\ pendingCheckpoint \in PageCProgressCheckpoints
  /\ pendingCheckpoint = PageCProgressCheckpoint
  /\ cursor = CursorNext
  /\ tokenHistory = {TokenA, NextDigest}
  /\ accepted = {PageA, PageB}
  /\ pagePayload = CompletedPagePayloads
  /\ evidence = PageCProgressEvidence
  /\ readiness = InitialReadiness
  /\ retries = InitialRetries
  /\ duplicateChildren = {}
  /\ durableReceipts \cap PageCProgressSnapshots = {}
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ PageCProgressSnapshot \notin durableReceipts
  /\ durableReceipts' = (durableReceipts \ ProgressSnapshots)
       \cup {PageCProgressSnapshot}
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, evidence,
                 readiness, pagePayload, retries, committed, fresh, completions,
                 loopRejected, rejectedToken, unverifiedRejected,
                 rejectedObservation, checkpointRejected, rejectedCheckpoint,
                 childBatchRejected, rejectedValidChild, rejectedValidEvidence,
                 rejectedSecondSource, readinessAtChildRejection,
                 duplicateChildren, prior, processRunning>>
PersistPageAProgress ==
  /\ processRunning
  /\ currentPage = PageB
  /\ pendingCheckpoint \in PageAProgressCheckpoints
  /\ ValidPlanCheckpoint(pendingCheckpoint)
  /\ accepted = {PageA}
  /\ pagePayload = PageAProgressPagePayload

  /\ evidence = PageAProgressEvidence
  /\ readiness = InitialReadiness
  /\ retries = InitialRetries
  /\ duplicateChildren = {}
  /\ pagePayload = PageAProgressPagePayload
  /\ durableReceipts \cap PageAProgressSnapshots = {}

  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ PageAProgressSnapshot(pendingCheckpoint) \notin durableReceipts
  /\ durableReceipts' =
       (durableReceipts \ ProgressSnapshots)
       \cup {PageAProgressSnapshot(pendingCheckpoint)}
  /\ UNCHANGED <<currentPage, cursor, pendingCheckpoint,
                 proposedContinuation, tokenHistory, accepted, evidence,
                 readiness, pagePayload, retries, committed, fresh, completions,
                 loopRejected, rejectedToken, unverifiedRejected,

                 rejectedObservation, checkpointRejected, rejectedCheckpoint,
                 childBatchRejected, rejectedValidChild, rejectedValidEvidence,
                 rejectedSecondSource, readinessAtChildRejection,
                 duplicateChildren, prior, processRunning>>

CrashProcess ==
  /\ processRunning
  /\ ( (committed = NoResult /\ completions = 0)
       \/ (committed = Completion /\ completions = 1)
       \/ (prior.result = Completion
           /\ loopRejected
           /\ committed = NoResult
           /\ fresh = NoResult
           /\ completions = 0
           /\ durableReceipts \cap CompletionReceipts # {})
       \/ (currentPage = PageB
           /\ pendingCheckpoint \in PageAProgressCheckpoints
           /\ ValidPlanCheckpoint(pendingCheckpoint)
           /\ accepted = {PageA}
           /\ PageAProgressSnapshot(pendingCheckpoint) \in durableReceipts)
       \/ (currentPage = PageC
           /\ pendingCheckpoint \in PageCProgressCheckpoints
           /\ pendingCheckpoint = PageCProgressCheckpoint
           /\ accepted = {PageA, PageB}
           /\ PageCProgressSnapshot \in durableReceipts) )
  /\ prior' = IF prior.result = Completion
                THEN prior ELSE NoPriorCompletion
  /\ processRunning' = FALSE
  /\ FreshProcessState
  /\ UNCHANGED durableReceipts

ReloadSession ==
  /\ ~processRunning
  /\ durableReceipts \cap CompletionReceipts # {}
  /\ durableReceipts \cap ProgressSnapshots = {}
  /\ \E receipt \in durableReceipts \cap CompletionReceipts :
       /\ prior' = receipt
       /\ ReloadedCompletionState(receipt)
  /\ processRunning' = TRUE
  /\ UNCHANGED durableReceipts

ReloadPageProgress(snapshot) ==
  /\ ~processRunning
  /\ snapshot \in durableReceipts \cap ProgressSnapshots
  /\ currentPage' = snapshot.page
  /\ cursor' = snapshot.cursor
  /\ pendingCheckpoint' = snapshot.pendingCheckpoint
  /\ proposedContinuation' = NoRejectedToken
  /\ pagePayload' = snapshot.pagePayload
  /\ tokenHistory' = snapshot.tokenHistory
  /\ accepted' = snapshot.accepted
  /\ evidence' = snapshot.evidence
  /\ fresh' = NoResult
  /\ completions' = 0
  /\ loopRejected' = FALSE
  /\ rejectedToken' = NoDigest
  /\ unverifiedRejected' = FALSE
  /\ rejectedObservation' = NoObservation
  /\ checkpointRejected' = FALSE
  /\ rejectedCheckpoint' = NoCheckpoint
  /\ childBatchRejected' = FALSE
  /\ rejectedValidChild' = NoChild
  /\ rejectedValidEvidence' = NoEvidence
  /\ rejectedSecondSource' = NoSource
  /\ readinessAtChildRejection' = InitialReadiness
  /\ duplicateChildren' = snapshot.duplicateChildren
  /\ readiness' = snapshot.readiness
  /\ retries' = snapshot.retries
  /\ committed' = NoResult
  /\ prior' = ReloadedPrior(snapshot.pendingCheckpoint, snapshot.payload,
                             snapshot.pagePayload, snapshot.evidence,
                             snapshot.readiness)
  /\ processRunning' = TRUE
  /\ UNCHANGED durableReceipts

ReloadFromSource ==
  /\ ~processRunning
  /\ durableReceipts = {}
  /\ prior' = ReloadedPrior(NoCheckpoint, SourceSnapshotPayload,
                             EmptyPagePayloads, InitialEvidence,
                             InitialReadiness)
  /\ processRunning' = TRUE
  /\ FreshProcessState
  /\ UNCHANGED durableReceipts

TerminalStutter ==

  /\ \/ unverifiedRejected
     \/ loopRejected
     \/ checkpointRejected
     \/ childBatchRejected
     \/ (pendingCheckpoint \in UnseenContinuationCheckpoints)
     \/ (prior.result = Completion)
  /\ UNCHANGED vars

Next ==
  IF ~processRunning
  THEN ReloadSession
       \/ (\E snapshot \in PageAProgressSnapshots :
            ReloadPageProgress(snapshot))
       \/ ReloadFromSource
  ELSE IF checkpointRejected
       THEN UNCHANGED vars
  ELSE
    \/ \E o \in Observations : RetryObservation(o)
    \/ \E o \in Observations : PartialObservation(o)
    \/ \E o \in Observations : VerifyObservation(o)
    \/ VerifySessionObservation
    \/ \E source \in Sources : VerifyChildSourceObservation(source)
    \/ \E p \in ActivePages : \E payload \in PagePayloads :
         RecordPagePayload(p, payload)
    \/ \E o \in Observations : RejectUnverified(o)

         \/ AcceptPageA
     \/ AcceptPageB
     \/ \E nextCheckpoint \in UnseenContinuationCheckpoints :
         AcceptNonterminalPageB(nextCheckpoint)
     \/ ObserveTerminalPageB
     \/ ObserveTerminalPageC
     \/ AcceptPageC
     \/ \E checkpoint \in ContinuationCheckpoints : ObserveContinuation(checkpoint)
    \/ RejectTokenLoop
    \/ \E c \in Children : \E source \in Sources :
         \E childEvidence \in EvidenceValues : UpdateChild(c, source, childEvidence)
    \/ \E c \in Children : \E source \in Sources :
         RejectWrongSourceChildUpdate(c, source)
    \/ \E child \in Children : \E childEvidence \in EvidenceValues :
         \E firstSource \in Sources : \E invalidSource \in Sources :
           RejectMixedChildBatch(child, childEvidence, firstSource, invalidSource)
     \/ PublishCompletion
     \/ BeginSubsequentSnapshot
     \/ PersistPageAProgress

     \/ PersistCompletionReceipt
    \/ CrashProcess
    \/ TerminalStutter

Spec == Init /\ [][Next]_vars


WrongSourceRejectionIntegrity ==
  (rejectedSecondSource # NoSource) =>
    /\ rejectedSecondSource = OtherSource
    /\ currentPage \in ActivePages
    /\ rejectedValidChild \in Children
    /\ rejectedValidEvidence = Verified
    /\ evidence[SessionObservation] = Verified
    /\ evidence[SourceObservation(rejectedSecondSource)] = Verified
    /\ readiness = readinessAtChildRejection
    /\ readinessAtChildRejection[rejectedValidChild] # Ready
    /\ committed = NoResult
    /\ fresh = NoResult
    /\ completions = 0

CompletionReceiptSourceIntegrity ==
  /\ \A receipt \in durableReceipts \cap CompletionReceipts :
       DOMAIN receipt.readiness = Children
  /\ (prior.result = Completion => DOMAIN prior.readiness = Children)

ReceiptIntegrity ==
  /\ (prior.result = Completion =>
       /\ prior.payload = ExpectedSnapshotPayload
       /\ prior.tokenHistory \in CompletionTokenHistories
       /\ prior.tokenDigest \in CompletionTokenDigests(prior.tokenHistory)
       /\ prior.pagePayload \in CompletionPagePayloadMaps
       /\ prior.evidence \in CompletionEvidenceMapsForDigest(prior.tokenDigest)
       /\ prior.readiness \in CompletionReadinessMaps
       /\ PriorCompletionReceipt)
  /\ (durableReceipts \cap CompletionReceipts # {} =>
       \A receipt \in durableReceipts \cap CompletionReceipts :
         /\ receipt.payload = ExpectedSnapshotPayload
         /\ receipt.tokenHistory \in CompletionTokenHistories
         /\ receipt.tokenDigest \in CompletionTokenDigests(receipt.tokenHistory)
         /\ receipt.pagePayload \in CompletionPagePayloadMaps
         /\ receipt.evidence \in CompletionEvidenceMapsForDigest(receipt.tokenDigest)
         /\ receipt.readiness \in CompletionReadinessMaps)
  /\ (prior.result = Completion =>
       /\ prior.pagePayload \in CompletionPagePayloadMaps
       /\ prior.evidence \in CompletionEvidenceMapsForDigest(prior.tokenDigest)
       /\ prior.readiness \in CompletionReadinessMaps)
  /\ (prior.result = NoResult =>
       /\ prior.tokenHistory \in SUBSET Digests
       /\ prior.pagePayload \in [ActivePages -> PagePayloads \cup {NoPayload}]
       /\ prior.evidence \in [Observations -> EvidenceValues]
       /\ prior.readiness \in [Children -> ChildStates])
  /\ (prior.result = NoResult /\ ~prior.progressReloaded =>
       prior = NoPriorCompletion)
       /\ (prior.progressReloaded =>
       /\ (prior.progressCheckpoint = NoCheckpoint
            \/ prior.progressCheckpoint \in PageAProgressCheckpoints
            \/ prior.progressCheckpoint \in PageCProgressCheckpoints)
       /\ (prior.progressCheckpoint = NoCheckpoint
            \/ (ProgressSnapshot(prior.progressCheckpoint)
                 \in durableReceipts
                /\ (prior.result = Completion =>
                     /\ prior.payload = ExpectedSnapshotPayload
                     /\ PriorCompletionReceipt)
                /\ (prior.result = NoResult =>
                     prior.payload = IF prior.progressCheckpoint
                                       \in PageCProgressCheckpoints
                                     THEN PageABProgressPayload
                                     ELSE PageAProgressPayload))
            \/ (prior.progressCheckpoint = CheckpointA
                /\ PageCProgressSnapshot \in durableReceipts)
            \/ (currentPage = NoPage
                /\ committed = Completion
                /\ durableReceipts \cap CompletionReceipts # {})))
  /\ (prior.progressReloaded /\ prior.result = Completion =>
       /\ (prior.progressCheckpoint = NoCheckpoint
           \/ prior.progressCheckpoint \in PageAProgressCheckpoints
           \/ prior.progressCheckpoint = PageCProgressCheckpoint)
       /\ prior.payload = ExpectedSnapshotPayload
       /\ PriorCompletionReceipt)
  /\ (processRunning = FALSE =>
       prior = NoPriorCompletion
       \/ (prior.result = Completion /\ PriorCompletionReceipt))

CompletionReadinessIntegrity ==
  /\ (committed = Completion => readiness \in CompletionReadinessMaps)
  /\ (prior.result = Completion => prior.readiness \in CompletionReadinessMaps)
  /\ \A receipt \in durableReceipts \cap CompletionReceipts :
       receipt.readiness \in CompletionReadinessMaps

TypeInvariant ==
  /\ currentPage \in ActivePages \cup {NoPage}
  /\ NoCheckpoint.tokenType = "None"
  /\ NoCheckpoint.token.tokenType = "None"
  /\ NoRejectedToken.tokenType = "None"
  /\ NoContinuation.tokenType = "None"
  /\ NoDigest = [digestState |-> "Absent", digestType |-> "None", value |-> "None"]
  /\ \A checkpoint \in ContinuationCheckpoints :
       checkpoint.tokenType = checkpoint.token.tokenType
  /\ EmptyTokenCheckpoint.tokenType = EmptyTokenCheckpoint.token.tokenType
  /\ cursor \in {NoCursor, CursorA, CursorNext}
  /\ pendingCheckpoint \in CheckpointInputs \cup {NoCheckpoint}
  /\ (proposedContinuation = NoRejectedToken
      \/ proposedContinuation = NoContinuation
      \/ proposedContinuation \in ContinuationCheckpoints)
  /\ tokenHistory \subseteq Digests
  /\ accepted \subseteq ActivePages
  /\ evidence \in [Observations -> EvidenceValues]
  /\ readiness \in [ChildKeys -> ChildStates]
  /\ pagePayload \in [ActivePages -> PagePayloads \cup {NoPayload}]
  /\ retries \in [Observations -> 0..MaxRetry]



  /\ committed \in {NoResult, Completion}
  /\ fresh \in {NoResult, Completion}
  /\ completions \in 0..MaxCompletions
  /\ loopRejected \in BOOLEAN
  /\ rejectedToken \in Digests \cup {NoDigest}
  /\ unverifiedRejected \in BOOLEAN
  /\ rejectedObservation \in Observations \cup {NoObservation}
  /\ checkpointRejected \in BOOLEAN
  /\ rejectedCheckpoint \in CheckpointInputs \cup {NoCheckpoint}
  /\ childBatchRejected \in BOOLEAN
  /\ rejectedValidChild \in Children \cup {NoChild}
  /\ rejectedValidEvidence \in EvidenceValues \cup {NoEvidence}
  /\ rejectedSecondSource \in Sources \cup {NoSource}
  /\ readinessAtChildRejection \in [Children -> ChildStates]
  /\ duplicateChildren \subseteq Children
  /\ prior \in [result : {NoResult, Completion}, duplicateB : BOOLEAN,
                 progressReloaded : BOOLEAN,
                 progressCheckpoint : CheckpointInputs \cup {PageCProgressCheckpoint,
                   NoCheckpoint},
                 tokenDigest : Digests \cup {NoDigest},
                 tokenHistory : SUBSET Digests,
                 pagePayload : [ActivePages -> PagePayloads \cup {NoPayload}],
                 evidence : [Observations -> EvidenceValues],
                 readiness : [Children -> ChildStates],
                 payload : PayloadValues]
  /\ durableReceipts \subseteq CompletionReceipts \cup ProgressSnapshots
  /\ Cardinality(durableReceipts \cap ProgressSnapshots) <= 1
  /\ processRunning \in BOOLEAN

ContinuationPageCountBound ==
  /\ (pendingCheckpoint = NoCheckpoint
      \/ pendingCheckpoint.pages \in 1..MaxAcceptedPages)
  /\ (proposedContinuation \in ContinuationCheckpoints =>
       proposedContinuation.pages \in 1..MaxAcceptedPages)
  /\ Cardinality(accepted) <= MaxAcceptedPages

ContinuationPageIntegrity ==
  /\ (currentPage = PageC =>
       /\ ValidUnseenCheckpoint(pendingCheckpoint)
       /\ cursor = CursorNext
       /\ tokenHistory \in ThreePageTokenHistories
       /\ accepted = {PageA, PageB}
       /\ evidence[ObservationA] = Verified
       /\ evidence[ObservationB] = Verified
       /\ committed = NoResult
       /\ fresh = NoResult
       /\ completions = 0)
  /\ ((currentPage = NoPage
       /\ pendingCheckpoint = NoCheckpoint
       /\ tokenHistory \in ThreePageTokenHistories)
      => evidence[ObservationC] = Verified)

CompletionObservationIntegrity ==
  /\ (committed = Completion
      /\ tokenHistory \in ThreePageTokenHistories =>
       evidence[ObservationC] = Verified)
  /\ (prior.result = Completion
      /\ prior.tokenDigest = NextDigest =>
       prior.evidence[ObservationC] = Verified)
  /\ \A receipt \in durableReceipts \cap CompletionReceipts :
       receipt.tokenDigest = NextDigest =>
         receipt.evidence[ObservationC] = Verified

CursorHistory ==
  /\ (currentPage = PageA =>
       /\ cursor = NoCursor
       /\ pendingCheckpoint = NoCheckpoint
       /\ tokenHistory = {})
  /\ (currentPage = PageB /\ pendingCheckpoint \in
        {CheckpointA, CheckpointABoolean, CheckpointAString} =>
       /\ ValidPlanCheckpoint(pendingCheckpoint)
       /\ cursor = pendingCheckpoint.cursor
       /\ tokenHistory = {pendingCheckpoint.digest}
       /\ accepted = {PageA})
  /\ (currentPage = PageC =>
       /\ ValidUnseenCheckpoint(pendingCheckpoint)
       /\ cursor = CursorNext
       /\ tokenHistory \in ThreePageTokenHistories
       /\ accepted = {PageA, PageB}
       /\ \E checkpoint \in PageAProgressCheckpoints :
            ValidUnseenContinuation(pendingCheckpoint, checkpoint)
            /\ tokenHistory = {checkpoint.digest, NextDigest})
  /\ (currentPage = NoPage /\ pendingCheckpoint = NoCheckpoint =>
        /\ cursor = NoCursor
        /\ tokenHistory \in CompletionTokenHistories
        /\ (tokenHistory \in ThreePageTokenHistories =>
             accepted = {PageA, PageB, PageC})
        /\ (tokenHistory \notin ThreePageTokenHistories =>
             accepted = Pages))
  /\ (proposedContinuation = NoContinuation =>
       \/ /\ currentPage = PageB
          /\ pendingCheckpoint \in {CheckpointA, CheckpointABoolean, CheckpointAString}
       \/ /\ currentPage = PageC
          /\ pendingCheckpoint \in UnseenContinuationCheckpoints)
  /\ (cursor = CursorA =>
       tokenHistory \cap {TokenA, BooleanDigest, StringDigest} # {})
  /\ (cursor = CursorNext => NextDigest \in tokenHistory)
  /\ (proposedContinuation \in ContinuationCheckpoints =>
       /\ currentPage = PageB
       /\ pendingCheckpoint \in {CheckpointA, CheckpointABoolean, CheckpointAString}
       /\ ValidPlanCheckpoint(pendingCheckpoint)
       /\ ValidContinuation(proposedContinuation, pendingCheckpoint)
       /\ (proposedContinuation \in UnseenContinuationCheckpoints
           \/ proposedContinuation.digest \in tokenHistory))
  /\ Cardinality(tokenHistory) <= Cardinality(Digests)

AcceptedEvidence ==
  /\ \A p \in accepted : evidence[ObservationOf(p)] = Verified
  /\ (accepted # {} => evidence[SessionObservation] = Verified)
  /\ (unverifiedRejected =>
       accepted # (IF tokenHistory \in ThreePageTokenHistories
                   THEN {PageA, PageB, PageC} ELSE Pages))

RetryBudget ==
  /\ retries \in [Observations -> 0..MaxRetry]
  /\ (unverifiedRejected => retries[rejectedObservation] = 0)
  /\ (currentPage = NoPage =>
       retries = [o \in Observations |-> MaxRetry])

ChildReadiness ==
  duplicateChildren \subseteq {c \in Children : readiness[c] = Ready}

DuplicateChildIntegrity ==
  duplicateChildren \subseteq {c \in Children :
       readiness[c] = Ready
       /\ evidence[SessionObservation] = Verified}

PagePayloadParity ==
  /\ \A p \in accepted : pagePayload[p] \in PagePayloads
  /\ (currentPage = PageC =>
       /\ accepted = {PageA, PageB}
       /\ pagePayload[PageA] = PageAPayload
       /\ pagePayload[PageB] \in PageBPayloads
       /\ (pagePayload[PageC] = NoPayload
           \/ pagePayload[PageC] = PageCPayload)
       /\ ValidUnseenCheckpoint(pendingCheckpoint))
  /\ (currentPage = PageA =>
       /\ accepted = {}
       /\ (pagePayload[PageA] = NoPayload
           \/ pagePayload[PageA] = PageAPayload)
       /\ pagePayload[PageB] = NoPayload)
  /\ (currentPage = PageB =>
       /\ accepted = {PageA}
       /\ pagePayload[PageA] = PageAPayload
       /\ (pagePayload[PageB] \in PageBPayloads
           \/ pagePayload[PageB] = NoPayload))
  /\ (currentPage = NoPage /\ pendingCheckpoint = NoCheckpoint =>
       /\ accepted \in {Pages, {PageA, PageB, PageC}}
       /\ pagePayload[PageA] = PageAPayload
       /\ pagePayload[PageB] \in PageBPayloads
       /\ (accepted = Pages => pagePayload[PageC] = NoPayload)
       /\ (accepted = {PageA, PageB, PageC} =>
            pagePayload[PageC] = PageCPayload))
  /\ (committed = Completion =>
       MergedSnapshotPayload = ExpectedSnapshotPayload)
  /\ (completions = 1 => MergedSnapshotPayload = ExpectedSnapshotPayload)
  /\ (PageC \in accepted => pagePayload[PageC] = PageCPayload)

NonterminalCompletionExclusion ==
  pendingCheckpoint \in UnseenContinuationCheckpoints =>
    /\ currentPage = PageC
    /\ accepted = {PageA, PageB}
    /\ committed = NoResult
    /\ fresh = NoResult
    /\ completions = 0

NonterminalCursorRetention ==
  currentPage = PageC =>
    /\ ValidUnseenCheckpoint(pendingCheckpoint)
    /\ pendingCheckpoint.pages = 2
    /\ cursor = pendingCheckpoint.cursor
    /\ cursor = CursorNext
    /\ NextDigest \in tokenHistory
    /\ accepted = {PageA, PageB}
    /\ committed = NoResult
    /\ fresh = NoResult
    /\ completions = 0

PagePayloadEvidenceIntegrity ==
  \A p \in ActivePages : pagePayload[p] # NoPayload =>
    evidence[ObservationOf(p)] = Verified

SnapshotPayloadParityRejection ==
  /\ (currentPage = NoPage
      /\ accepted = Pages
      /\ pagePayload[PageA] = PageAPayload
      /\ pagePayload[PageB] \in PageBPayloads
      /\ MergedSnapshotPayload # ExpectedSnapshotPayload
      => /\ committed = NoResult
         /\ fresh = NoResult
         /\ completions = 0)

TwoPageCompletionIntegrity ==
  /\ (committed = Completion =>
       /\ currentPage = NoPage
       /\ pendingCheckpoint = NoCheckpoint
       /\ cursor = NoCursor
       /\ accepted = IF tokenHistory \in ThreePageTokenHistories
                      THEN {PageA, PageB, PageC} ELSE Pages
       /\ evidence[ObservationA] = Verified
       /\ evidence[ObservationB] = Verified
       /\ pagePayload = IF tokenHistory \in ThreePageTokenHistories
                          THEN ThreePagePayloads ELSE CompletedPagePayloads
       /\ MergedSnapshotPayload = ExpectedSnapshotPayload
       /\ ReadyChildren = Children
       /\ fresh = Completion
       /\ completions = 1)
  /\ (completions = 1 => committed = Completion)

LoopCheckpointIntegrity ==
  loopRejected =>
    /\ currentPage = PageB
    /\ pendingCheckpoint \in PageAProgressCheckpoints
    /\ cursor = pendingCheckpoint.cursor
    /\ accepted = {PageA}
    /\ tokenHistory = {pendingCheckpoint.digest}
    /\ proposedContinuation.digest = rejectedToken
    /\ committed = NoResult
    /\ fresh = NoResult
    /\ completions = 0

ChildObservationIntegrityWitness ==
  /\ currentPage = PageA
  /\ evidence = [o \in Observations |->
       IF o = ObservationA \/ o = SessionObservation
       THEN Verified ELSE Unknown]
  /\ readiness[ChildB] = Partial
  /\ duplicateChildren = {}
  /\ committed = NoResult
  /\ fresh = NoResult
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected

WrongSourceRejectionWitness ==
  /\ currentPage = PageA
  /\ evidence = [o \in Observations |->
       IF o = ObservationA \/ o = SessionObservation \/
          o = OtherSourceObservationKey
       THEN Verified ELSE Unknown]
  /\ childBatchRejected
  /\ rejectedValidChild = ChildB
  /\ rejectedValidEvidence = Verified
  /\ rejectedSecondSource = OtherSource
  /\ readinessAtChildRejection =
       [c \in Children |-> IF c = ChildB THEN Partial ELSE Pending]
  /\ readiness = readinessAtChildRejection
  /\ readinessAtChildRejection[ChildB] = Partial
  /\ evidence[ObservationB] = Unknown
  /\ evidence[OtherSourceObservationKey] = Verified
  /\ committed = NoResult
  /\ fresh = NoResult
  /\ ~unverifiedRejected
  /\ ~loopRejected
  /\ ~checkpointRejected

ChildBatchAtomicity ==
  /\ (childBatchRejected =>
       /\ rejectedValidChild \in Children
       /\ rejectedValidEvidence = Verified
       /\ rejectedSecondSource \in Sources \ {SessionSource}
       /\ readiness = readinessAtChildRejection
       /\ readinessAtChildRejection[rejectedValidChild] # Ready
       /\ committed = NoResult
       /\ fresh = NoResult
       /\ completions = 0)
  /\ (~childBatchRejected =>
       /\ rejectedValidChild = NoChild
       /\ rejectedValidEvidence = NoEvidence
       /\ rejectedSecondSource = NoSource
       /\ readinessAtChildRejection = InitialReadiness)

CheckpointRejection ==
  /\ (checkpointRejected =>
       /\ rejectedCheckpoint = EmptyTokenCheckpoint
       /\ rejectedCheckpoint.FieldOnePresent
       /\ rejectedCheckpoint.tokenPath = StringRequestPath
       /\ rejectedCheckpoint.tokenType = StringTokenType
        /\ rejectedCheckpoint.token = [tokenType |-> StringTokenType, value |-> ""]
       /\ committed = NoResult
       /\ fresh = NoResult
       /\ completions = 0)
  /\ (~checkpointRejected => rejectedCheckpoint = NoCheckpoint)

InvalidCheckpointAtomicity ==
  checkpointRejected =>
    /\ currentPage = PageA
    /\ cursor = NoCursor
    /\ pendingCheckpoint = NoCheckpoint
    /\ tokenHistory = {}
    /\ accepted = {}
    /\ evidence[ObservationA] = Verified
    /\ pagePayload = [p \in ActivePages |-> IF p = PageA THEN PageAPayload ELSE NoPayload]

CompletionGate ==
  /\ (committed = Completion =>
       /\ currentPage = NoPage
       /\ pendingCheckpoint = NoCheckpoint
       /\ accepted = IF tokenHistory \in ThreePageTokenHistories
                      THEN {PageA, PageB, PageC} ELSE Pages
       /\ ReadyChildren = Children
       /\ completions = 1)
  /\ (completions = 1 => committed = Completion)
  /\ (completions = 0 => committed = NoResult)
  /\ (fresh = Completion => committed = Completion)

LoopRejection ==
  /\ (loopRejected =>
       /\ rejectedToken = proposedContinuation.digest
       /\ rejectedToken \in tokenHistory
       /\ accepted = {PageA}
       /\ currentPage = PageB
       /\ committed = NoResult
       /\ fresh = NoResult
       /\ completions = 0)
  /\ ~(loopRejected /\ unverifiedRejected)

UnverifiedRejection ==
  /\ (unverifiedRejected =>
       /\ rejectedObservation \in Observations
       /\ evidence[rejectedObservation] \in {Unknown, Partial}
       /\ retries[rejectedObservation] = 0
       /\ \A o \in Observations \ {rejectedObservation} :
            retries[o] = MaxRetry
       /\ accepted # (IF tokenHistory \in ThreePageTokenHistories
                      THEN {PageA, PageB, PageC} ELSE Pages)
       /\ committed = NoResult
       /\ fresh = NoResult)
  /\ (~unverifiedRejected => rejectedObservation = NoObservation)

NoPartialPublication ==
  /\ (committed = Completion =>
       /\ accepted = IF tokenHistory \in ThreePageTokenHistories
                      THEN {PageA, PageB, PageC} ELSE Pages
       /\ ReadyChildren = Children
       /\ completions = 1)
  /\ (fresh = Completion =>
       /\ committed = Completion
       /\ completions = 1)
  /\ (completions = 0 =>
       /\ committed = NoResult
       /\ fresh = NoResult)
  /\ (loopRejected \/ unverifiedRejected \/ checkpointRejected \/ childBatchRejected =>
       /\ committed = NoResult
       /\ fresh = NoResult
       /\ completions = 0)

ProgressRecoveryIntegrity ==
  prior.progressReloaded

    /\ prior.progressCheckpoint \in PageAProgressCheckpoints
  => /\ (prior.result = NoResult =>
          prior.tokenDigest = prior.progressCheckpoint.digest)
     /\ (prior.result = NoResult
         => /\ prior.payload = PageAProgressPayload
            /\ (PageAProgressSnapshot(prior.progressCheckpoint) \in durableReceipts
                \/ (prior.progressCheckpoint = CheckpointA
                    /\ PageCProgressSnapshot \in durableReceipts)
                \/ (currentPage = NoPage
                    /\ committed = Completion
                    /\ durableReceipts \cap CompletionReceipts # {})))
     /\ (prior.result = Completion
         => /\ PriorCompletionReceipt
            /\ prior.payload = ExpectedSnapshotPayload)

PageAProgressCursorIntegrity ==
  prior.progressReloaded
    /\ prior.result = NoResult
    /\ prior.progressCheckpoint \in PageAProgressCheckpoints
    /\ currentPage = PageB
  => /\ PageAProgressSnapshot(prior.progressCheckpoint) \in durableReceipts
     /\ cursor = prior.progressCheckpoint.cursor
     /\ pendingCheckpoint = prior.progressCheckpoint
     /\ tokenHistory = {prior.progressCheckpoint.digest}
     /\ accepted = {PageA}
     /\ committed = NoResult
     /\ fresh = NoResult
     /\ completions = 0

PageCProgressRecoveryIntegrity ==
  /\ (prior.progressReloaded
       /\ prior.progressCheckpoint = CheckpointA
       /\ prior.result = NoResult
       /\ PageCProgressSnapshot \in durableReceipts
       => /\ prior.tokenDigest = TokenA
          /\ prior.tokenHistory = {TokenA}
          /\ prior.pagePayload = PageAProgressPagePayload
          /\ prior.evidence = PageAProgressEvidence
          /\ prior.readiness = InitialReadiness
          /\ prior.payload = PageAProgressPayload
          /\ (currentPage = PageC =>
               /\ pendingCheckpoint = PageCProgressCheckpoint
               /\ cursor = CursorNext
               /\ tokenHistory = {TokenA, NextDigest}
               /\ accepted = {PageA, PageB}
               /\ pagePayload[PageA] = PageAPayload
               /\ pagePayload[PageB] = PageBPayload
               /\ (pagePayload[PageC] = NoPayload
                   \/ pagePayload[PageC] = PageCPayload)
               /\ committed = NoResult
               /\ fresh = NoResult
               /\ completions = 0)
          /\ (currentPage = NoPage =>
               /\ pendingCheckpoint = NoCheckpoint
               /\ cursor = NoCursor
               /\ tokenHistory = {TokenA, NextDigest}
               /\ accepted = {PageA, PageB, PageC}
               /\ pagePayload = ThreePagePayloads
               /\ (committed = Completion
                   => /\ fresh = Completion
                      /\ completions = 1)
               /\ (committed = NoResult
                   => /\ fresh = NoResult
                      /\ completions = 0)))
  /\ (prior.progressReloaded
       /\ prior.progressCheckpoint = PageCProgressCheckpoint
       /\ prior.result = NoResult
       => /\ (PageCProgressSnapshot \in durableReceipts
              \/ (currentPage = NoPage
                  /\ committed = Completion
                  /\ durableReceipts \cap CompletionReceipts # {}))
          /\ prior.tokenDigest = NextDigest
          /\ prior.tokenHistory = {TokenA, NextDigest}
          /\ prior.pagePayload = CompletedPagePayloads
          /\ (PageCProgressSnapshot \in durableReceipts =>
               prior.payload = PageABProgressPayload))
  /\ (prior.progressReloaded
       /\ prior.progressCheckpoint = PageCProgressCheckpoint
       /\ currentPage = PageC
       => /\ PageCProgressSnapshot \in durableReceipts
          /\ pendingCheckpoint = PageCProgressCheckpoint
          /\ cursor = CursorNext
          /\ tokenHistory = {TokenA, NextDigest}
          /\ accepted = {PageA, PageB}
          /\ pagePayload[PageA] = PageAPayload
          /\ pagePayload[PageB] = PageBPayload
          /\ (pagePayload[PageC] = NoPayload
              \/ pagePayload[PageC] = PageCPayload)
          /\ committed = NoResult
          /\ fresh = NoResult
          /\ completions = 0)

SourceReplayIntegrity ==
  prior.progressReloaded
    /\ prior.progressCheckpoint = NoCheckpoint
    /\ prior.result = NoResult
  => /\ prior.tokenDigest = NoDigest
     /\ prior.payload = SourceSnapshotPayload
     /\ prior.pagePayload = EmptyPagePayloads
     /\ prior.evidence = InitialEvidence
     /\ prior.readiness = InitialReadiness




ResourceBounds ==
  /\ completions <= MaxCompletions
  /\ duplicateChildren \subseteq ChildKeys
  /\ Cardinality(tokenHistory) <= Cardinality(Digests)
  /\ Cardinality(accepted) <= Cardinality(ActivePages)
  /\ retries \in [Observations -> 0..MaxRetry]

InvalidPageBPayloads == PageBPayloads \ {PageBPayload}

PayloadParityRejectionWitness ==
  /\ currentPage = NoPage
  /\ accepted = Pages
  /\ pagePayload[PageA] = PageAPayload
  /\ pagePayload[PageB] \in InvalidPageBPayloads
  /\ pagePayload[PageC] = NoPayload
  /\ MergedSnapshotPayload # ExpectedSnapshotPayload
  /\ evidence[ObservationA] = Verified
  /\ evidence[ObservationB] = Verified
  /\ evidence[SessionObservation] = Verified
  /\ \A c \in Children : readiness[c] = Ready
  /\ ReadyChildren = Children
  /\ committed = NoResult
  /\ fresh = NoResult
  /\ completions = 0

BooleanHappyWitness ==
  /\ prior = NoPriorCompletion
  /\ currentPage = NoPage
  /\ cursor = NoCursor
  /\ pendingCheckpoint = NoCheckpoint
  /\ tokenHistory = {BooleanDigest}
  /\ accepted = Pages
  /\ evidence[ObservationA] = Verified
  /\ evidence[ObservationB] = Verified
  /\ pagePayload = CompletedPagePayloads
  /\ MergedSnapshotPayload = ExpectedSnapshotPayload
  /\ \A c \in Children : readiness[c] = Ready
  /\ ReadyChildren = Children
  /\ retries = [o \in Observations |-> MaxRetry]
  /\ committed = Completion
  /\ fresh = Completion
  /\ completions = 1
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ proposedContinuation = NoRejectedToken

StringHappyWitness ==
  /\ prior = NoPriorCompletion
  /\ currentPage = NoPage
  /\ cursor = NoCursor
  /\ pendingCheckpoint = NoCheckpoint
  /\ tokenHistory = {StringDigest}
  /\ accepted = Pages
  /\ evidence[ObservationA] = Verified
  /\ evidence[ObservationB] = Verified
  /\ pagePayload = CompletedPagePayloads
  /\ MergedSnapshotPayload = ExpectedSnapshotPayload
  /\ \A c \in Children : readiness[c] = Ready
  /\ ReadyChildren = Children
  /\ retries = [o \in Observations |-> MaxRetry]
  /\ committed = Completion
  /\ fresh = Completion
  /\ completions = 1
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ proposedContinuation = NoRejectedToken

HappyWitness ==
  /\ prior = NoPriorCompletion
  /\ currentPage = NoPage
  /\ cursor = NoCursor
  /\ pendingCheckpoint = NoCheckpoint
  /\ tokenHistory = {TokenA}
  /\ accepted = Pages
  /\ evidence[ObservationA] = Verified
  /\ evidence[ObservationB] = Verified
  /\ pagePayload = CompletedPagePayloads
  /\ MergedSnapshotPayload = ExpectedSnapshotPayload
  /\ \A c \in Children : readiness[c] = Ready
  /\ ReadyChildren = Children
  /\ retries = [o \in Observations |-> MaxRetry]
  /\ committed = Completion
  /\ fresh = Completion
  /\ completions = 1
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ proposedContinuation = NoRejectedToken

PageBLoopWitness ==
  /\ currentPage = PageB
  /\ cursor = CursorA
  /\ pendingCheckpoint \in {CheckpointA, CheckpointABoolean, CheckpointAString}
  /\ ValidPlanCheckpoint(pendingCheckpoint)
  /\ tokenHistory = {pendingCheckpoint.digest}
  /\ accepted = {PageA}
  /\ loopRejected
  /\ rejectedToken = pendingCheckpoint.digest
  /\ proposedContinuation \in ContinuationCheckpoints
  /\ proposedContinuation.digest = pendingCheckpoint.digest
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ committed = NoResult
  /\ fresh = NoResult
  /\ completions = 0

FailureWitness ==
  /\ PageBLoopWitness
  /\ prior.result = Completion
  /\ PriorCompletionReceipt
  /\ prior.payload = ExpectedSnapshotPayload
  /\ prior.pagePayload \in CompletionPagePayloadMaps
  /\ prior.evidence \in CompletionEvidenceMaps
  /\ prior.readiness \in CompletionReadinessMaps
  /\ rejectedToken = prior.tokenDigest

EdgeWitness ==
  /\ FailureWitness
  /\ prior.duplicateB

PriorCompletionFailureReceipt ==
  /\ (prior.result = Completion
       /\ (loopRejected \/ unverifiedRejected) =>
       /\ PriorCompletionReceipt
       /\ prior.payload = ExpectedSnapshotPayload)

PriorCompletionSessionIsolation ==
  /\ (prior.result = Completion /\ currentPage # NoPage =>
       /\ committed = NoResult
       /\ fresh = NoResult
       /\ completions = 0)
PreCompletionLoopWitness ==
  /\ PageBLoopWitness
  /\ prior = NoPriorCompletion

BooleanLoopWitness ==
  /\ PageBLoopWitness
  /\ pendingCheckpoint = CheckpointABoolean
  /\ proposedContinuation = CheckpointBBoolean
  /\ prior = NoPriorCompletion

IntegerLoopWitness ==
  /\ PageBLoopWitness
  /\ pendingCheckpoint = CheckpointA
  /\ proposedContinuation = CheckpointB
  /\ prior = NoPriorCompletion

StringLoopWitness ==
  /\ PageBLoopWitness
  /\ pendingCheckpoint = CheckpointAString
  /\ proposedContinuation = CheckpointBString
  /\ prior = NoPriorCompletion

RepeatedIntegerLoopWitness ==
  /\ PageBLoopWitness
  /\ pendingCheckpoint = CheckpointA
  /\ proposedContinuation = CheckpointB
  /\ prior.result = Completion

RepeatedBooleanLoopWitness ==
  /\ PageBLoopWitness
  /\ pendingCheckpoint = CheckpointABoolean
  /\ proposedContinuation = CheckpointBBoolean
  /\ prior.result = Completion

RepeatedStringLoopWitness ==
  /\ PageBLoopWitness
  /\ pendingCheckpoint = CheckpointAString
  /\ proposedContinuation = CheckpointBString
  /\ prior.result = Completion

FreshIntegerCheckpointWitness ==
  /\ prior.result = Completion
  /\ currentPage = PageB
  /\ cursor = CursorA
  /\ pendingCheckpoint = CheckpointA
  /\ ValidPlanCheckpoint(pendingCheckpoint)
  /\ tokenHistory = {TokenA}
  /\ accepted = {PageA}

FreshBooleanCheckpointWitness ==
  /\ prior.result = Completion
  /\ currentPage = PageB
  /\ cursor = CursorA
  /\ pendingCheckpoint = CheckpointABoolean
  /\ ValidPlanCheckpoint(pendingCheckpoint)
  /\ tokenHistory = {BooleanDigest}
  /\ accepted = {PageA}

FreshStringCheckpointWitness ==
  /\ prior.result = Completion
  /\ currentPage = PageB
  /\ cursor = CursorA
  /\ pendingCheckpoint = CheckpointAString
  /\ ValidPlanCheckpoint(pendingCheckpoint)
  /\ tokenHistory = {StringDigest}
  /\ accepted = {PageA}

PageAProgressReloadWitness ==
  /\ processRunning
  /\ prior.progressReloaded
  /\ prior.progressCheckpoint \in PageAProgressCheckpoints
  /\ prior.tokenHistory = {prior.progressCheckpoint.digest}
  /\ PageAProgressSnapshot(prior.progressCheckpoint) \in durableReceipts
  /\ prior.payload = PageAProgressPayload
  /\ currentPage = PageB
  /\ cursor = prior.progressCheckpoint.cursor
  /\ pendingCheckpoint = prior.progressCheckpoint
  /\ tokenHistory = {prior.progressCheckpoint.digest}
  /\ accepted = {PageA}
  /\ evidence[ObservationA] = Verified
  /\ evidence[ObservationB] = Unknown
  /\ readiness = InitialReadiness
  /\ retries = InitialRetries
  /\ committed = NoResult
  /\ fresh = NoResult
  /\ completions = 0
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected

SourceReplayWitness ==

  /\ processRunning
  /\ prior.result = NoResult
  /\ prior.progressReloaded
  /\ prior.progressCheckpoint = NoCheckpoint
  /\ prior.payload = SourceSnapshotPayload
  /\ durableReceipts = {}
  /\ currentPage = PageA
  /\ cursor = NoCursor
  /\ pendingCheckpoint = NoCheckpoint
  /\ tokenHistory = {}
  /\ accepted = {}
  /\ evidence = InitialEvidence
  /\ readiness = InitialReadiness
  /\ pagePayload = EmptyPagePayloads
  /\ retries = InitialRetries
  /\ committed = NoResult

  /\ fresh = NoResult

  /\ completions = 0
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected

ProgressRecoveryWitness ==
  PageAProgressReloadWitness \/ SourceReplayWitness

RecoveryWitness ==
  /\ processRunning
  /\ prior.result = Completion
  /\ ~prior.progressReloaded
  /\ prior.progressCheckpoint = NoCheckpoint
  /\ prior \in durableReceipts \cap CompletionReceipts
  /\ prior.tokenHistory \in {{TokenA}, {BooleanDigest}, {StringDigest}}
  /\ prior.tokenDigest \in InitialContinuationDigests
  /\ tokenHistory = prior.tokenHistory
  /\ accepted = Pages
  /\ currentPage = NoPage
  /\ cursor = NoCursor
  /\ pendingCheckpoint = NoCheckpoint
  /\ evidence[ObservationA] = Verified
  /\ evidence[ObservationB] = Verified
  /\ evidence[SessionObservation] = Verified
  /\ evidence[ObservationC] = Unknown
  /\ ReadyChildren = Children
  /\ pagePayload = prior.pagePayload
  /\ pagePayload[PageC] = NoPayload
  /\ MergedSnapshotPayload = ExpectedSnapshotPayload
  /\ committed = Completion
  /\ fresh = Completion
  /\ completions = 1
  /\ prior.duplicateB = (ChildB \in duplicateChildren)
  /\ prior.payload = ExpectedSnapshotPayload
  /\ retries = [o \in Observations |-> MaxRetry]
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ proposedContinuation = NoRejectedToken


BatchWitness ==
  /\ childBatchRejected
  /\ rejectedValidChild \in Children
  /\ rejectedValidEvidence = Verified
  /\ rejectedSecondSource \in Sources \ {SessionSource}
  /\ readiness = readinessAtChildRejection
  /\ readinessAtChildRejection[rejectedValidChild] # Ready

InvalidCheckpointWitness ==
  /\ checkpointRejected
  /\ rejectedCheckpoint = EmptyTokenCheckpoint
  /\ currentPage = PageA
  /\ cursor = NoCursor
  /\ pendingCheckpoint = NoCheckpoint
  /\ tokenHistory = {}
  /\ accepted = {}
  /\ pagePayload[PageA] = PageAPayload
  /\ pagePayload[PageB] = NoPayload
  /\ committed = NoResult
  /\ fresh = NoResult
  /\ completions = 0

UnverifiedWitness ==
  /\ unverifiedRejected
  /\ prior.result = Completion
  /\ rejectedObservation \in Observations
  /\ evidence[rejectedObservation] \in {Unknown, Partial}
  /\ retries[rejectedObservation] = 0
  /\ \A o \in Observations \ {rejectedObservation} :
       retries[o] = MaxRetry
  /\ accepted # (IF tokenHistory \in ThreePageTokenHistories
                 THEN {PageA, PageB, PageC} ELSE Pages)
  /\ committed = NoResult
  /\ fresh = NoResult
  /\ completions = 0

ReachedHappy == HappyWitness
ReachedPayloadParityRejection == PayloadParityRejectionWitness
ReachedChildObservation == ChildObservationIntegrityWitness
ReachedWrongSourceRejection == WrongSourceRejectionWitness

ReachedFailure == FailureWitness

ReachedEdge == EdgeWitness
ReachedBatch == BatchWitness
ReachedBooleanHappy == BooleanHappyWitness
ReachedBooleanLoop == BooleanLoopWitness
ReachedStringHappy == StringHappyWitness
ReachedIntegerLoop == IntegerLoopWitness
ReachedStringLoop == StringLoopWitness
ReachedPreCompletionLoop == PreCompletionLoopWitness
ReachedRepeatedIntegerLoop == RepeatedIntegerLoopWitness
ReachedRepeatedBooleanLoop == RepeatedBooleanLoopWitness
ReachedRepeatedStringLoop == RepeatedStringLoopWitness
ReachedFreshIntegerCheckpoint == FreshIntegerCheckpointWitness
ReachedFreshBooleanCheckpoint == FreshBooleanCheckpointWitness
ReachedFreshStringCheckpoint == FreshStringCheckpointWitness
ReachedRecovery == RecoveryWitness
ReachedProgressRecovery == ProgressRecoveryWitness
ReachedPageAProgressReload == PageAProgressReloadWitness
ReachedSourceReplay == SourceReplayWitness
ReachedUnverified == UnverifiedWitness

NonterminalPageBWitness ==
  /\ currentPage = PageC
  /\ ValidUnseenCheckpoint(pendingCheckpoint)
  /\ cursor = CursorNext
  /\ tokenHistory \in ThreePageTokenHistories
  /\ accepted = {PageA, PageB}
  /\ evidence[ObservationA] = Verified
  /\ evidence[ObservationB] = Verified
  /\ evidence[ObservationC] = Unknown
  /\ pagePayload = CompletedPagePayloads
  /\ pagePayload[PageC] = NoPayload
  /\ MergedSnapshotPayload = ExpectedSnapshotPayload
  /\ retries = [o \in Observations |-> MaxRetry]
  /\ committed = NoResult
  /\ fresh = NoResult
  /\ completions = 0
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ proposedContinuation = NoRejectedToken


NonterminalPageBContinuationWitness(checkpoint) ==
  /\ currentPage = PageC
  /\ pendingCheckpoint = checkpoint
  /\ ValidUnseenCheckpoint(checkpoint)
  /\ cursor = CursorNext
  /\ \E sourceCheckpoint \in PageAProgressCheckpoints :
       ValidUnseenContinuation(checkpoint, sourceCheckpoint)
       /\ tokenHistory = {sourceCheckpoint.digest, NextDigest}
  /\ accepted = {PageA, PageB}
  /\ evidence[ObservationA] = Verified
  /\ evidence[ObservationB] = Verified
  /\ pagePayload[PageA] = PageAPayload
  /\ pagePayload[PageB] \in PageBPayloads
  /\ pagePayload[PageC] = NoPayload
  /\ MergedSnapshotPayload = ExpectedSnapshotPayload
  /\ retries = InitialRetries
  /\ committed = NoResult
  /\ fresh = NoResult
  /\ completions = 0
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected
  /\ proposedContinuation = NoRejectedToken

NonterminalBooleanPageBWitness ==
  /\ NonterminalPageBContinuationWitness(CheckpointBUnseenBoolean)
NonterminalStringPageBWitness ==
  /\ NonterminalPageBContinuationWitness(CheckpointBUnseenString)
ReachedNonterminalBooleanPageB == NonterminalBooleanPageBWitness
ReachedNonterminalStringPageB == NonterminalStringPageBWitness
NotReachedNonterminalBooleanPageB == ~ReachedNonterminalBooleanPageB
NotReachedNonterminalStringPageB == ~ReachedNonterminalStringPageB
ReachedNonterminalPageB == NonterminalPageBWitness
NotReachedNonterminalPageB == ~ReachedNonterminalPageB
NonterminalPageBStateIntegrity ==
  currentPage = PageC =>
    /\ ValidUnseenCheckpoint(pendingCheckpoint)
    /\ pendingCheckpoint.pages = 2
    /\ cursor = pendingCheckpoint.cursor
    /\ cursor = CursorNext
    /\ \E checkpoint \in PageAProgressCheckpoints :
         ValidUnseenContinuation(pendingCheckpoint, checkpoint)
         /\ tokenHistory = {checkpoint.digest, NextDigest}
    /\ accepted = {PageA, PageB}
    /\ evidence[ObservationA] = Verified
    /\ evidence[ObservationB] = Verified
    /\ pagePayload[PageA] = PageAPayload
    /\ pagePayload[PageB] \in PageBPayloads
    /\ committed = NoResult
    /\ fresh = NoResult
    /\ completions = 0
NonterminalCompletionWitness ==
  /\ currentPage = NoPage
  /\ pendingCheckpoint = NoCheckpoint
  /\ cursor = NoCursor
  /\ tokenHistory \in ThreePageTokenHistories
  /\ accepted = {PageA, PageB, PageC}
  /\ evidence[ObservationA] = Verified
  /\ evidence[ObservationB] = Verified
  /\ evidence[ObservationC] = Verified
  /\ pagePayload = ThreePagePayloads
  /\ MergedSnapshotPayload = ExpectedSnapshotPayload
  /\ ReadyChildren = Children
  /\ committed = Completion
  /\ fresh = Completion
  /\ completions = 1
  /\ ~loopRejected
  /\ ~unverifiedRejected
  /\ ~checkpointRejected
  /\ ~childBatchRejected

ReachedNonterminalCompletion == NonterminalCompletionWitness
ThreePageCompletionIntegrity ==
  committed = Completion /\ tokenHistory \in ThreePageTokenHistories =>
    /\ currentPage = NoPage
    /\ pendingCheckpoint = NoCheckpoint
    /\ cursor = NoCursor
    /\ accepted = {PageA, PageB, PageC}
    /\ evidence[ObservationA] = Verified
    /\ evidence[ObservationB] = Verified
    /\ evidence[ObservationC] = Verified
    /\ pagePayload[PageA] = PageAPayload
    /\ pagePayload[PageB] \in PageBPayloads
    /\ pagePayload[PageC] = PageCPayload
    /\ ReadyChildren = Children
    /\ fresh = Completion
    /\ completions = 1

ThreePageReceiptRecoveryIntegrity ==
  /\ (prior.result = Completion /\ prior.tokenDigest = NextDigest =>
       /\ PriorCompletionReceipt
       /\ prior.tokenHistory \in ThreePageTokenHistories
       /\ NextDigest \in prior.tokenHistory
       /\ prior.pagePayload = ThreePagePayloads
       /\ prior.payload = ExpectedSnapshotPayload
       /\ prior.evidence[ObservationC] = Verified
       /\ prior.readiness \in CompletionReadinessMaps)

NotReachedNonterminalCompletion == ~ReachedNonterminalCompletion
NonterminalCompletionIntegrity ==
  committed = Completion /\ tokenHistory \in ThreePageTokenHistories =>
    /\ currentPage = NoPage
    /\ pendingCheckpoint = NoCheckpoint
    /\ cursor = NoCursor
    /\ accepted = {PageA, PageB, PageC}
    /\ pagePayload = ThreePagePayloads
    /\ evidence[ObservationC] = Verified
    /\ MergedSnapshotPayload = ExpectedSnapshotPayload
    /\ ReadyChildren = Children
    /\ fresh = Completion
    /\ completions = 1

ReachedInvalidCheckpoint == InvalidCheckpointWitness
NotReachedInvalidCheckpoint == ~ReachedInvalidCheckpoint

NotReachedHappy == ~ReachedHappy
NotReachedPayloadParityRejection == ~ReachedPayloadParityRejection
NotReachedChildObservation == ~ReachedChildObservation
NotReachedWrongSourceRejection == ~ReachedWrongSourceRejection

NotReachedFailure == ~ReachedFailure

NotReachedEdge == ~ReachedEdge
NotReachedBatch == ~ReachedBatch
NotReachedBooleanHappy == ~ReachedBooleanHappy
NotReachedBooleanLoop == ~ReachedBooleanLoop
NotReachedStringHappy == ~ReachedStringHappy
NotReachedIntegerLoop == ~ReachedIntegerLoop
NotReachedStringLoop == ~ReachedStringLoop
NotReachedPreCompletionLoop == ~ReachedPreCompletionLoop
NotReachedRepeatedIntegerLoop == ~ReachedRepeatedIntegerLoop
NotReachedRepeatedBooleanLoop == ~ReachedRepeatedBooleanLoop
NotReachedRepeatedStringLoop == ~ReachedRepeatedStringLoop
NotReachedFreshIntegerCheckpoint == ~ReachedFreshIntegerCheckpoint
NotReachedFreshBooleanCheckpoint == ~ReachedFreshBooleanCheckpoint
NotReachedFreshStringCheckpoint == ~ReachedFreshStringCheckpoint
NotReachedRecovery == ~ReachedRecovery
NotReachedProgressRecovery == ~ReachedProgressRecovery
NotReachedPageAProgressReload == ~ReachedPageAProgressReload
NotReachedSourceReplay == ~ReachedSourceReplay
NotReachedUnverified == ~ReachedUnverified

ReloadedReceiptWitness ==
  /\ processRunning
  /\ prior.result = Completion
  /\ ~prior.progressReloaded
  /\ prior.progressCheckpoint = NoCheckpoint
  /\ prior \in durableReceipts \cap CompletionReceipts
  /\ prior.payload = ExpectedSnapshotPayload
  /\ prior.readiness \in CompletionReadinessMaps
  /\ tokenHistory = prior.tokenHistory
  /\ accepted = IF tokenHistory \in ThreePageTokenHistories
                  THEN {PageA, PageB, PageC} ELSE Pages
  /\ currentPage = NoPage
  /\ pendingCheckpoint = NoCheckpoint
  /\ cursor = NoCursor
  /\ pagePayload = prior.pagePayload
  /\ evidence = prior.evidence
  /\ readiness = prior.readiness
  /\ committed = Completion
  /\ fresh = Completion
  /\ completions = 1

ReloadedNonterminalReceiptWitness ==
  /\ ReloadedReceiptWitness
  /\ prior.tokenDigest = NextDigest
  /\ prior.tokenHistory \in ThreePageTokenHistories
  /\ accepted = {PageA, PageB, PageC}
  /\ evidence[ObservationC] = Verified
  /\ pagePayload = ThreePagePayloads
ReachedReloadedNonterminalReceipt == ReloadedNonterminalReceiptWitness
NotReachedReloadedNonterminalReceipt == ~ReachedReloadedNonterminalReceipt

PageCProgressReloadWitness ==
  /\ processRunning
  /\ currentPage = PageC
  /\ pendingCheckpoint = PageCProgressCheckpoint
  /\ PageCProgressSnapshot \in durableReceipts
  /\ prior.progressReloaded
  /\ prior.progressCheckpoint = PageCProgressCheckpoint
  /\ (prior.result = NoResult =>
       /\ prior.payload = PageABProgressPayload
       /\ prior.tokenDigest = NextDigest
       /\ prior.tokenHistory = {TokenA, NextDigest}
       /\ prior.pagePayload = CompletedPagePayloads)
  /\ (prior.result = Completion =>
       /\ prior.payload = ExpectedSnapshotPayload
       /\ PriorCompletionReceipt)
  /\ cursor = CursorNext
  /\ tokenHistory = {TokenA, NextDigest}
  /\ accepted = {PageA, PageB}
  /\ evidence = PageCProgressEvidence
  /\ retries = InitialRetries
  /\ readiness = InitialReadiness
  /\ pagePayload = CompletedPagePayloads
  /\ committed = NoResult
  /\ fresh = NoResult
  /\ completions = 0
ReachedPageCProgressReload == PageCProgressReloadWitness
NotReachedPageCProgressReload == ~ReachedPageCProgressReload

ReachedReloadedReceipt == ReloadedReceiptWitness
NotReachedReloadedReceipt == ~ReachedReloadedReceipt

PageAProgressStep ==
  \/ VerifySessionObservation
  \/ \E o \in Observations : RetryObservation(o)
  \/ \E o \in Observations : PartialObservation(o)
  \/ \E o \in Observations : VerifyObservation(o)
  \/ \E p \in Pages : \E payload \in PagePayloads :
       RecordPagePayload(p, payload)
  \/ AcceptPageA
  \/ AcceptPageABoolean
  \/ AcceptPageAString

ProgressRecoveryStep == PageAProgressStep
PageAProgressNext ==
  PageAProgressStep \/ PersistPageAProgress \/ CrashProcess
  \/ (\E snapshot \in PageAProgressSnapshots : ReloadPageProgress(snapshot))
  \/ TerminalStutter

ProgressRecoveryNext ==
  ProgressRecoveryStep \/ PersistPageAProgress \/ CrashProcess
  \/ (\E snapshot \in PageAProgressSnapshots : ReloadPageProgress(snapshot))
  \/ ReloadFromSource \/ TerminalStutter

SourceReplayStep ==
  \/ VerifySessionObservation
  \/ \E o \in Observations : RetryObservation(o)
  \/ \E o \in Observations : PartialObservation(o)
  \/ \E o \in Observations : VerifyObservation(o)
  \/ \E source \in Sources : VerifyChildSourceObservation(source)
  \/ \E p \in Pages : \E payload \in PagePayloads :
       RecordPagePayload(p, payload)
  \/ AcceptPageA
  \/ AcceptPageABoolean
  \/ AcceptPageAString
  \/ \E c \in Children : \E source \in Sources :
       \E childEvidence \in EvidenceValues : UpdateChild(c, source, childEvidence)

SourceReplayNext ==
  SourceReplayStep \/ CrashProcess \/ ReloadFromSource \/ TerminalStutter

ReceiptRecoveryStep ==
  \/ \E p \in ActivePages : \E payload \in PagePayloads :
       RecordPagePayload(p, payload)
  \/ \E o \in Observations : RetryObservation(o)
  \/ \E o \in Observations : PartialObservation(o)
  \/ \E o \in Observations : VerifyObservation(o)
  \/ VerifySessionObservation
  \/ \E source \in Sources : VerifyChildSourceObservation(source)
  \/ AcceptPageA
  \/ AcceptPageABoolean
  \/ AcceptPageAString
  \/ AcceptPageB
  \/ \E checkpoint \in UnseenContinuationCheckpoints :
       AcceptNonterminalPageB(checkpoint)
  \/ ObserveTerminalPageB
  \/ ObserveTerminalPageC
  \/ AcceptPageC
  \/ \E checkpoint \in ContinuationCheckpoints : ObserveContinuation(checkpoint)
  \/ \E c \in Children : \E source \in Sources :
       \E childEvidence \in EvidenceValues : UpdateChild(c, source, childEvidence)
  \/ PublishCompletion
  \/ PersistCompletionReceipt
  \/ BeginSubsequentSnapshot

CrashAfterDurableCompletion ==
  /\ processRunning
  /\ committed = Completion
  /\ completions = 1
  /\ durableReceipts \cap CompletionReceipts # {}
  /\ prior' = IF prior.result = Completion
                THEN prior ELSE NoPriorCompletion
  /\ processRunning' = FALSE
  /\ FreshProcessState
  /\ UNCHANGED durableReceipts

PageAProgressReloadNext ==
  PageAProgressStep \/ PersistPageAProgress \/ CrashProcess
  \/ (\E snapshot \in PageAProgressSnapshots : ReloadPageProgress(snapshot))
  \/ TerminalStutter

ReceiptRecoveryNext ==
  ReceiptRecoveryStep \/ CrashProcess \/ CrashAfterDurableCompletion \/ ReloadSession
  \/ (\E snapshot \in PageAProgressSnapshots : ReloadPageProgress(snapshot))
  \/ ReloadFromSource \/ TerminalStutter

PageAProgressReloadRecoverySpec ==
  Init /\ [][PageAProgressReloadNext]_vars

ProgressRecoverySpec ==
  Init /\ [][ProgressRecoveryNext]_vars

SourceReplayRecoverySpec ==
  Init /\ [][SourceReplayNext]_vars

ReloadedReceiptRecoverySpec ==
  Init /\ [][ReceiptRecoveryNext]_vars

RetainPriorCompletion ==
  /\ [](prior.result = Completion =>
       /\ PriorCompletionReceipt
       /\ prior.payload = ExpectedSnapshotPayload)
  /\ [][durableReceipts \cap CompletionReceipts
       \subseteq durableReceipts' \cap CompletionReceipts]_vars

Safety ==
  /\ TypeInvariant
  /\ ReceiptIntegrity
  /\ CompletionReadinessIntegrity
  /\ CompletionReceiptSourceIntegrity
  /\ WrongSourceRejectionIntegrity
  /\ CursorHistory
  /\ (currentPage = PageB /\ pendingCheckpoint \in
        {CheckpointA, CheckpointABoolean, CheckpointAString} =>
       ValidPlanCheckpoint(pendingCheckpoint))
  /\ (proposedContinuation \in ContinuationCheckpoints =>
       /\ pendingCheckpoint \in {CheckpointA, CheckpointABoolean, CheckpointAString}
       /\ ValidContinuation(proposedContinuation, pendingCheckpoint))
  /\ AcceptedEvidence
  /\ RetryBudget
  /\ ChildReadiness
  /\ DuplicateChildIntegrity
  /\ ChildEvidenceLinked
  /\ ChildObservationIntegrity
  /\ ChildSourceIntegrity
  /\ WrongSourceRejectionIntegrity
  /\ CompletionObservationIntegrity
  /\ ChildEvidenceLinked
  /\ ChildObservationIntegrity
  /\ ContinuationPageIntegrity
  /\ PagePayloadParity
  /\ PagePayloadEvidenceIntegrity
  /\ SnapshotPayloadParityRejection
  /\ TwoPageCompletionIntegrity
  /\ NonterminalCompletionExclusion
  /\ NonterminalCursorRetention
  /\ NonterminalPageBStateIntegrity
  /\ NonterminalCompletionIntegrity
  /\ ThreePageCompletionIntegrity
  /\ ThreePageReceiptRecoveryIntegrity
  /\ LoopCheckpointIntegrity
  /\ ChildBatchAtomicity
  /\ CheckpointRejection
  /\ CompletionGate
  /\ LoopRejection
  /\ UnverifiedRejection
  /\ NoPartialPublication
  /\ PriorCompletionFailureReceipt
  /\ PriorCompletionSessionIsolation
  /\ ProgressRecoveryIntegrity
  /\ PageAProgressCursorIntegrity
  /\ PageCProgressRecoveryIntegrity
  /\ SourceReplayIntegrity
  /\ ResourceBounds
  /\ ContinuationPageCountBound

TwoPageFinishedStutter ==
  /\ committed = Completion
  /\ currentPage = NoPage
  /\ UNCHANGED vars

TwoPageSafetyStep ==
  \/ VerifyObservation(ObservationA)
  \/ VerifyObservation(ObservationB)
  \/ VerifySessionObservation
  \/ RetryObservation(ObservationA)
  \/ RetryObservation(ObservationB)
  \/ PartialObservation(ObservationA)
  \/ PartialObservation(ObservationB)
  \/ RecordPagePayload(PageA, PageAPayload)
  \/ RecordPagePayload(PageB, PageBPayload)
  \/ AcceptPageA
  \/ ObserveContinuation(CheckpointB)
  \/ ObserveContinuation(CheckpointBBoolean)
  \/ ObserveContinuation(CheckpointBString)
  \/ RejectTokenLoop
  \/ RejectInvalidCheckpointOnPageA
  \/ ObserveTerminalPageB
  \/ AcceptPageB
  \/ UpdateChild(ChildA, SessionSource, Verified)
  \/ UpdateChild(ChildB, SessionSource, Verified)
  \/ PublishCompletion
  \/ TerminalStutter

TwoPageSafetyNext ==
  IF ~processRunning
  THEN ReloadFromSource
  ELSE IF prior.result = Completion
       THEN TerminalStutter
       ELSE IF committed = Completion
       THEN TwoPageFinishedStutter
       ELSE IF checkpointRejected
       THEN TerminalStutter
       ELSE TwoPageSafetyStep

PayloadParitySafetyNext ==
  TwoPageSafetyNext
  \/ \E payload \in InvalidPageBPayloads :
       RecordPagePayload(PageB, payload)

PayloadParitySafetySpec == Init /\ [][PayloadParitySafetyNext]_vars

SourceQualifiedSafetyNext ==
  TwoPageSafetyNext
  \/ VerifyChildSourceObservation(OtherSource)
  \/ UpdateChild(ChildB, SessionSource, Partial)
  \/ RejectWrongSourceChildUpdate(ChildA, OtherSource)
  \/ RejectWrongSourceChildUpdate(ChildB, OtherSource)
  \/ RejectMixedChildBatch(ChildA, Verified, SessionSource, OtherSource)
  \/ RejectMixedChildBatch(ChildB, Verified, SessionSource, OtherSource)

SourceQualifiedSafetySpec == Init /\ [][SourceQualifiedSafetyNext]_vars

TwoPageSafetySpec == Init /\ [][TwoPageSafetyNext]_vars

TwoPageReceiptRecoveryNext ==
  IF ~processRunning
  THEN ReloadSession
  ELSE IF committed = Completion
       THEN IF prior.result = Completion
            THEN TerminalStutter
            ELSE PersistCompletionReceipt \/ CrashAfterDurableCompletion
       ELSE TwoPageSafetyNext

TwoPageReceiptRecoverySpec ==
  Init /\ [][TwoPageReceiptRecoveryNext]_vars

TwoPageRecoveryNext ==
  IF ~processRunning
  THEN (\E snapshot \in PageAProgressSnapshots :
          ReloadPageProgress(snapshot))
       \/ ReloadFromSource
  ELSE TwoPageSafetyNext
       \/ PersistPageAProgress
       \/ CrashProcess
       \/ (\E snapshot \in PageAProgressSnapshots :
             ReloadPageProgress(snapshot))

TwoPageRecoverySpec == Init /\ [][TwoPageRecoveryNext]_vars

SourceQualifiedReceiptRecoveryNext ==
  IF ~processRunning
  THEN ReloadSession
  ELSE IF committed = Completion
       THEN IF prior.result = Completion
            THEN TerminalStutter
            ELSE PersistCompletionReceipt \/ CrashAfterDurableCompletion
       ELSE SourceQualifiedSafetyNext

SourceQualifiedReceiptRecoverySpec ==
  Init /\ [][SourceQualifiedReceiptRecoveryNext]_vars

SourceQualifiedRecoveryNext ==
  IF ~processRunning
  THEN ReloadSession
       \/ (\E snapshot \in PageAProgressSnapshots : ReloadPageProgress(snapshot))
       \/ ReloadFromSource
  ELSE SourceQualifiedReceiptRecoveryNext
       \/ PersistPageAProgress
       \/ CrashProcess
       \/ (\E snapshot \in PageAProgressSnapshots : ReloadPageProgress(snapshot))
       \/ RejectWrongSourceChildUpdate(ChildA, OtherSource)
       \/ RejectWrongSourceChildUpdate(ChildB, OtherSource)
       \/ RejectMixedChildBatch(ChildA, Verified, SessionSource, OtherSource)
       \/ RejectMixedChildBatch(ChildB, Verified, SessionSource, OtherSource)

SourceQualifiedRecoverySpec == Init /\ [][SourceQualifiedRecoveryNext]_vars

ThreePageSafetyNext ==
  TwoPageSafetyNext
  \/ AcceptPageABoolean
  \/ AcceptPageAString
  \/ ObserveContinuation(CheckpointBUnseen)
  \/ ObserveContinuation(CheckpointBUnseenBoolean)
  \/ ObserveContinuation(CheckpointBUnseenString)
  \/ ObserveContinuation(CheckpointBBoolean)
  \/ ObserveContinuation(CheckpointBString)
  \/ AcceptNonterminalPageB(CheckpointBUnseen)
  \/ AcceptNonterminalPageB(CheckpointBUnseenBoolean)
  \/ AcceptNonterminalPageB(CheckpointBUnseenString)
  \/ VerifyObservation(ObservationC)
  \/ ObserveTerminalPageC
  \/ AcceptPageC
  \/ RecordPagePayload(PageC, PageCPayload)

ThreePageSafetySpec == Init /\ [][ThreePageSafetyNext]_vars

ThreePageSourceQualifiedNext ==
  ThreePageSafetyNext
  \/ VerifyChildSourceObservation(OtherSource)
  \/ UpdateChild(ChildA, SessionSource, Partial)
  \/ UpdateChild(ChildB, SessionSource, Partial)
  \/ RejectWrongSourceChildUpdate(ChildA, OtherSource)
  \/ RejectWrongSourceChildUpdate(ChildB, OtherSource)
  \/ RejectMixedChildBatch(ChildA, Verified, SessionSource, OtherSource)
  \/ RejectMixedChildBatch(ChildB, Verified, SessionSource, OtherSource)

ThreePageSourceQualifiedSpec ==
  Init /\ [][ThreePageSourceQualifiedNext]_vars

ThreePageReceiptRecoveryNext ==
  IF ~processRunning
  THEN ReloadSession
       \/ (\E snapshot \in ProgressSnapshots : ReloadPageProgress(snapshot))
       \/ ReloadFromSource
  ELSE IF committed = Completion
       THEN IF prior.result = Completion
            THEN TerminalStutter
            ELSE PersistCompletionReceipt \/ CrashAfterDurableCompletion
       ELSE ThreePageSourceQualifiedNext
            \/ PartialObservation(ObservationC)
            \/ RetryObservation(ObservationC)
            \/ VerifyObservation(ObservationC)
            \/ VerifySessionObservation
            \/ RecordPagePayload(PageC, PageCPayload)
            \/ RejectUnverified(ObservationC)
            \/ PersistPageAProgress
            \/ PersistPageCProgress
            \/ CrashProcess

ThreePageReceiptRecoverySpec ==
  Init /\ [][ThreePageReceiptRecoveryNext]_vars

ThreePageProgressRecoveryNext == ThreePageReceiptRecoveryNext

ThreePageProgressRecoverySpec ==
  Init /\ [][ThreePageProgressRecoveryNext]_vars

ThreePageRecoveryNext == ThreePageProgressRecoveryNext

ThreePageRecoverySpec == Init /\ [][ThreePageRecoveryNext]_vars

TwoPageRepeatSafetyNext ==
  IF ~processRunning
  THEN ReloadSession
  ELSE IF prior.result = Completion /\ committed = Completion
       THEN IF fresh = Completion
            THEN BeginSubsequentSnapshot
            ELSE TerminalStutter
       ELSE IF prior.result = Completion
       THEN TwoPageSafetyStep
       ELSE TwoPageReceiptRecoveryNext

TwoPageRepeatSafetySpec == Init /\ [][TwoPageRepeatSafetyNext]_vars

TwoPageUnverifiedNext ==
  TwoPageReceiptRecoveryNext
  \/ RetryObservation(ObservationA)
  \/ PartialObservation(ObservationA)
  \/ RejectUnverified(ObservationA)

TwoPageUnverifiedSpec == Init /\ [][TwoPageUnverifiedNext]_vars

TwoPageRepeatUnverifiedNext ==
  TwoPageRepeatSafetyNext
  \/ RetryObservation(ObservationA)
  \/ PartialObservation(ObservationA)
  \/ RejectUnverified(ObservationA)

TwoPageRepeatUnverifiedSpec ==
  Init /\ [][TwoPageRepeatUnverifiedNext]_vars

TwoPageSourceReplayNext ==
  IF processRunning
  THEN CrashProcess
  ELSE ReloadFromSource

TwoPageSourceReplaySpec == Init /\ [][TwoPageSourceReplayNext]_vars

TwoPageProgressReloadNext ==
  SourceQualifiedSafetyNext
  \/ PersistPageAProgress
  \/ CrashProcess
  \/ (\E snapshot \in PageAProgressSnapshots : ReloadPageProgress(snapshot))
  \/ ReloadFromSource

TwoPageProgressReloadSpec ==
  Init /\ [][TwoPageProgressReloadNext]_vars

====
