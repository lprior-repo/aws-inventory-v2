---- MODULE AssessmentAiview ----
EXTENDS Naturals, Sequences, FiniteSets

NO_RESULT == [absent |-> TRUE]
NO_INPUT == [absent |-> TRUE]

Phases ==
  {"ready", "acceptedFresh", "acceptedPublished", "repeatFresh", "repeated",
   "adverseRejected", "adverseFresh", "adversePublished", "recoveryFresh",
   "recovered", "boundaryFresh", "boundaryPublished", "scopeChannelFresh",
   "scopeChannelPublished"}

AssetIds == {"assetA", "assetB", "assetC"}
Channels == {"assetInventory", "scopeChannel"}
Timestamps ==
  {"2026-12-16T00:00:00Z",
   "2026-12-16T00:00:01Z",
   "2026-12-16T00:00:02Z"}

AcceptedFindings ==
  << [rank |-> 1, id |-> "F1", sourceLink |-> "source/S1"],
     [rank |-> 2, id |-> "F2", sourceLink |-> "source/S2"] >>

AcceptedSourceLinks == <<"source/S1", "source/S2">>
AdverseSourceLinks == <<"source/S1">>
BoundarySourceLinks == <<"source/S3">>

AdverseScopeGaps ==
  << [aspect |-> "assetInventory", sourceLink |-> "source/S1"] >>
BoundaryScopeGaps ==
  << [aspect |-> "deployedAssets", sourceLink |-> "source/S3"] >>

AcceptedInput ==
  [ kind |-> "accepted",
    channel |-> "assetInventory",
    findings |-> AcceptedFindings,
    eligibleResources |-> {"assetA", "assetB"},
    defaultResources |-> {"assetC"},
    sourceLinks |-> AcceptedSourceLinks,
    timestamp |-> "2026-12-16T00:00:00Z",
    unknownScopes |-> <<>>,
    channelStatus |-> [assetInventory |-> "complete", scopeChannel |-> "unavailable"],
    evidenceComplete |-> [assetInventory |-> TRUE, scopeChannel |-> FALSE] ]

RejectedAdverseInput ==
  [ kind |-> "rejectedAdverse",
    channel |-> "assetInventory",
    findings |-> <<>>,
    eligibleResources |-> {},
    defaultResources |-> {},
    sourceLinks |-> AdverseSourceLinks,
    timestamp |-> "2026-12-16T00:00:01Z",
    unknownScopes |-> AdverseScopeGaps,
    channelStatus |-> [assetInventory |-> "complete", scopeChannel |-> "unavailable"],
    evidenceComplete |-> [assetInventory |-> FALSE, scopeChannel |-> FALSE] ]

UnavailableInput ==
  [ kind |-> "unavailable",
    channel |-> "assetInventory",
    findings |-> <<>>,
    eligibleResources |-> {},
    defaultResources |-> {},
    sourceLinks |-> AdverseSourceLinks,
    timestamp |-> "2026-12-16T00:00:01Z",
    unknownScopes |-> AdverseScopeGaps,
    channelStatus |-> [assetInventory |-> "unavailable", scopeChannel |-> "complete"],
    evidenceComplete |-> [assetInventory |-> FALSE, scopeChannel |-> TRUE] ]

BoundaryInput ==
  [ kind |-> "boundary",
    channel |-> "assetInventory",
    findings |-> <<>>,
    eligibleResources |-> {},
    defaultResources |-> {},
    sourceLinks |-> BoundarySourceLinks,
    timestamp |-> "2026-12-16T00:00:02Z",
    unknownScopes |-> BoundaryScopeGaps,
    channelStatus |-> [assetInventory |-> "incomplete", scopeChannel |-> "unavailable"],
    evidenceComplete |-> [assetInventory |-> FALSE, scopeChannel |-> FALSE] ]

ScopeChannelUnavailableInput ==
  [ kind |-> "scopeChannelUnavailable",
    channel |-> "scopeChannel",
    findings |-> <<>>,
    eligibleResources |-> {},
    defaultResources |-> {},
    sourceLinks |-> AdverseSourceLinks,
    timestamp |-> "2026-12-16T00:00:01Z",
    unknownScopes |-> <<>>,
    channelStatus |-> [assetInventory |-> "complete", scopeChannel |-> "unavailable"],
    evidenceComplete |-> [assetInventory |-> TRUE, scopeChannel |-> FALSE] ]

