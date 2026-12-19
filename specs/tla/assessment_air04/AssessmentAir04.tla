---- MODULE AssessmentAir04 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario
FindingIds == {"finding-1", "finding-2"}
EvidenceReferences == {"ev-1", "ev-2"}
ReferenceDomain == EvidenceReferences \cup {"none"}
AnchorDomain == {"evidence-0", "evidence-1"}
MaxRequests == 2
MaxFindingsPerRequest == 2
FindingInputDomain == [findingId : FindingIds, reference : ReferenceDomain]
NO_RESULT == [status |-> "absent", findings |-> <<>>, anchors |-> {}]
NO_LINK == [present |-> FALSE]

Requests ==
    CASE Scenario = "happy" ->
        << <<[findingId |-> "finding-1", reference |-> "ev-1"]>> >>
      [] Scenario = "failure" ->
        << <<[findingId |-> "finding-1", reference |-> "ev-1"]>>,
           <<[findingId |-> "finding-2", reference |-> "none"]>> >>
      [] Scenario = "edge" ->
        << <<[findingId |-> "finding-1", reference |-> "ev-1"],
           [findingId |-> "finding-2", reference |-> "ev-1"]>> >>
      [] OTHER -> <<>>

RequestDomain == {Requests[i] : i \in 1..Len(Requests)}
SequenceValues(sequence) == {sequence[index] : index \in DOMAIN sequence}
Prefix(sequence, count) == SubSeq(sequence, 1, count)
InputFindingDomain == UNION {SequenceValues(request) : request \in RequestDomain}

Anchor(reference) == IF reference = "ev-1" THEN "evidence-0" ELSE "evidence-1"
EvidenceLabel(reference) ==
    IF reference = "ev-1" THEN "External evidence reference (unresolved) 0"
    ELSE "External evidence reference (unresolved) 1"
FindingOutput(finding) ==
    IF finding.reference \in EvidenceReferences
    THEN [publicFindingId |-> "redacted",
          hasReference |-> TRUE,
          link |-> [present |-> TRUE,
                    target |-> Anchor(finding.reference),
                    label |-> EvidenceLabel(finding.reference)],
          evidenceState |-> "linked"]
    ELSE [publicFindingId |-> "redacted",
          hasReference |-> FALSE,
          link |-> NO_LINK,
          evidenceState |-> "lacking-evidence"]
OutputFindingDomain == {FindingOutput(finding) : finding \in InputFindingDomain}
RequestAnchors(request) ==
    IF Len(request) = 0 THEN {}
    ELSE (IF request[1].reference = "ev-1" THEN {"evidence-0"}
          ELSE IF request[1].reference = "ev-2" THEN {"evidence-1"} ELSE {})
         \cup (IF Len(request) = 2 THEN
                 IF request[2].reference = "ev-1" THEN {"evidence-0"}
                 ELSE IF request[2].reference = "ev-2" THEN {"evidence-1"} ELSE {}
              ELSE {})
ResultAnchors(findings) ==
    IF Len(findings) = 0 THEN {}
    ELSE (IF findings[1].hasReference THEN {findings[1].link.target} ELSE {})
         \cup (IF Len(findings) = 2 THEN
                 IF findings[2].hasReference THEN {findings[2].link.target} ELSE {}
              ELSE {})
BuildResult(request) ==
    [status |-> IF \A i \in DOMAIN request :
                       request[i].reference \in EvidenceReferences
               THEN "complete" ELSE "incomplete",
     findings |-> [i \in DOMAIN request |-> FindingOutput(request[i])],
     anchors |-> RequestAnchors(request)]
PublishResult(findings, resultAnchors) ==
    [status |-> IF \A i \in DOMAIN findings :
                       findings[i].evidenceState = "linked"
               THEN "complete" ELSE "incomplete",
     findings |-> findings,
     anchors |-> resultAnchors]
ResultDomain == {BuildResult(Requests[i]) : i \in 1..Len(Requests)}

VARIABLES phase, requestIndex, current, cursor, staged, anchors, published, history
vars == <<phase, requestIndex, current, cursor, staged, anchors, published, history>>
Init ==
    /\ phase = "idle"
    /\ requestIndex = 0
    /\ current = <<>>
    /\ cursor = 1
    /\ staged = <<>>
    /\ anchors = {}
    /\ published = NO_RESULT
    /\ history = <<>>
StartFirstRequest ==
    /\ phase = "idle" /\ requestIndex = 0
    /\ phase' = "processing" /\ requestIndex' = 1
    /\ current' = Requests[1] /\ cursor' = 1
    /\ staged' = <<>> /\ anchors' = {} /\ published' = NO_RESULT
    /\ UNCHANGED history
