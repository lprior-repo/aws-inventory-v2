---- MODULE AssessmentAis01 ----
EXTENDS Naturals

CONSTANT AdverseModes

ModelMaxOffset == 255
FileLength == 105
DirectoryEnd == 100
PairKinds == {"Identity", "Records"}
FrameOrder == <<"Identity", "Records", "Reserved">>
Kinds == {FrameOrder[i] : i \in DOMAIN FrameOrder}
Versions == {1, 2}
Codecs == {"cbor", "other"}
Offsets == {DirectoryEnd, DirectoryEnd + 1, DirectoryEnd + 2, FileLength + 1, ModelMaxOffset}
Lengths == {0, 1, 2, ModelMaxOffset}
Counts == {0, 1}
ExpectedVersion == 1
ExpectedCodec == "cbor"
Phases == {"read", "decoded", "first-verified", "second-verified", "joined",
           "published", "rejected"}
Modes == {"pending", "valid", "repeat"} \cup AdverseModes
Reasons == {"none", "requiredMissing", "missingSection", "overlap", "overflow",
            "outOfBounds", "notAdjacent", "alias", "digestMismatch",
            "versionMismatch", "codecMismatch", "invalidCount"}

VARIABLES attempt, phase, mode, present, required, frames,
          reqFirst, reqSecond, verifiedFirst, verifiedSecond,
          visibleSet, visibleFirst, visibleSecond,
          priorSet, priorFirst, priorSecond,
          reason, emptyKind, emptyRequired, missingKind

vars == <<attempt, phase, mode, present, required, frames,
          reqFirst, reqSecond, verifiedFirst, verifiedSecond,
          visibleSet, visibleFirst, visibleSecond,
          priorSet, priorFirst, priorSecond,
          reason, emptyKind, emptyRequired, missingKind>>

FrameSpace == [kind : Kinds, version : Versions, codec : Codecs,
               offset : Offsets, length : Lengths, count : Counts,
               digestVerified : BOOLEAN]
DefaultFrame(k) == [kind |-> k, version |-> ExpectedVersion,
                    codec |-> ExpectedCodec, offset |-> DirectoryEnd,
                    length |-> 0, count |-> 0, digestVerified |-> FALSE]
DefaultPublication == DefaultFrame("Identity")

Frame(k, offset, length, count, version, codec, digestVerified) ==
    [kind |-> k, version |-> version, codec |-> codec,
     offset |-> offset, length |-> length, count |-> count,
     digestVerified |-> digestVerified]

ValidFrames(isEmpty) ==
    [k \in Kinds |->
        CASE k = "Identity" ->
             Frame(k, DirectoryEnd, 1, 1, ExpectedVersion, ExpectedCodec, TRUE)
          [] k = "Records" ->
             LET n == IF isEmpty THEN 0 ELSE 1
             IN Frame(k, DirectoryEnd + 1, n, n, ExpectedVersion, ExpectedCodec, TRUE)
          [] OTHER -> DefaultFrame(k)]

RangeEnd(offset, length) == offset + length
Overflows(offset, length) == RangeEnd(offset, length) > ModelMaxOffset

RangeFailure(k, minimum) ==
    LET f == frames[k]
        end == RangeEnd(f.offset, f.length)
    IN  IF Overflows(f.offset, f.length) THEN "overflow"
        ELSE IF f.offset < minimum THEN "overlap"
        ELSE IF ~(minimum <= f.offset /\ f.offset <= end /\ end <= FileLength)
             THEN "outOfBounds"
        ELSE "none"