InputDomain ==
  <<AcceptedInput, RejectedAdverseInput, UnavailableInput, BoundaryInput,
    ScopeChannelUnavailableInput>>

InDomain(d, v) ==
  \E j \in 1..Len(d): d[j] = v

AssessmentAdmissible(inp) ==
  /\ inp.channel \in Channels
  /\ DOMAIN inp.channelStatus = Channels
  /\ DOMAIN inp.evidenceComplete = Channels
  /\ \A channel \in Channels:
       /\ inp.channelStatus[channel] \in {"complete", "unavailable", "incomplete"}
       /\ (inp.channelStatus[channel] # "complete" \/ inp.evidenceComplete[channel])

RequestedStatus(inp) == inp.channelStatus[inp.channel]

RejectedAdverseAssessmentAdmissible ==
  ~AssessmentAdmissible(RejectedAdverseInput)

CoverageOf(inp) ==
  IF RequestedStatus(inp) = "complete"
  THEN [ eligible |-> <<Cardinality(inp.eligibleResources)>>,
         defaulted |-> <<Cardinality(inp.defaultResources)>>,
         denominator |-> <<Cardinality(inp.eligibleResources \cup inp.defaultResources)>> ]
  ELSE [ eligible |-> <<>>,
         defaulted |-> <<>>,
         denominator |-> <<>> ]

StatusOf(inp) == inp.channelStatus
RequestedEvidenceComplete(inp) == inp.evidenceComplete[inp.channel]

KindOf(inp) ==
  IF RequestedStatus(inp) = "complete" /\ RequestedEvidenceComplete(inp)
  THEN "complete"
  ELSE IF RequestedStatus(inp) = "unavailable" THEN "unavailable"
       ELSE "scopeGap"

ColorOf(inp) ==
  IF RequestedStatus(inp) = "complete" /\ RequestedEvidenceComplete(inp)
  THEN "green" ELSE "amber"

Render(inp, generation) ==
  [ section |->
      [ kind |-> KindOf(inp),
        channel |-> inp.channel,
        findings |-> inp.findings,
        coverage |-> CoverageOf(inp),
        sourceLinks |-> inp.sourceLinks,
        timestamp |-> inp.timestamp,
        sectionStatus |-> StatusOf(inp),
        scopeGaps |-> inp.unknownScopes,
        color |-> ColorOf(inp) ],
    generation |-> generation ]

AggregateGreen(result, sibling, rejected) ==
  IF result = NO_RESULT THEN FALSE
  ELSE
    /\ sibling = "green"
    /\ ~rejected
    /\ result.section.color = "green"

LegacyAggregateGreen(result, sibling) ==
  IF result = NO_RESULT THEN sibling = "green"
  ELSE result.section.color = "green"

AggregateReportSafe(result, sibling, rejected) ==
  AggregateGreen(result, sibling, rejected) =>
    /\ result # NO_RESULT
    /\ result.section.kind = "complete"
    /\ ~rejected

VARIABLES pc, input, section, published, history, deployed,
          retainedSibling, rejectedReplacement
vars == <<pc, input, section, published, history, deployed,
          retainedSibling, rejectedReplacement>>

SectionOK(s) ==
  /\ DOMAIN s = {"kind", "channel", "findings", "coverage", "sourceLinks",
                 "timestamp", "sectionStatus", "scopeGaps", "color"}
  /\ s.kind \in {"complete", "unavailable", "scopeGap"}
  /\ s.channel \in Channels
  /\ DOMAIN s.findings = 1..Len(s.findings)
  /\ Len(s.findings) <= 2
  /\ \A j \in 1..Len(s.findings):
       /\ DOMAIN s.findings[j] = {"rank", "id", "sourceLink"}
       /\ s.findings[j].rank \in 1..2
       /\ s.findings[j].id \in {"F1", "F2"}
       /\ s.findings[j].sourceLink \in {"source/S1", "source/S2"}
  /\ DOMAIN s.coverage = {"eligible", "defaulted", "denominator"}
  /\ DOMAIN s.coverage.eligible = 1..Len(s.coverage.eligible)
  /\ DOMAIN s.coverage.defaulted = 1..Len(s.coverage.defaulted)
  /\ DOMAIN s.coverage.denominator = 1..Len(s.coverage.denominator)
  /\ Len(s.coverage.eligible) <= 1
  /\ Len(s.coverage.defaulted) <= 1
  /\ Len(s.coverage.denominator) <= 1
  /\ \A j \in 1..Len(s.coverage.eligible): s.coverage.eligible[j] \in 0..3
  /\ \A j \in 1..Len(s.coverage.defaulted): s.coverage.defaulted[j] \in 0..3
  /\ \A j \in 1..Len(s.coverage.denominator): s.coverage.denominator[j] \in 0..3
  /\ DOMAIN s.sourceLinks = 1..Len(s.sourceLinks)
  /\ Len(s.sourceLinks) <= 3
  /\ \A j \in 1..Len(s.sourceLinks):
       s.sourceLinks[j] \in {"source/S1", "source/S2", "source/S3"}
  /\ s.timestamp \in Timestamps
  /\ DOMAIN s.sectionStatus = {"assetInventory", "scopeChannel"}
  /\ s.sectionStatus.assetInventory \in {"complete", "unavailable", "incomplete"}
  /\ s.sectionStatus.scopeChannel \in {"complete", "unavailable", "incomplete"}
  /\ s.kind =
       IF s.sectionStatus[s.channel] = "complete" THEN "complete"
       ELSE IF s.sectionStatus[s.channel] = "unavailable" THEN "unavailable"
            ELSE "scopeGap"
  /\ s.color \in {"green", "amber"}
  /\ (s.kind = "complete" => s.color = "green")
  /\ (s.color = "green" => s.kind = "complete")
  /\ DOMAIN s.scopeGaps = 1..Len(s.scopeGaps)
  /\ Len(s.scopeGaps) <= 1
  /\ \A j \in 1..Len(s.scopeGaps):
       /\ DOMAIN s.scopeGaps[j] = {"aspect", "sourceLink"}
       /\ s.scopeGaps[j].aspect \in {"assetInventory", "deployedAssets"}
       /\ s.scopeGaps[j].sourceLink \in {"source/S1", "source/S3"}
  /\ s.color \in {"green", "amber"}

ResultOK(result) ==
  IF result = NO_RESULT THEN TRUE
  ELSE
    /\ DOMAIN result = {"section", "generation"}
    /\ result.generation \in 1..5
    /\ SectionOK(result.section)

HistoryOK ==
  /\ DOMAIN history = 1..Len(history)
  /\ Len(history) <= 4
  /\ \A i \in 1..Len(history): ResultOK(history[i])

TypeOK ==
  /\ pc \in Phases
  /\ (input = NO_INPUT \/ InDomain(InputDomain, input))
  /\ ResultOK(section)
  /\ ResultOK(published)
  /\ HistoryOK
  /\ deployed \subseteq AssetIds
  /\ retainedSibling \in {"absent", "green"}
  /\ rejectedReplacement \in BOOLEAN

CompleteSectionContract(result, inp) ==
  /\ result # NO_RESULT
  /\ result.section.kind = "complete"
  /\ result.section.channel = inp.channel
  /\ result.section.findings = inp.findings
  /\ result.section.coverage.eligible = <<Cardinality(inp.eligibleResources)>>
  /\ result.section.coverage.defaulted = <<Cardinality(inp.defaultResources)>>
  /\ result.section.coverage.denominator =
       <<Cardinality(inp.eligibleResources \cup inp.defaultResources)>>
  /\ result.section.sourceLinks = inp.sourceLinks
  /\ result.section.timestamp = inp.timestamp
  /\ result.section.sectionStatus = AcceptedInput.channelStatus
  /\ result.section.scopeGaps = inp.unknownScopes
  /\ result.section.color = "green"
  /\ \A j \in 1..Len(result.section.findings):
       result.section.findings[j].rank = j
  /\ \A j \in 1..Len(result.section.findings):
       InDomain(result.section.sourceLinks,
                result.section.findings[j].sourceLink)

CompleteIfPresent(result) ==
  IF result = NO_RESULT THEN TRUE
  ELSE IF result.section.kind = "complete"
       THEN CompleteSectionContract(result, AcceptedInput)
       ELSE TRUE

AcceptedRoundTrip ==
  /\ AssessmentAdmissible(AcceptedInput)
  /\ AcceptedInput.eligibleResources \cap AcceptedInput.defaultResources = {}
  /\ AcceptedInput.channelStatus.assetInventory = "complete"
  /\ AcceptedInput.channelStatus.scopeChannel = "unavailable"
  /\ Cardinality(AcceptedInput.eligibleResources) = 2
  /\ Cardinality(AcceptedInput.defaultResources) = 1
  /\ CompleteIfPresent(section)
  /\ CompleteIfPresent(published)
  /\ (pc = "acceptedFresh" =>
       CompleteSectionContract(section, AcceptedInput))
  /\ (pc = "acceptedPublished" =>
       /\ CompleteSectionContract(section, AcceptedInput)
       /\ CompleteSectionContract(published, AcceptedInput))
  /\ (pc = "repeatFresh" =>
       /\ CompleteSectionContract(section, AcceptedInput)
       /\ CompleteSectionContract(published, AcceptedInput))
  /\ (pc = "repeated" =>
       /\ CompleteSectionContract(section, AcceptedInput)
       /\ CompleteSectionContract(published, AcceptedInput))
  /\ (pc = "recoveryFresh" =>
       CompleteSectionContract(section, AcceptedInput))
  /\ (pc = "recovered" =>
       /\ CompleteSectionContract(section, AcceptedInput)
       /\ CompleteSectionContract(published, AcceptedInput))
  /\ \A i \in 1..Len(history):
       IF i \in {1, 2, 4}
       THEN CompleteSectionContract(history[i], AcceptedInput)
       ELSE CompleteIfPresent(history[i])

UnavailableSectionContract(result) ==
  /\ result # NO_RESULT
  /\ result.section.kind = "unavailable"
  /\ result.section.channel = UnavailableInput.channel
  /\ result.section.findings = UnavailableInput.findings
  /\ result.section.coverage.eligible = CoverageOf(UnavailableInput).eligible
  /\ result.section.coverage.defaulted = CoverageOf(UnavailableInput).defaulted
  /\ result.section.coverage.denominator = CoverageOf(UnavailableInput).denominator
  /\ result.section.sourceLinks = UnavailableInput.sourceLinks
  /\ result.section.timestamp = UnavailableInput.timestamp
  /\ result.section.sectionStatus = UnavailableInput.channelStatus
  /\ result.section.scopeGaps = UnavailableInput.unknownScopes
  /\ result.section.color = "amber"
  /\ \A j \in 1..Len(result.section.scopeGaps):
       InDomain(result.section.sourceLinks,
                result.section.scopeGaps[j].sourceLink)

UnavailableNotGreen ==
  /\ AssessmentAdmissible(UnavailableInput)
  /\ UnavailableInput.timestamp \in Timestamps
  /\ ~UnavailableInput.evidenceComplete.assetInventory
  /\ (pc = "adverseFresh" => UnavailableSectionContract(section))
  /\ (pc = "adversePublished" =>
       /\ UnavailableSectionContract(section)
       /\ UnavailableSectionContract(published))
  /\ \A i \in 1..Len(history):
       history[i].section.kind = "unavailable" =>
         UnavailableSectionContract(history[i])

RenderedColorSafe(result) ==
  IF result = NO_RESULT THEN TRUE
  ELSE IF result.section.kind = "complete"
       THEN result.section.color = "green"
       ELSE result.section.color = "amber"

PublishedAndHistoricalColorsSafe ==
  /\ RenderedColorSafe(section)
  /\ RenderedColorSafe(published)
  /\ \A i \in 1..Len(history): RenderedColorSafe(history[i])

NoStalePublicationAfterRejectedRefresh ==
  pc = "adverseRejected" =>
    /\ input = RejectedAdverseInput
    /\ RejectedAdverseAssessmentAdmissible
    /\ section = NO_RESULT
    /\ published = NO_RESULT
    /\ retainedSibling = "green"
    /\ rejectedReplacement
    /\ ~AggregateGreen(section, retainedSibling, rejectedReplacement)
    /\ ~AggregateGreen(published, retainedSibling, rejectedReplacement)
    /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>

MixedSectionReportSafe ==
  /\ AggregateReportSafe(section, retainedSibling, rejectedReplacement)
  /\ AggregateReportSafe(published, retainedSibling, rejectedReplacement)
  /\ (pc = "adverseRejected" =>
       /\ retainedSibling = "green"
       /\ section = NO_RESULT
       /\ rejectedReplacement
       /\ ~AggregateGreen(section, retainedSibling, rejectedReplacement)
       /\ ~AggregateGreen(published, retainedSibling, rejectedReplacement))

AssessmentAdmissionRejectsUnverifiedComplete ==
  /\ ~AssessmentAdmissible(RejectedAdverseInput)
  /\ ~RejectedAdverseInput.evidenceComplete.assetInventory
  /\ RejectedAdverseInput.channelStatus.assetInventory = "complete"

UnavailablePublication ==
  pc = "adversePublished" =>
    /\ section = Render(UnavailableInput, 3)
    /\ published = Render(UnavailableInput, 3)
    /\ published.section.color = "amber"
    /\ published.section.coverage.denominator = <<>>
    /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>

ScopeChannelUnavailableContract(result) ==
  /\ result # NO_RESULT
  /\ result.section.kind = "unavailable"
  /\ result.section.channel = ScopeChannelUnavailableInput.channel
  /\ result.section.findings = ScopeChannelUnavailableInput.findings
  /\ result.section.coverage = CoverageOf(ScopeChannelUnavailableInput)
  /\ result.section.sourceLinks = ScopeChannelUnavailableInput.sourceLinks
  /\ result.section.timestamp = ScopeChannelUnavailableInput.timestamp
  /\ result.section.sectionStatus = ScopeChannelUnavailableInput.channelStatus
  /\ result.section.scopeGaps = ScopeChannelUnavailableInput.unknownScopes
  /\ result.section.color = "amber"

ScopeChannelStatusDiscrimination ==
  /\ AssessmentAdmissible(ScopeChannelUnavailableInput)
  /\ ScopeChannelUnavailableInput.channelStatus.assetInventory = "complete"
  /\ ScopeChannelUnavailableInput.channelStatus.scopeChannel = "unavailable"
  /\ ~ScopeChannelUnavailableInput.evidenceComplete.scopeChannel
  /\ (pc = "scopeChannelFresh" =>
       ScopeChannelUnavailableContract(section))
  /\ (pc = "scopeChannelPublished" =>
       /\ ScopeChannelUnavailableContract(section)
       /\ ScopeChannelUnavailableContract(published))
BoundarySectionContract(result) ==
  /\ result # NO_RESULT
  /\ BoundaryInput.eligibleResources = {}
  /\ BoundaryInput.defaultResources = {}
  /\ result.section.kind = "scopeGap"
  /\ result.section.channel = BoundaryInput.channel
  /\ result.section.findings = BoundaryInput.findings
  /\ result.section.coverage.eligible = <<>>
  /\ result.section.coverage.defaulted = <<>>
  /\ result.section.coverage.denominator = <<>>
  /\ result.section.sourceLinks = BoundaryInput.sourceLinks
  /\ result.section.timestamp = BoundaryInput.timestamp
  /\ result.section.sectionStatus = BoundaryInput.channelStatus
  /\ result.section.scopeGaps = BoundaryInput.unknownScopes
  /\ result.section.scopeGaps # <<>>
  /\ result.section.color = "amber"
  /\ \A j \in 1..Len(result.section.scopeGaps):
       InDomain(result.section.sourceLinks,
                result.section.scopeGaps[j].sourceLink)

BoundaryPreservesUnknownScope ==
  /\ (pc = "boundaryFresh" =>
       /\ BoundarySectionContract(section)
       /\ deployed = {})
  /\ (pc = "boundaryPublished" =>
       /\ BoundarySectionContract(section)
       /\ BoundarySectionContract(published)
       /\ deployed = {})
  /\ deployed \subseteq AssetIds

HistorySeparatedFromPublication ==
  /\ (pc \in {"adverseRejected", "adverseFresh"} =>
       /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>
       /\ published = NO_RESULT)
  /\ (pc = "adversePublished" =>
       /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>
       /\ published = Render(UnavailableInput, 3))
  /\ (pc = "recoveryFresh" =>
       \/ /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                         Render(UnavailableInput, 3)>>
          /\ published = Render(UnavailableInput, 3)
       \/ /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>
          /\ published = NO_RESULT)
  /\ (pc = "recovered" =>
       /\ published = Render(AcceptedInput, 4)
       /\ (history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                       Render(UnavailableInput, 3)>>
          \/ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>))
  /\ (pc = "boundaryFresh" =>
       /\ published = Render(AcceptedInput, 4)
       /\ (history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                       Render(UnavailableInput, 3), Render(AcceptedInput, 4)>>
          \/ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                        Render(AcceptedInput, 4)>>))
  /\ (pc = "boundaryPublished" =>
       /\ published = Render(BoundaryInput, 5)
       /\ (history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                       Render(UnavailableInput, 3), Render(AcceptedInput, 4)>>
          \/ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                        Render(AcceptedInput, 4)>>))

Safety ==
  /\ TypeOK
  /\ AcceptedRoundTrip
  /\ UnavailableNotGreen
  /\ PublishedAndHistoricalColorsSafe
  /\ AssessmentAdmissionRejectsUnverifiedComplete
  /\ NoStalePublicationAfterRejectedRefresh
  /\ UnavailablePublication
  /\ BoundaryPreservesUnknownScope
  /\ ScopeChannelStatusDiscrimination
  /\ HistorySeparatedFromPublication
  /\ MixedSectionReportSafe

Init ==
  /\ pc = "ready"
  /\ input = NO_INPUT
  /\ section = NO_RESULT
  /\ published = NO_RESULT
  /\ history = <<>>
  /\ deployed = {}
  /\ retainedSibling = "absent"
  /\ rejectedReplacement = FALSE

ReceiveScopeChannelUnavailable ==
  /\ pc = "ready"
  /\ input = NO_INPUT
  /\ section = NO_RESULT
  /\ published = NO_RESULT
  /\ AssessmentAdmissible(ScopeChannelUnavailableInput)
  /\ pc' = "scopeChannelFresh"
  /\ input' = ScopeChannelUnavailableInput
  /\ section' = Render(input', 1)
  /\ published' = NO_RESULT
  /\ history' = history
  /\ deployed' = {}
  /\ retainedSibling' = "green"
  /\ rejectedReplacement' = FALSE

