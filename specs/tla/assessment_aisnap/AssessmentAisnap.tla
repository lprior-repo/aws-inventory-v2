---- MODULE AssessmentAisnap ----
EXTENDS FiniteSets, Integers, Sequences

CONSTANTS Scenario,
          FixtureMajor,
          FixturePartitionMatches,
          FixtureCatalogMatches,
          FixturePayloadDigestsMatch,
          FixtureDirectoryVersion,
          FixtureDirectoryLength,
          FixtureRequiredBitmap,
          FixtureFrameVersion,
          FixtureCodec,
          FixtureRecordCount,
          FixtureOversizedSection,
          FixtureFrameLength,
          FixtureFileLength

VARIABLES phase,
          attempt,
          readSections,
          directoryChecked,
          identityChecked,
          sectionBytesVerified,
          catalogMatches,
          visibleEvidence,
          visibleManifest,
          visibleTimestamp,
          outcome,
          everAccepted

vars == <<phase, attempt, readSections, directoryChecked, identityChecked,
          sectionBytesVerified, catalogMatches, visibleEvidence,
          visibleManifest, visibleTimestamp, outcome, everAccepted>>

Scenarios == {"happy", "failure", "edge"}
SectionKinds == <<"identity", "sweep", "history", "tags", "edges", "authority", "records", "reserved">>
FrameTotal == IF FixtureRequiredBitmap = 63 THEN 6 ELSE 7
Sections == {SectionKinds[i] : i \in 1..FrameTotal}
Phases == {"idle", "directory", "identity", "reading", "opened", "rejected"}
Outcomes == {"none", "opened", "identity-mismatch", "size-limit", "invalid-directory", "digest-mismatch", "invalid-payload"}
MaxSections == 8
MaxSectionBytes == 67108864
MaxFileBytes == 268435456
MaxRecords == 1000000
NoManifest == [unavailable |-> TRUE]
NoTimestamp == -1

FrameLength(i) == IF i = FixtureOversizedSection THEN FixtureFrameLength ELSE 1
FrameCount(i) == IF i = 1 THEN 1 ELSE FixtureRecordCount
FrameOffset(i) == FixtureDirectoryLength + (i - 1) + (IF i > FixtureOversizedSection THEN FixtureFrameLength - 1 ELSE 0)
FrameEnd(i) == FrameOffset(i) + FrameLength(i)
FrameRecord(i) ==
  [kind |-> SectionKinds[i],
   version |-> FixtureFrameVersion,
   codec |-> FixtureCodec,
   count |-> FrameCount(i),
   offset |-> FrameOffset(i),
   length |-> FrameLength(i),
   digest |-> "fixture-digest"]
FrameManifest == [i \in 1..FrameTotal |-> FrameRecord(i)]
ManifestValue ==
  [major |-> 1,
   identity |-> [partition |-> "aws", catalog_digest |-> "expected"],
   finished_at_ms |-> 0,
   frames |-> FrameManifest]

DirectoryValid ==
  /\ FixtureDirectoryVersion = 1
  /\ FixtureRequiredBitmap \in {63, 127}
  /\ FrameEnd(FrameTotal) = FixtureFileLength
  /\ FixtureFrameVersion = 1
  /\ FixtureCodec = "cbor"
  /\ FrameTotal <= MaxSections
  /\ FixtureRecordCount <= MaxRecords
  /\ \A i \in 1..FrameTotal: FrameCount(i) <= MaxRecords
  /\ FixtureDirectoryLength > 0
  /\ FixtureDirectoryLength <= FixtureFileLength
  /\ FixtureFileLength <= MaxFileBytes
  /\ \A i \in 1..FrameTotal:
       /\ FrameLength(i) > 0
       /\ FrameLength(i) <= MaxSectionBytes
       /\ FrameOffset(i) >= FixtureDirectoryLength
       /\ FrameEnd(i) <= FixtureFileLength
       /\ FrameEnd(i) <= MaxFileBytes
  /\ \A i \in 1..(FrameTotal - 1):
       FrameOffset(i + 1) >= FrameEnd(i)