FirstFrameFailure(ReasonAt(_)) ==
    LET bad == {i \in DOMAIN FrameOrder :
                    FrameOrder[i] \in present /\ ReasonAt(i) # "none"}
    IN IF bad = {} THEN "none"
       ELSE ReasonAt(CHOOSE i \in bad : \A j \in bad : i <= j)

MinimumOffset(i) ==
    LET preceding == {j \in 1..(i - 1) : FrameOrder[j] \in present}
    IN IF preceding = {} THEN DirectoryEnd
       ELSE LET j == CHOOSE p \in preceding : \A q \in preceding : p >= q
                f == frames[FrameOrder[j]]
            IN RangeEnd(f.offset, f.length)

FrameRangeReason(i) == RangeFailure(FrameOrder[i], MinimumOffset(i))

FrameMetadataReason(i) ==
    LET f == frames[FrameOrder[i]]
    IN IF f.version # ExpectedVersion THEN "versionMismatch"
       ELSE IF f.codec # ExpectedCodec THEN "codecMismatch"
       ELSE IF f.length = 0 /\ f.count # 0 THEN "invalidCount"
       ELSE "none"

DirectoryReason ==
    LET metadata == FirstFrameFailure(FrameMetadataReason)
    IN IF metadata # "none" THEN metadata
       ELSE IF ~(required \subseteq present) THEN "requiredMissing"
       ELSE FirstFrameFailure(FrameRangeReason)

FirstReason ==
    IF reqFirst \notin present THEN "missingSection"
    ELSE IF ~frames[reqFirst].digestVerified THEN "digestMismatch"
    ELSE "none"

SecondReason ==
    IF reqFirst = reqSecond THEN "alias"
    ELSE IF reqSecond \notin present THEN "missingSection"
    ELSE IF ~frames[reqSecond].digestVerified THEN "digestMismatch"
    ELSE "none"

JoinReason ==
    IF RangeEnd(frames[reqFirst].offset, frames[reqFirst].length)
       = frames[reqSecond].offset
    THEN "none"
    ELSE IF frames[reqSecond].offset
            < RangeEnd(frames[reqFirst].offset, frames[reqFirst].length)
         THEN "overlap"
         ELSE "notAdjacent"

Candidate(m) ==
    CASE m = "overlap" ->
            [present |-> PairKinds, required |-> {},
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [ValidFrames(FALSE) EXCEPT !["Records"].offset = DirectoryEnd]]
      [] m = "overflow" ->
            [present |-> {"Identity"}, required |-> {},
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [k \in Kinds |->
                 IF k = "Identity"
                 THEN Frame(k, ModelMaxOffset, 1, 1, ExpectedVersion, ExpectedCodec, TRUE)
                 ELSE DefaultFrame(k)]]
      [] m = "outOfBounds" ->
            [present |-> {"Identity"}, required |-> {},
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [k \in Kinds |->
                 IF k = "Identity"
                 THEN Frame(k, FileLength + 1, 1, 1,
                            ExpectedVersion, ExpectedCodec, TRUE)
                 ELSE DefaultFrame(k)]]
      [] m = "requiredMissing" ->
            [present |-> {"Identity"}, required |-> {"Records"},
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [k \in Kinds |->
                 IF k = "Identity"
                 THEN Frame(k, DirectoryEnd, 1, 1,
                            ExpectedVersion, ExpectedCodec, TRUE)
                 ELSE DefaultFrame(k)]]
      [] m = "missingSection" ->
            [present |-> {"Identity"}, required |-> {"Identity"},
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [k \in Kinds |->
                 IF k = "Identity"
                 THEN Frame(k, DirectoryEnd, 1, 1,
                            ExpectedVersion, ExpectedCodec, TRUE)
                 ELSE DefaultFrame(k)]]
      [] m = "notAdjacent" ->
            [present |-> PairKinds, required |-> {},
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [ValidFrames(FALSE) EXCEPT !["Records"].offset = DirectoryEnd + 2]]
      [] m = "alias" ->
            [present |-> {"Identity"}, required |-> {"Identity"},
             reqFirst |-> "Identity", reqSecond |-> "Identity",
             frames |-> [k \in Kinds |->
                 IF k = "Identity"
                 THEN Frame(k, DirectoryEnd, 1, 1,
                            ExpectedVersion, ExpectedCodec, TRUE)
                 ELSE DefaultFrame(k)]]
      [] m = "digestMismatch" ->
            [present |-> PairKinds, required |-> PairKinds,
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [ValidFrames(FALSE) EXCEPT !["Records"].digestVerified = FALSE]]
      [] m = "badVersion" ->
            [present |-> PairKinds, required |-> PairKinds,
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [ValidFrames(FALSE) EXCEPT !["Identity"].version = 2]]
      [] m = "badCodec" ->
            [present |-> PairKinds, required |-> PairKinds,
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [ValidFrames(FALSE) EXCEPT !["Identity"].codec = "other"]]
      [] m \in {"unselectedVersion", "unselectedCodec"} ->
            LET extra == Frame("Reserved", DirectoryEnd + 2, 1, 1,
                               IF m = "unselectedVersion" THEN 2 ELSE ExpectedVersion,
                               IF m = "unselectedCodec" THEN "other" ELSE ExpectedCodec,
                               TRUE)
            IN [present |-> Kinds, required |-> PairKinds,
                reqFirst |-> "Identity", reqSecond |-> "Records",
                frames |-> [ValidFrames(FALSE) EXCEPT !["Reserved"] = extra]]
      [] m = "countedEmpty" ->
            [present |-> PairKinds, required |-> PairKinds,
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [ValidFrames(TRUE) EXCEPT !["Records"].count = 1]]
      [] OTHER ->
            [present |-> {}, required |-> {},
             reqFirst |-> "Identity", reqSecond |-> "Records",
             frames |-> [k \in Kinds |-> DefaultFrame(k)]]

Init ==
    /\ attempt = 1
    /\ phase = "read"
    /\ mode = "pending"
    /\ present = {}
    /\ required = {}
    /\ frames = [k \in Kinds |-> DefaultFrame(k)]
    /\ reqFirst = "Identity"
    /\ reqSecond = "Records"
    /\ verifiedFirst = FALSE
    /\ verifiedSecond = FALSE
    /\ visibleSet = FALSE
    /\ visibleFirst = DefaultPublication
    /\ visibleSecond = Frame("Records", DirectoryEnd, 0, 0,
                             ExpectedVersion, ExpectedCodec, FALSE)
    /\ priorSet = FALSE
    /\ priorFirst = DefaultPublication
    /\ priorSecond = Frame("Records", DirectoryEnd, 0, 0,
                           ExpectedVersion, ExpectedCodec, FALSE)
    /\ reason = "none"
    /\ emptyKind = "none"
    /\ emptyRequired = FALSE
    /\ missingKind = "none"

ReadInput ==
    /\ phase = "read"
    /\ phase' = "decoded"
    /\ reason' = "none"
    /\ verifiedFirst' = FALSE
    /\ verifiedSecond' = FALSE
    /\ IF attempt = 1
       THEN /\ mode' = "valid"
            /\ present' = PairKinds
            /\ required' = PairKinds
            /\ reqFirst' = "Identity"
            /\ reqSecond' = "Records"
            /\ emptyRequired' \in BOOLEAN
            /\ frames' = ValidFrames(emptyRequired')
            /\ emptyKind' = IF emptyRequired' THEN "Records" ELSE "none"
            /\ missingKind' = "none"
       ELSE IF attempt = 2
            THEN /\ mode' = "repeat"
                 /\ UNCHANGED <<present, required, reqFirst, reqSecond, frames,
                                emptyKind, emptyRequired, missingKind>>
            ELSE /\ attempt = 3
                 /\ mode' \in AdverseModes
                 /\ LET c == Candidate(mode')
                    IN  /\ present' = c.present
                        /\ required' = c.required
                        /\ reqFirst' = c.reqFirst
                        /\ reqSecond' = c.reqSecond
                        /\ frames' = c.frames
                 /\ UNCHANGED <<emptyKind, emptyRequired, missingKind>>
    /\ UNCHANGED <<attempt, visibleSet, visibleFirst, visibleSecond,
                   priorSet, priorFirst, priorSecond>>

RejectDirectory ==
    /\ phase = "decoded"
    /\ DirectoryReason # "none"
    /\ phase' = "rejected"
    /\ reason' = DirectoryReason
    /\ UNCHANGED <<attempt, mode, present, required, frames, reqFirst, reqSecond,
                   verifiedFirst, verifiedSecond, visibleSet, visibleFirst,
                   visibleSecond, priorSet, priorFirst, priorSecond,
                   emptyKind, emptyRequired, missingKind>>

VerifyFirst ==
    /\ phase = "decoded"
    /\ DirectoryReason = "none"
    /\ FirstReason = "none"
    /\ phase' = "first-verified"
    /\ verifiedFirst' = TRUE
    /\ UNCHANGED <<attempt, mode, present, required, frames, reqFirst, reqSecond,
                   verifiedSecond, visibleSet, visibleFirst, visibleSecond,
                   priorSet, priorFirst, priorSecond, reason,
                   emptyKind, emptyRequired, missingKind>>

RejectFirst ==
    /\ phase = "decoded"
    /\ DirectoryReason = "none"
    /\ FirstReason # "none"
    /\ phase' = "rejected"
    /\ reason' = FirstReason
    /\ missingKind' = IF FirstReason = "missingSection" THEN reqFirst ELSE missingKind
    /\ UNCHANGED <<attempt, mode, present, required, frames, reqFirst, reqSecond,
                   verifiedFirst, verifiedSecond, visibleSet, visibleFirst,
                   visibleSecond, priorSet, priorFirst, priorSecond,
                   emptyKind, emptyRequired>>

VerifySecond ==
    /\ phase = "first-verified"
    /\ verifiedFirst
    /\ SecondReason = "none"
    /\ phase' = "second-verified"
    /\ verifiedSecond' = TRUE
    /\ UNCHANGED <<attempt, mode, present, required, frames, reqFirst, reqSecond,
                   verifiedFirst, visibleSet, visibleFirst, visibleSecond,
                   priorSet, priorFirst, priorSecond, reason,
                   emptyKind, emptyRequired, missingKind>>

RejectSecond ==
    /\ phase = "first-verified"
    /\ verifiedFirst
    /\ SecondReason # "none"
    /\ phase' = "rejected"
    /\ reason' = SecondReason
    /\ missingKind' = IF SecondReason = "missingSection" THEN reqSecond ELSE missingKind
    /\ UNCHANGED <<attempt, mode, present, required, frames, reqFirst, reqSecond,
                   verifiedFirst, verifiedSecond, visibleSet, visibleFirst,
                   visibleSecond, priorSet, priorFirst, priorSecond,
                   emptyKind, emptyRequired>>

JoinFrames ==
    /\ phase = "second-verified"
    /\ verifiedFirst /\ verifiedSecond
    /\ JoinReason = "none"
    /\ phase' = "joined"
    /\ UNCHANGED <<attempt, mode, present, required, frames, reqFirst, reqSecond,
                   verifiedFirst, verifiedSecond, visibleSet, visibleFirst,
                   visibleSecond, priorSet, priorFirst, priorSecond, reason,
                   emptyKind, emptyRequired, missingKind>>

RejectJoin ==
    /\ phase = "second-verified"
    /\ verifiedFirst /\ verifiedSecond
    /\ JoinReason # "none"
    /\ phase' = "rejected"
    /\ reason' = JoinReason
    /\ UNCHANGED <<attempt, mode, present, required, frames, reqFirst, reqSecond,
                   verifiedFirst, verifiedSecond, visibleSet, visibleFirst,
                   visibleSecond, priorSet, priorFirst, priorSecond,
                   emptyKind, emptyRequired, missingKind>>

Publish ==
    /\ phase = "joined"
    /\ verifiedFirst /\ verifiedSecond
    /\ phase' = "published"
    /\ reason' = "none"
    /\ visibleSet' = TRUE
    /\ visibleFirst' = frames[reqFirst]
    /\ visibleSecond' = frames[reqSecond]
    /\ UNCHANGED <<attempt, mode, present, required, frames, reqFirst, reqSecond,
                   verifiedFirst, verifiedSecond, priorSet, priorFirst, priorSecond,
                   emptyKind, emptyRequired, missingKind>>

ConsumeFirst ==
    /\ phase = "published"
    /\ attempt = 1
    /\ attempt' = 2
    /\ phase' = "read"
    /\ priorSet' = visibleSet
    /\ priorFirst' = visibleFirst
    /\ priorSecond' = visibleSecond
    /\ reason' = "none"
    /\ UNCHANGED <<mode, present, required, frames, reqFirst, reqSecond,
                   verifiedFirst, verifiedSecond, visibleSet, visibleFirst,
                   visibleSecond, emptyKind, emptyRequired, missingKind>>

ConsumeRepeat ==
    /\ phase = "published"
    /\ attempt = 2
    /\ attempt' = 3
    /\ phase' = "read"
    /\ priorSet' = visibleSet
    /\ priorFirst' = visibleFirst
    /\ priorSecond' = visibleSecond
    /\ visibleSet' = FALSE
    /\ visibleFirst' = DefaultPublication
    /\ visibleSecond' = Frame("Records", DirectoryEnd, 0, 0,
                              ExpectedVersion, ExpectedCodec, FALSE)
    /\ verifiedFirst' = FALSE
    /\ verifiedSecond' = FALSE
    /\ reason' = "none"
    /\ UNCHANGED <<mode, present, required, frames, reqFirst, reqSecond,
                   emptyKind, emptyRequired, missingKind>>