ConsumeScopeChannelUnavailable ==
  /\ pc = "scopeChannelFresh"
  /\ input = ScopeChannelUnavailableInput
  /\ section = Render(ScopeChannelUnavailableInput, 1)
  /\ published = NO_RESULT
  /\ pc' = "scopeChannelPublished"
  /\ input' = input
  /\ section' = section
  /\ published' = section
  /\ history' = history
  /\ deployed' = deployed
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = rejectedReplacement

ReceiveAccepted ==
  /\ pc = "ready"
  /\ input = NO_INPUT
  /\ section = NO_RESULT
  /\ published = NO_RESULT
  /\ AssessmentAdmissible(AcceptedInput)
  /\ history = <<>>
  /\ pc' = "acceptedFresh"
  /\ input' = AcceptedInput
  /\ section' = Render(input', 1)
  /\ published' = published
  /\ history' = history
  /\ deployed' = AcceptedInput.eligibleResources \cup AcceptedInput.defaultResources
  /\ retainedSibling' = "green"
  /\ rejectedReplacement' = FALSE

ConsumeAccepted ==
  /\ pc = "acceptedFresh"
  /\ input = AcceptedInput
  /\ section = Render(AcceptedInput, 1)
  /\ published = NO_RESULT
  /\ pc' = "acceptedPublished"
  /\ input' = input
  /\ section' = section
  /\ published' = section
  /\ history' = history
  /\ deployed' = deployed
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = rejectedReplacement