IdentityCompatible ==
  /\ FixtureMajor = 1
  /\ FixturePartitionMatches
  /\ catalogMatches

Init ==
  /\ phase = "idle"
  /\ attempt = 0
  /\ readSections = {}
  /\ directoryChecked = FALSE
  /\ identityChecked = FALSE
  /\ sectionBytesVerified = FALSE
  /\ catalogMatches = FixtureCatalogMatches
  /\ visibleEvidence = {}
  /\ visibleManifest = NoManifest
  /\ visibleTimestamp = NoTimestamp
  /\ outcome = "none"
  /\ everAccepted = FALSE

Begin ==
  /\ phase = "idle"
  /\ Scenario \in {"happy", "failure"}
  /\ phase' = "directory"
  /\ attempt' = 1
  /\ readSections' = {}
  /\ directoryChecked' = FALSE
  /\ identityChecked' = FALSE
  /\ sectionBytesVerified' = FALSE
  /\ visibleEvidence' = {}
  /\ visibleManifest' = NoManifest
  /\ visibleTimestamp' = NoTimestamp
  /\ outcome' = "none"
  /\ UNCHANGED <<catalogMatches, everAccepted>>

BeginEdge ==
  /\ phase = "idle"
  /\ Scenario = "edge"
  /\ phase' = "directory"
  /\ attempt' = 1
  /\ readSections' = {}
  /\ directoryChecked' = FALSE
  /\ identityChecked' = FALSE
  /\ sectionBytesVerified' = FALSE
  /\ visibleEvidence' = {}
  /\ visibleManifest' = NoManifest
  /\ visibleTimestamp' = NoTimestamp
  /\ outcome' = "none"
  /\ UNCHANGED <<catalogMatches, everAccepted>>

BeginAdverse ==
  /\ Scenario = "failure"
  /\ phase = "opened"
  /\ attempt = 1
  /\ phase' = "directory"
  /\ attempt' = 2
  /\ readSections' = {}
  /\ directoryChecked' = FALSE
  /\ identityChecked' = FALSE
  /\ sectionBytesVerified' = FALSE
  /\ catalogMatches' = FALSE
  /\ visibleEvidence' = {}
  /\ visibleManifest' = NoManifest
  /\ visibleTimestamp' = NoTimestamp
  /\ outcome' = "none"
  /\ UNCHANGED everAccepted

AcceptDirectory ==
  /\ phase = "directory"
  /\ DirectoryValid
  /\ phase' = "identity"
  /\ directoryChecked' = TRUE
  /\ UNCHANGED <<attempt, readSections, identityChecked, sectionBytesVerified,
                  catalogMatches, visibleEvidence, visibleManifest,
                  visibleTimestamp, outcome, everAccepted>>

RejectDirectory ==
  /\ phase = "directory"
  /\ ~DirectoryValid
  /\ phase' = "rejected"
  /\ readSections' = {}
  /\ directoryChecked' = FALSE
  /\ identityChecked' = FALSE
  /\ sectionBytesVerified' = FALSE
  /\ visibleEvidence' = {}
  /\ visibleManifest' = NoManifest
  /\ visibleTimestamp' = NoTimestamp
  /\ outcome' = IF FixtureFrameLength > MaxSectionBytes
                   \/ FixtureFileLength > MaxFileBytes
                THEN "size-limit"
                ELSE "invalid-directory"
  /\ UNCHANGED <<attempt, catalogMatches, everAccepted>>

VerifyIdentityAndAdmit ==
  /\ phase = "identity"
  /\ directoryChecked
  /\ FixturePayloadDigestsMatch
  /\ IdentityCompatible
  /\ phase' = "reading"
  /\ readSections' = {SectionKinds[1]}
  /\ identityChecked' = TRUE
  /\ sectionBytesVerified' = TRUE
  /\ UNCHANGED <<attempt, directoryChecked, catalogMatches,
                  visibleEvidence, visibleManifest, visibleTimestamp,
                  outcome, everAccepted>>