TransformFinding ==
    /\ phase = "processing" /\ cursor \in 1..Len(current)
    /\ LET finding == current[cursor]
       IN /\ staged' = Append(staged, FindingOutput(finding))
          /\     anchors' = RequestAnchors(Prefix(current, cursor))
    /\ cursor' = cursor + 1
    /\ UNCHANGED <<phase, requestIndex, current, published, history>>
FinishTransform ==
    /\ phase = "processing" /\ cursor = Len(current) + 1
    /\ phase' = "ready"
    /\ UNCHANGED <<requestIndex, current, cursor, staged, anchors, published, history>>
Publish ==
    /\ phase = "ready" /\ phase' = "published"
    /\ published' = PublishResult(staged, anchors)
    /\ history' = Append(history, PublishResult(staged, anchors))
    /\ UNCHANGED <<requestIndex, current, cursor, staged, anchors>>
Recover ==
    /\ phase = "published" /\ requestIndex < Len(Requests)
    /\ phase' = "processing"
    /\ requestIndex' = requestIndex + 1
    /\ current' = Requests[requestIndex + 1]
    /\ cursor' = 1
    /\ staged' = <<>>
    /\ anchors' = {}
    /\ published' = NO_RESULT
    /\ UNCHANGED history
Terminal ==
    /\ phase = "published" /\ requestIndex = Len(Requests)
    /\ UNCHANGED vars
Next == StartFirstRequest \/ Recover \/ TransformFinding \/ FinishTransform \/ Publish \/ Terminal
Spec == Init /\ [][Next]_vars

RecoveryClearsPublished ==
    phase = "processing" /\ requestIndex > 1 /\ cursor = 1 =>
        /\ published = NO_RESULT
        /\ staged = <<>>
        /\ anchors = {}

InputBounds ==
    /\ Scenario \in {"happy", "failure", "edge"}
    /\ Len(Requests) \in 1..MaxRequests
    /\ \A i \in 1..Len(Requests):
         Len(Requests[i]) \in 1..MaxFindingsPerRequest
    /\ \A request \in RequestDomain:
         \A finding \in SequenceValues(request): finding \in FindingInputDomain
    /\ (Scenario = "happy" => Len(Requests) = 1)
    /\ (Scenario = "failure" => Len(Requests) = 2)
    /\ (Scenario = "edge" => Len(Requests) = 1)