ReplaceAccepted ==
  /\ pc = "acceptedPublished"
  /\ input = AcceptedInput
  /\ section = Render(AcceptedInput, 1)
  /\ published = Render(AcceptedInput, 1)
  /\ history = <<>>
  /\ pc' = "repeatFresh"
  /\ input' = input
  /\ section' = Render(input', 2)
  /\ published' = published
  /\ history' = Append(history, published)
  /\ deployed' = deployed
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = rejectedReplacement

ConsumeRepeat ==
  /\ pc = "repeatFresh"
  /\ input = AcceptedInput
  /\ section = Render(AcceptedInput, 2)
  /\ published = Render(AcceptedInput, 1)
  /\ history = <<Render(AcceptedInput, 1)>>
  /\ pc' = "repeated"
  /\ input' = input
  /\ section' = section
  /\ published' = section
  /\ history' = history
  /\ deployed' = deployed
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = rejectedReplacement

RejectCompleteRefresh ==
  /\ pc = "repeated"
  /\ input = AcceptedInput
  /\ section = Render(AcceptedInput, 2)
  /\ published = Render(AcceptedInput, 2)
  /\ history = <<Render(AcceptedInput, 1)>>
  /\ RejectedAdverseAssessmentAdmissible
  /\ pc' = "adverseRejected"
  /\ input' = RejectedAdverseInput
  /\ section' = NO_RESULT
  /\ published' = NO_RESULT
  /\ history' = Append(history, published)
  /\ deployed' = deployed
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = TRUE

