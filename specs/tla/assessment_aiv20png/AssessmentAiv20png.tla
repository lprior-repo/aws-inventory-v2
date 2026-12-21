---- MODULE AssessmentAiv20png ----
EXTENDS Naturals, FiniteSets

\* ID-specific bounded model for the aiv20 Render PNG map bead: the native
\* PNG rendering adapter's preflight decision core (png/decision.rs).
\* It shows that a valid bounded request allocates, publishes a bounded PNG,
\* and that an oversized request is typed-rejected before any allocation with
\* no stale publication surviving.

CONSTANTS ReqW, ReqH, RejectW, RejectH, MaxW, MaxH, MaxPixels, MaxMemory, MaxBytes

VARIABLES phase, width, height, rawBytes, encodedBytes,
          allocated, published, attempts

vars == <<phase, width, height, rawBytes, encodedBytes,
          allocated, published, attempts>>

Phases == {"idle", "preflight", "allocating", "ready", "published", "rejected"}

\* Production limits mirrored from png/decision.rs (MAX_PNG_*).
DimsAdmitted(w, h) ==
    h > 0 /\ w > 0 /\ w <= MaxW /\ h <= MaxH /\ w <= MaxPixels \div h

\* (width * 4 + 1) * height: one filter byte per RGBA row.
RawBytes(w, h) == (w * 4 + 1) * h

\* Stored-block overhead: 5 bytes per 65535-byte deflate block + 63 fixed.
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

\* Three bounded requests: valid, oversized rejection, then valid recovery.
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

\* Bounded request passes preflight; buffers are sized before allocation.
Admit ==
  /\ phase = "preflight"
  /\ PreflightAdmitted(width, height)
  /\ rawBytes' = RawBytes(width, height)
  /\ encodedBytes' = EncodedBytes(rawBytes')
  /\ phase' = "allocating"
  /\ UNCHANGED <<allocated, published, attempts, width, height>>

\* Oversized or invalid request is typed-rejected before any allocation and
\* clears any earlier publication (no stale successful result).
Reject ==
  /\ phase = "preflight"
  /\ ~PreflightAdmitted(width, height)
  /\ phase' = "rejected"
  /\ allocated' = FALSE
  /\ published' = FALSE
  /\ rawBytes' = 0
  /\ encodedBytes' = 0
  /\ UNCHANGED <<width, height, attempts>>

\* Allocation happens only after preflight admitted the bounds.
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

NotReachedHappy == phase # "published"
NotReachedOversizedReject == ~(phase = "rejected" /\ ~DimsAdmitted(width, height))
NotReachedRecovery ==
    ~(attempts = 3 /\ phase = "published" /\ allocated /\ published
      /\ width = ReqW /\ height = ReqH /\ PreflightAdmitted(width, height))

Spec ==
    Init
    /\ [][Next]_vars
=============================================================================