RejectIdentity ==
  /\ phase = "identity"
  /\ directoryChecked
  /\ FixturePayloadDigestsMatch
  /\ ~IdentityCompatible
  /\ phase' = "rejected"
  /\ readSections' = {SectionKinds[1]}
  /\ directoryChecked' = FALSE
  /\ identityChecked' = FALSE
  /\ sectionBytesVerified' = TRUE
  /\ visibleEvidence' = {}
  /\ visibleManifest' = NoManifest
  /\ visibleTimestamp' = NoTimestamp
  /\ outcome' = "identity-mismatch"
  /\ UNCHANGED <<attempt, catalogMatches, everAccepted>>

ReadNextSection ==
  /\ phase = "reading"
  /\ directoryChecked
  /\ identityChecked
  /\ FixturePayloadDigestsMatch
  /\ \E i \in 2..FrameTotal:
       /\ SectionKinds[i] \notin readSections
       /\ readSections' = readSections \cup {SectionKinds[i]}
  /\ phase' = "reading"
  /\ sectionBytesVerified' = TRUE
  /\ UNCHANGED <<attempt, directoryChecked, identityChecked,
                  catalogMatches, visibleEvidence, visibleManifest,
                  visibleTimestamp, outcome, everAccepted>>

RejectTypedPayload ==
  /\ phase = "reading"
  /\ directoryChecked /\ identityChecked /\ FixturePayloadDigestsMatch
  /\ readSections # Sections
  /\ phase' = "rejected"
  /\ readSections' = {}
  /\ directoryChecked' = FALSE
  /\ identityChecked' = FALSE
  /\ sectionBytesVerified' = FALSE
  /\ outcome' = "invalid-payload"
  /\ UNCHANGED <<attempt, catalogMatches, everAccepted, visibleEvidence,
                 visibleManifest, visibleTimestamp>>

RejectDigest ==
  /\ phase \in {"identity", "reading"}
  /\ directoryChecked
  /\ ~FixturePayloadDigestsMatch
  /\ phase' = "rejected"
  /\ readSections' = {}
  /\ directoryChecked' = FALSE
  /\ identityChecked' = FALSE
  /\ sectionBytesVerified' = FALSE
  /\ visibleEvidence' = {}
  /\ visibleManifest' = NoManifest
  /\ visibleTimestamp' = NoTimestamp
  /\ outcome' = "digest-mismatch"
  /\ UNCHANGED <<attempt, catalogMatches, everAccepted>>

Publish ==
  /\ phase = "reading"
  /\ readSections = Sections
  /\ phase' = "opened"
  /\ visibleEvidence' = Sections
  /\ visibleManifest' = ManifestValue
  /\ visibleTimestamp' = 0
  /\ outcome' = "opened"
  /\ everAccepted' = TRUE
  /\ UNCHANGED <<attempt, readSections, directoryChecked, identityChecked,
                  sectionBytesVerified, catalogMatches>>

TerminalStutter ==
  /\ phase \in {"opened", "rejected"}
  /\ UNCHANGED vars

Next ==
  \/ Begin
  \/ BeginEdge
  \/ BeginAdverse
  \/ AcceptDirectory
  \/ RejectDirectory
  \/ VerifyIdentityAndAdmit
  \/ RejectIdentity
  \/ ReadNextSection
  \/ RejectDigest
  \/ RejectTypedPayload
  \/ Publish
  \/ TerminalStutter

SafetySpec == Init /\ [][Next]_vars