AddUnavailable ==
  /\ pc = "adverseRejected"
  /\ input = RejectedAdverseInput
  /\ section = NO_RESULT
  /\ published = NO_RESULT
  /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>
  /\ AssessmentAdmissible(UnavailableInput)
  /\ pc' = "adverseFresh"
  /\ input' = UnavailableInput
  /\ section' = Render(input', 3)
  /\ published' = published
  /\ history' = history
  /\ deployed' = deployed
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = rejectedReplacement

ConsumeUnavailable ==
  /\ pc = "adverseFresh"
  /\ input = UnavailableInput
  /\ section = Render(UnavailableInput, 3)
  /\ published = NO_RESULT
  /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>
  /\ pc' = "adversePublished"
  /\ input' = input
  /\ section' = section
  /\ published' = section
  /\ history' = history
  /\ deployed' = deployed
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = rejectedReplacement

RecoverAccepted ==
  /\ \/ /\ pc = "adversePublished"
       /\ input = UnavailableInput
       /\ section = Render(UnavailableInput, 3)
       /\ published = Render(UnavailableInput, 3)
       /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>
     \/ /\ pc = "adverseRejected"
       /\ input = RejectedAdverseInput
       /\ section = NO_RESULT
       /\ published = NO_RESULT
       /\ retainedSibling = "green"
       /\ rejectedReplacement
       /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>
  /\ pc' = "recoveryFresh"
  /\ input' = AcceptedInput
  /\ section' = Render(input', 4)
  /\ published' = published
  /\ history' = IF published = NO_RESULT THEN history ELSE Append(history, published)
  /\ deployed' = AcceptedInput.eligibleResources \cup AcceptedInput.defaultResources
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = FALSE