TerminalStutter ==
    /\ phase \in {"published", "rejected"}
    /\ UNCHANGED vars

Next ==
    ReadInput \/ RejectDirectory \/ VerifyFirst \/ RejectFirst
    \/ VerifySecond \/ RejectSecond \/ JoinFrames \/ RejectJoin \/ Publish
    \/ ConsumeFirst \/ ConsumeRepeat \/ TerminalStutter

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ attempt \in 1..3
    /\ phase \in Phases
    /\ mode \in Modes
    /\ present \subseteq Kinds
    /\ required \subseteq Kinds
    /\ frames \in [Kinds -> FrameSpace]
    /\ reqFirst \in PairKinds
    /\ reqSecond \in PairKinds
    /\ verifiedFirst \in BOOLEAN
    /\ verifiedSecond \in BOOLEAN
    /\ visibleSet \in BOOLEAN
    /\ visibleFirst \in FrameSpace
    /\ visibleSecond \in FrameSpace
    /\ priorSet \in BOOLEAN
    /\ priorFirst \in FrameSpace
    /\ priorSecond \in FrameSpace
    /\ reason \in Reasons
    /\ emptyKind \in Kinds \cup {"none"}
    /\ emptyRequired \in BOOLEAN
    /\ missingKind \in Kinds \cup {"none"}
    /\ \A k \in Kinds : frames[k].kind = k
    /\ visibleFirst.kind \in Kinds
    /\ visibleSecond.kind \in Kinds
    /\ priorFirst.kind \in Kinds
    /\ priorSecond.kind \in Kinds