TypeOK ==
  /\ Scenario \in Scenarios
  /\ FixtureMajor \in 0..2
  /\ FixturePartitionMatches \in BOOLEAN
  /\ FixtureCatalogMatches \in BOOLEAN
  /\ FixturePayloadDigestsMatch \in BOOLEAN
  /\ FixtureDirectoryVersion \in 0..2
  /\ FixtureDirectoryLength \in 1..MaxFileBytes
  /\ FixtureRequiredBitmap \in 0..255
  /\ FixtureFrameVersion \in 1..2
  /\ FixtureCodec \in {"cbor", "unknown"}
  /\ FixtureRecordCount \in 0..MaxRecords
  /\ FixtureOversizedSection \in 1..7
  /\ FixtureFrameLength \in 1..(MaxSectionBytes + 1)
  /\ FixtureFileLength \in 0..(MaxFileBytes + 1)
  /\ phase \in Phases
  /\ attempt \in 0..2
  /\ readSections \subseteq Sections
  /\ directoryChecked \in BOOLEAN
  /\ identityChecked \in BOOLEAN
  /\ sectionBytesVerified \in BOOLEAN
  /\ catalogMatches \in BOOLEAN
  /\ visibleEvidence \subseteq Sections
  /\ visibleManifest \in {NoManifest, ManifestValue}
  /\ visibleTimestamp \in {-1, 0}
  /\ outcome \in Outcomes
  /\ everAccepted \in BOOLEAN

SnapshotSafety ==
  /\ phase = "opened" =>
       /\ readSections = Sections
       /\ visibleEvidence = Sections
       /\ directoryChecked
       /\ identityChecked
       /\ sectionBytesVerified
       /\ visibleManifest = ManifestValue
       /\ visibleTimestamp = 0
       /\ outcome = "opened"
       /\ everAccepted
  /\ (visibleManifest # NoManifest \/ visibleTimestamp # NoTimestamp
      \/ visibleEvidence # {}) => phase = "opened"
  /\ phase = "rejected" =>
       /\ readSections \subseteq {SectionKinds[1]}
       /\ ~directoryChecked
       /\ ~identityChecked
       /\ visibleEvidence = {}
       /\ visibleManifest = NoManifest
       /\ visibleTimestamp = NoTimestamp
       /\ outcome \in {"identity-mismatch", "size-limit", "invalid-directory", "digest-mismatch", "invalid-payload"}
  /\ sectionBytesVerified =>
       /\ readSections # {}
       /\ directoryChecked \/ phase = "rejected"
  /\ (readSections = {SectionKinds[1]} /\ phase = "rejected") =>
       /\ sectionBytesVerified
       /\ outcome = "identity-mismatch"
  /\ identityChecked =>
       /\ IdentityCompatible
       /\ SectionKinds[1] \in readSections
  /\ directoryChecked => phase \in {"identity", "reading", "opened"}
  /\ (outcome = "opened") <=> (phase = "opened")

ReachedHappy ==
  /\ Scenario = "happy"
  /\ phase = "opened"
  /\ readSections = Sections
  /\ visibleEvidence = Sections
  /\ visibleManifest = ManifestValue
  /\ visibleTimestamp = 0

ReachedFailure ==
  /\ Scenario = "failure"
  /\ attempt = 2
  /\ everAccepted
  /\ phase = "rejected"
  /\ ~catalogMatches
  /\ FixtureCatalogMatches
  /\ FixtureMajor = 1
  /\ FixturePartitionMatches
  /\ outcome = "identity-mismatch"
  /\ readSections = {SectionKinds[1]}
  /\ visibleEvidence = {}
  /\ visibleManifest = NoManifest
  /\ visibleTimestamp = NoTimestamp
  /\ sectionBytesVerified

ReachedEdge ==
  /\ Scenario = "edge"
  /\ phase = "rejected"
  /\ FrameLength(FixtureOversizedSection) > MaxSectionBytes
  /\ FixtureFileLength <= MaxFileBytes
  /\ outcome = "size-limit"
  /\ readSections = {}
  /\ ~sectionBytesVerified
  /\ visibleEvidence = {}
  /\ visibleManifest = NoManifest
  /\ visibleTimestamp = NoTimestamp

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

====