ConsumeRecovery ==
  /\ pc = "recoveryFresh"
  /\ input = AcceptedInput
  /\ section = Render(AcceptedInput, 4)
  /\ (published = NO_RESULT \/ published = Render(UnavailableInput, 3))
  /\ (history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>
     \/ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                    Render(UnavailableInput, 3)>>)
  /\ pc' = "recovered"
  /\ input' = input
  /\ section' = section
  /\ published' = section
  /\ history' = history
  /\ deployed' = deployed
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = rejectedReplacement

ReplaceWithBoundary ==
  /\ pc = "recovered"
  /\ input = AcceptedInput
  /\ section = Render(AcceptedInput, 4)
  /\ published = Render(AcceptedInput, 4)
  /\ (history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                  Render(UnavailableInput, 3)>>
     \/ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>)
  /\ AssessmentAdmissible(BoundaryInput)
  /\ pc' = "boundaryFresh"
  /\ input' = BoundaryInput
  /\ section' = Render(input', 5)
  /\ published' = published
  /\ history' = Append(history, published)
  /\ deployed' =
       BoundaryInput.eligibleResources \cup BoundaryInput.defaultResources
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = rejectedReplacement

ConsumeBoundary ==
  /\ pc = "boundaryFresh"
  /\ input = BoundaryInput
  /\ section = Render(BoundaryInput, 5)
  /\ published = Render(AcceptedInput, 4)
  /\ (history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                  Render(UnavailableInput, 3), Render(AcceptedInput, 4)>>
     \/ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                    Render(AcceptedInput, 4)>>)
  /\ pc' = "boundaryPublished"
  /\ input' = input
  /\ section' = section
  /\ published' = section
  /\ history' = history
  /\ deployed' = deployed
  /\ retainedSibling' = retainedSibling
  /\ rejectedReplacement' = rejectedReplacement

