---- MODULE AssessmentAiv20png ----
EXTENDS Naturals, FiniteSets

CONSTANTS ReqW, ReqH, RejectW, RejectH, MaxW, MaxH, MaxPixels, MaxMemory, MaxBytes

VARIABLES phase, width, height, rawBytes, encodedBytes,
          allocated, published, attempts

vars == <<phase, width, height, rawBytes, encodedBytes,
          allocated, published, attempts>>

Phases == {"idle", "preflight", "allocating", "ready", "published", "rejected"}

DimsAdmitted(w, h) ==
    h > 0 /\ w > 0 /\ w <= MaxW /\ h <= MaxH /\ w <= MaxPixels \div h

RawBytes(w, h) == (w * 4 + 1) * h

EncodedBytes(r) == r + 5 * (r \div 65535 + (IF r % 65535 > 0 THEN 1 ELSE 0)) + 63

MemoryAdmitted(r, e) ==
    /\ r <= MaxBytes
    /\ e <= MaxBytes
    /\ r <= MaxMemory
    /\ e <= MaxMemory - r

PreflightAdmitted(w, h) ==
    /\ DimsAdmitted(w, h)
    /\ MemoryAdmitted(RawBytes(w, h), EncodedBytes(RawBytes(w, h)))

Init ==
  /\ phase = "idle"
  /\ width = 0
  /\ height = 0
  /\ rawBytes = 0
  /\ encodedBytes = 0
  /\ allocated = FALSE
  /\ published = FALSE
  /\ attempts = 0

Request ==
  /\ phase \in {"idle", "published", "rejected"}
  /\ attempts < 3
  /\ phase' = "preflight"
  /\ width' = IF attempts = 1 THEN RejectW ELSE ReqW
  /\ height' = IF attempts = 1 THEN RejectH ELSE ReqH
  /\ attempts' = attempts + 1
  /\ allocated' = FALSE
  /\ published' = FALSE
  /\ rawBytes' = 0
  /\ encodedBytes' = 0

Admit ==
  /\ phase = "preflight"
  /\ PreflightAdmitted(width, height)
  /\ rawBytes' = RawBytes(width, height)
  /\ encodedBytes' = EncodedBytes(rawBytes')
  /\ phase' = "allocating"
  /\ UNCHANGED <<allocated, published, attempts, width, height>>

Reject ==
  /\ phase = "preflight"
  /\ ~PreflightAdmitted(width, height)
  /\ phase' = "rejected"
  /\ allocated' = FALSE
  /\ published' = FALSE
  /\ rawBytes' = 0
  /\ encodedBytes' = 0
  /\ UNCHANGED <<width, height, attempts>>

Allocate ==
  /\ phase = "allocating"
  /\ allocated' = TRUE
  /\ phase' = "ready"
  /\ UNCHANGED <<published, rawBytes, encodedBytes, width, height, attempts>>

Publish ==
  /\ phase = "ready"
  /\ published' = TRUE
  /\ phase' = "published"
  /\ UNCHANGED <<allocated, rawBytes, encodedBytes, width, height, attempts>>

Next ==
  \/ Request
  \/ Admit
  \/ Reject
  \/ Allocate
  \/ Publish

TypeOK ==
  /\ phase \in Phases
  /\ attempts \in 0..3
  /\ allocated \in BOOLEAN
  /\ published \in BOOLEAN

NoAllocationWhenRejected == phase = "rejected" => ~allocated
NoStalePublicationAfterRejection == phase = "rejected" => ~published
AllocationIsBounded == allocated => PreflightAdmitted(width, height)
PublicationIsBounded == published => PreflightAdmitted(width, height)
PublishedFollowsAllocation == published => allocated
BufferSizesMatchDimensions ==
    phase \in {"allocating", "ready", "published"} =>
        rawBytes = RawBytes(width, height) /\ encodedBytes = EncodedBytes(rawBytes)

IndependentCombinedMemoryBound ==
    allocated => rawBytes + encodedBytes <= MaxMemory
StoredBlockBoundary ==
    /\ EncodedBytes(65534) = 65602
    /\ EncodedBytes(65535) = 65603
    /\ EncodedBytes(65536) = 65609
NotReachedMemoryOnlyReject ==
    ~(phase = "rejected" /\ DimsAdmitted(width, height)
      /\ RawBytes(width, height) <= MaxBytes
      /\ EncodedBytes(RawBytes(width, height)) <= MaxBytes
      /\ RawBytes(width, height) + EncodedBytes(RawBytes(width, height)) > MaxMemory)

NotReachedHappy == phase # "published"
NotReachedOversizedReject == ~(phase = "rejected" /\ ~DimsAdmitted(width, height))
NotReachedRecovery ==
    ~(attempts = 3 /\ phase = "published" /\ allocated /\ published
      /\ width = ReqW /\ height = ReqH /\ PreflightAdmitted(width, height))

Spec ==
    Init
    /\ [][Next]_vars
=============================================================================