TypeOK ==
    /\ phase \in {"idle", "processing", "ready", "published"}
    /\ requestIndex \in 0..Len(Requests)
    /\ current \in {<<>>} \cup RequestDomain
    /\ (phase = "idle" => Len(current) = 0)
    /\ (phase # "idle" => Len(current) \in 1..MaxFindingsPerRequest)
    /\ cursor \in 1..(MaxFindingsPerRequest + 1)
    /\ staged \in Seq(OutputFindingDomain)
    /\ Len(staged) <= MaxFindingsPerRequest
    /\ anchors \subseteq AnchorDomain
    /\ published \in {NO_RESULT} \cup ResultDomain
    /\ history \in Seq(ResultDomain)
    /\ Len(history) <= MaxRequests
OutputFaithful ==
    /\ (phase = "idle" => staged = <<>>)
    /\ (phase = "processing" => Len(staged) = cursor - 1)
    /\ (phase \in {"ready", "published"} =>
         /\ Len(staged) = Len(current)
         /\ cursor = Len(current) + 1)
    /\ (phase # "idle" =>
         \A i \in DOMAIN staged: staged[i] = FindingOutput(current[i]))
AnchorsFaithful ==
    /\ (phase = "idle" => anchors = {})
    /\ (phase = "processing" => anchors = RequestAnchors(Prefix(current, cursor - 1)))
    /\ (phase \in {"ready", "published"} => anchors = RequestAnchors(current))
ReferencesRemainRepresented ==
    phase # "idle" =>
        \A i \in DOMAIN staged:
            /\ staged[i].publicFindingId = "redacted"
            /\ staged[i].hasReference = (current[i].reference \in EvidenceReferences)
NoInventedTarget ==
    phase # "idle" =>
        \A i \in DOMAIN staged:
            IF current[i].reference \in EvidenceReferences
            THEN /\ staged[i].link = [present |-> TRUE,
                                      target |-> Anchor(current[i].reference),
                                      label |-> EvidenceLabel(current[i].reference)]
                 /\ staged[i].evidenceState = "linked"
            ELSE /\ staged[i].link = NO_LINK
                 /\ staged[i].evidenceState = "lacking-evidence"
ResultSound(result) ==
    /\ \A i \in 1..Len(result.findings):
         LET finding == result.findings[i]
         IN IF finding.hasReference
            THEN /\ finding.link.present
                 /\ finding.evidenceState = "linked"
            ELSE /\ finding.link = NO_LINK
                 /\ finding.evidenceState = "lacking-evidence"
    /\ result.anchors = ResultAnchors(result.findings)
    /\ \A i \in 1..Len(result.findings):
         result.findings[i].publicFindingId = "redacted"
    /\ (result.status = "complete" <=>
         \A i \in 1..Len(result.findings): result.findings[i].hasReference)
StagedFaithfulResult ==
    phase \in {"ready", "published"} =>
        /\ PublishResult(staged, anchors) = BuildResult(current)
        /\ (phase = "published" => published = PublishResult(staged, anchors))
HistoryFaithful ==
    \A i \in DOMAIN history:
        history[i] = BuildResult(Requests[i])
NoFalseSuccess ==
    /\ (published # NO_RESULT => published = PublishResult(staged, anchors)
         /\ published = BuildResult(current) /\ ResultSound(published))
    /\ \A i \in 1..Len(history): ResultSound(history[i])
NoPartialPublication ==
    /\ (phase # "published" => published = NO_RESULT)
    /\ (phase = "published" => published = PublishResult(staged, anchors)
         /\ published = BuildResult(current))
HistoryBounded ==
    /\ Len(history) <= requestIndex
    /\ (phase = "published" => Len(history) = requestIndex)
    /\ (published # NO_RESULT => Len(history) = requestIndex)
PublicProjectionRedacted ==
    phase # "idle" =>
        \A i \in DOMAIN staged:
            /\ staged[i].publicFindingId = "redacted"
            /\ staged[i].hasReference \in BOOLEAN
            /\ IF current[i].reference \in EvidenceReferences
               THEN /\ staged[i].link.target \notin EvidenceReferences
                    /\ staged[i].link.label \notin EvidenceReferences
               ELSE staged[i].link = NO_LINK
Safety == /\ InputBounds /\ TypeOK /\ OutputFaithful /\ AnchorsFaithful
          /\ ReferencesRemainRepresented /\ NoInventedTarget /\ PublicProjectionRedacted
          /\ NoFalseSuccess
          /\ NoPartialPublication /\ StagedFaithfulResult /\ HistoryFaithful
          /\ HistoryBounded /\ RecoveryClearsPublished

HappyFinding == [publicFindingId |-> "redacted", hasReference |-> TRUE,
                 link |-> [present |-> TRUE, target |-> "evidence-0",
                          label |-> "External evidence reference (unresolved) 0"],
                 evidenceState |-> "linked"]
HappyResult == [status |-> "complete", findings |-> <<HappyFinding>>,
                anchors |-> {"evidence-0"}]
MissingFinding == [publicFindingId |-> "redacted", hasReference |-> FALSE,
                   link |-> NO_LINK, evidenceState |-> "lacking-evidence"]
MissingResult == [status |-> "incomplete", findings |-> <<MissingFinding>>, anchors |-> {}]
DuplicateFinding1 == [publicFindingId |-> "redacted", hasReference |-> TRUE,
                      link |-> [present |-> TRUE, target |-> "evidence-0",
                               label |-> "External evidence reference (unresolved) 0"],
                      evidenceState |-> "linked"]
DuplicateFinding2 == [publicFindingId |-> "redacted", hasReference |-> TRUE,
                      link |-> [present |-> TRUE, target |-> "evidence-0",
                               label |-> "External evidence reference (unresolved) 0"],
                      evidenceState |-> "linked"]
DuplicateResult == [status |-> "complete", findings |-> <<DuplicateFinding1, DuplicateFinding2>>,
                   anchors |-> {"evidence-0"}]
ReachedHappy == phase = "published" /\ requestIndex = 1 /\ published = HappyResult
                 /\ staged = <<HappyFinding>> /\ anchors = {"evidence-0"}
                 /\ history = <<HappyResult>>
ReachedFailure == phase = "published" /\ requestIndex = 2 /\ published = MissingResult
                   /\ staged = <<MissingFinding>> /\ anchors = {}
                   /\ history = <<HappyResult, MissingResult>>
                   /\ history[1].status = "complete" /\ history[2].status = "incomplete"
ReachedEdge == phase = "published" /\ requestIndex = 1 /\ published = DuplicateResult
                /\ staged = <<DuplicateFinding1, DuplicateFinding2>>
                /\ anchors = {"evidence-0"}
                /\ published.anchors = {"evidence-0"}
                /\ Len(published.findings) = 2
                /\ published.findings[1].link.target = published.findings[2].link.target
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
====