Terminal ==
  /\ pc \in {"boundaryPublished", "scopeChannelPublished"}
  /\ UNCHANGED vars

Next ==
  \/ ReceiveScopeChannelUnavailable
  \/ ConsumeScopeChannelUnavailable
  \/ ReceiveAccepted
  \/ ConsumeAccepted
  \/ ReplaceAccepted
  \/ ConsumeRepeat
  \/ RejectCompleteRefresh
  \/ AddUnavailable
  \/ ConsumeUnavailable
  \/ RecoverAccepted
  \/ ConsumeRecovery
  \/ ReplaceWithBoundary
  \/ ConsumeBoundary
  \/ Terminal

Spec == Init /\ [][Next]_vars

HappyOutcome ==
  /\ pc = "repeated"
  /\ input = AcceptedInput
  /\ section = Render(AcceptedInput, 2)
  /\ published = Render(AcceptedInput, 2)
  /\ history = <<Render(AcceptedInput, 1)>>
  /\ deployed = AcceptedInput.eligibleResources \cup AcceptedInput.defaultResources

NotReachedHappy == ~HappyOutcome

FailureOutcome ==
  /\ pc = "adversePublished"
  /\ input = UnavailableInput
  /\ section = Render(UnavailableInput, 3)
  /\ published = Render(UnavailableInput, 3)
  /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>
  /\ published.section.color = "amber"