DirectorySafety ==
    /\ (verifiedFirst =>
        \A k \in present :
            /\ frames[k].version = ExpectedVersion
            /\ frames[k].codec = ExpectedCodec
            /\ (frames[k].length = 0 => frames[k].count = 0))
    /\ (phase = "published" =>
        /\ visibleSet
        /\ verifiedFirst /\ verifiedSecond
        /\ required \subseteq present
        /\ reqFirst \in present /\ reqSecond \in present
        /\ reqFirst # reqSecond
        /\ visibleFirst = frames[reqFirst]
        /\ visibleSecond = frames[reqSecond]
        /\ visibleFirst.digestVerified /\ visibleSecond.digestVerified
        /\ DirectoryReason = "none"
        /\ RangeEnd(visibleFirst.offset, visibleFirst.length) <= ModelMaxOffset
        /\ RangeEnd(visibleFirst.offset, visibleFirst.length) <= FileLength
        /\ RangeEnd(visibleSecond.offset, visibleSecond.length) <= ModelMaxOffset
        /\ RangeEnd(visibleSecond.offset, visibleSecond.length) <= FileLength
        /\ RangeEnd(visibleFirst.offset, visibleFirst.length)
           = visibleSecond.offset)
    /\ (phase = "rejected" => reason # "none")
    /\ (phase = "joined" =>
        /\ verifiedFirst /\ verifiedSecond
        /\ JoinReason = "none")
    /\ (verifiedSecond => verifiedFirst)
    /\ (phase \in {"second-verified", "joined", "published"} =>
        verifiedFirst /\ verifiedSecond)

NoStalePublication ==
    attempt = 3 =>
        /\ ~visibleSet
        /\ visibleFirst = DefaultPublication
        /\ visibleSecond = Frame("Records", DirectoryEnd, 0, 0,
                                 ExpectedVersion, ExpectedCodec, FALSE)

RepeatEquality ==
    (attempt = 2 /\ phase = "published") =>
        /\ priorSet
        /\ visibleSet
        /\ visibleFirst = priorFirst
        /\ visibleSecond = priorSecond

NotReachedHappy ==
    ~(attempt = 2 /\ phase = "published" /\ visibleSet
      /\ visibleFirst.kind = "Identity"
      /\ visibleSecond.kind = "Records"
      /\ RangeEnd(visibleFirst.offset, visibleFirst.length)
         = visibleSecond.offset
      /\ visibleFirst.digestVerified /\ visibleSecond.digestVerified
      /\ priorSet
      /\ visibleFirst = priorFirst
      /\ visibleSecond = priorSecond)

NotReachedEdge ==
    ~(attempt = 3 /\ phase = "rejected" /\ reason = "missingSection"
      /\ emptyKind = "Records" /\ emptyRequired
      /\ missingKind = "Records" /\ reqSecond = "Records"
      /\ "Records" \notin present
      /\ priorSet /\ priorSecond.kind = "Records"
      /\ priorSecond.count = 0 /\ priorSecond.digestVerified
      /\ ~visibleSet)

NotReachedFailure ==
    ~(attempt = 3 /\ phase = "rejected"
      /\ reason \in {"overlap", "overflow"}
      /\ priorSet /\ priorFirst.digestVerified /\ priorSecond.digestVerified
      /\ ~visibleSet)

NotReachedOverlap ==
    ~(attempt = 3 /\ phase = "rejected"
      /\ mode = "overlap" /\ reason = "overlap"
      /\ frames["Identity"].offset = DirectoryEnd
      /\ frames["Records"].offset = DirectoryEnd
      /\ priorSet /\ priorFirst.digestVerified /\ priorSecond.digestVerified
      /\ ~visibleSet)

NotReachedOverflow ==
    ~(attempt = 3 /\ phase = "rejected"
      /\ mode = "overflow" /\ reason = "overflow"
      /\ frames["Identity"].offset = ModelMaxOffset
      /\ frames["Identity"].length = 1
      /\ priorSet /\ priorFirst.digestVerified /\ priorSecond.digestVerified
      /\ ~visibleSet)

RejectedAtAdmission(m, why) ==
    /\ attempt = 3 /\ phase = "rejected" /\ mode = m /\ reason = why
    /\ ~verifiedFirst /\ ~verifiedSecond
    /\ priorSet /\ priorFirst.digestVerified /\ priorSecond.digestVerified
    /\ ~visibleSet

NotReachedUnselectedVersion ==
    ~(RejectedAtAdmission("unselectedVersion", "versionMismatch")
      /\ "Reserved" \in present \ {reqFirst, reqSecond}
      /\ frames["Reserved"].version # ExpectedVersion)

NotReachedUnselectedCodec ==
    ~(RejectedAtAdmission("unselectedCodec", "codecMismatch")
      /\ "Reserved" \in present \ {reqFirst, reqSecond}
      /\ frames["Reserved"].codec # ExpectedCodec)

NotReachedCountedEmpty ==
    ~(RejectedAtAdmission("countedEmpty", "invalidCount")
      /\ "Records" \in required \cap present
      /\ priorSecond.kind = "Records"
      /\ priorSecond.length = 0 /\ priorSecond.count = 0
      /\ frames["Records"] = [priorSecond EXCEPT !.count = 1])
====