NotReachedFailure == ~FailureOutcome

RecoveryOutcome ==
  /\ pc = "recovered"
  /\ input = AcceptedInput
  /\ section = Render(AcceptedInput, 4)
  /\ published = Render(AcceptedInput, 4)
  /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                 Render(UnavailableInput, 3)>>
  /\ deployed = AcceptedInput.eligibleResources \cup AcceptedInput.defaultResources
  /\ retainedSibling = "green"
  /\ ~rejectedReplacement
  /\ AggregateGreen(section, retainedSibling, rejectedReplacement)
  /\ AggregateGreen(published, retainedSibling, rejectedReplacement)

MixedRejectedOutcome ==
  /\ pc = "adverseRejected"
  /\ input = RejectedAdverseInput
  /\ section = NO_RESULT
  /\ published = NO_RESULT
  /\ retainedSibling = "green"
  /\ rejectedReplacement
  /\ LegacyAggregateGreen(section, retainedSibling)
  /\ LegacyAggregateGreen(published, retainedSibling)
  /\ ~AggregateGreen(section, retainedSibling, rejectedReplacement)
  /\ ~AggregateGreen(published, retainedSibling, rejectedReplacement)

NotReachedMixedRejected == ~MixedRejectedOutcome

RejectedMixedRecoveryOutcome ==
  /\ pc = "recovered"
  /\ input = AcceptedInput
  /\ section = Render(AcceptedInput, 4)
  /\ published = Render(AcceptedInput, 4)
  /\ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2)>>
  /\ retainedSibling = "green"
  /\ ~rejectedReplacement
  /\ AggregateGreen(section, retainedSibling, rejectedReplacement)
  /\ AggregateGreen(published, retainedSibling, rejectedReplacement)
  /\ CompleteSectionContract(section, AcceptedInput)
  /\ CompleteSectionContract(published, AcceptedInput)

NotReachedRejectedMixedRecovery == ~RejectedMixedRecoveryOutcome

NotReachedRecovery == ~RecoveryOutcome

EdgeOutcome ==
  /\ pc = "boundaryPublished"
  /\ input = BoundaryInput
  /\ section = Render(BoundaryInput, 5)
  /\ published = Render(BoundaryInput, 5)
  /\ (history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                  Render(UnavailableInput, 3), Render(AcceptedInput, 4)>>
     \/ history = <<Render(AcceptedInput, 1), Render(AcceptedInput, 2),
                    Render(AcceptedInput, 4)>>)
  /\ deployed = {}
  /\ published.section.coverage.denominator = <<>>
  /\ published.section.scopeGaps # <<>>

ScopeChannelUnavailableOutcome ==
  /\ pc = "scopeChannelPublished"
  /\ input = ScopeChannelUnavailableInput
  /\ section = Render(ScopeChannelUnavailableInput, 1)
  /\ published = Render(ScopeChannelUnavailableInput, 1)
  /\ section.section.sectionStatus.assetInventory = "complete"
  /\ section.section.sectionStatus.scopeChannel = "unavailable"
  /\ section.section.channel = "scopeChannel"
  /\ section.section.color = "amber"
  /\ section.section.coverage.denominator = <<>>
  /\ ~AggregateGreen(section, retainedSibling, rejectedReplacement)

NotReachedScopeChannelUnavailable == ~ScopeChannelUnavailableOutcome

NotReachedEdge == ~EdgeOutcome

====
