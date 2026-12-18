---- MODULE DeliveryBounds ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario
Scenarios == {"happy", "failure", "edge", "streamFailure"}
MaxFiles == 2
MaxChunks == 2
MaxBytes == 4
Empty == <<>>
PrefixChunks == <<<<1, 2>>>>
AcceptedChunks == <<<<1, 2>>, <<3, 4>>>>
OversizedChunks == <<<<1, 2>>, <<3, 4, 5>>>>
PositiveChunks == <<<<1>>>>

Limits(scenario) ==
  IF scenario = "edge" THEN [bytes |-> 0, files |-> 0]
  ELSE [bytes |-> MaxBytes, files |-> 1]

ByteTotal(chunks) ==
  IF Len(chunks) = 0 THEN 0
  ELSE IF Len(chunks) = 1 THEN Len(chunks[1])
  ELSE Len(chunks[1]) + Len(chunks[2])

WithinBounds(chunks, fileCount, limits) ==
  /\ Len(chunks) <= MaxChunks
  /\ ByteTotal(chunks) <= limits.bytes
  /\ fileCount <= limits.files

NoPlan == [approved |-> FALSE, bytes |-> 0, files |-> 0]
NoOutput == [complete |-> FALSE, bytes |-> 0, chunks |-> Empty, files |-> 0]
EmptyReport == [complete |-> TRUE, bytes |-> 0, chunks |-> Empty, files |-> 0]
AcceptedReport == [complete |-> TRUE, bytes |-> 4, chunks |-> AcceptedChunks, files |-> 1]
PartialReport(prefix, bytes) == [complete |-> FALSE, bytes |-> bytes, chunks |-> prefix, files |-> 0]

VARIABLES phase, chunks, fileCount, expectedBytes, bytesWritten,
          plan, staging, destination, priorDestination, rejected, mode,
          failureKind, failureActual, failureLimit, cursor, acceptedEver
vars == <<phase, chunks, fileCount, expectedBytes, bytesWritten,
          plan, staging, destination, priorDestination, rejected, mode,
          failureKind, failureActual, failureLimit, cursor, acceptedEver>>

Init ==
  /\ Scenario \in Scenarios
  /\ phase = "ready"
  /\ chunks = Empty
  /\ fileCount = 0
  /\ expectedBytes = 0
  /\ bytesWritten = 0
  /\ plan = NoPlan
  /\ staging = NoOutput
  /\ destination = NoOutput
  /\ priorDestination = NoOutput
  /\ rejected = FALSE
  /\ mode = "preflight"
  /\ failureKind = "none"
  /\ failureActual = 0
  /\ failureLimit = 0
  /\ cursor = 0
  /\ acceptedEver = FALSE

Admit(chosenChunks, chosenFiles) ==
  LET total == ByteTotal(chosenChunks)
  IN /\ phase = "ready"
     /\ mode = "preflight"
     /\ WithinBounds(chosenChunks, chosenFiles, Limits(Scenario))
     /\ chunks' = chosenChunks
     /\ fileCount' = chosenFiles
     /\ expectedBytes' = total
     /\ bytesWritten' = 0
     /\ plan' = [approved |-> TRUE, bytes |-> total, files |-> chosenFiles]
     /\ staging' = IF Len(chosenChunks) = 0 THEN EmptyReport ELSE NoOutput
     /\ destination' = destination
     /\ priorDestination' = destination
     /\ mode' = "preflight"
     /\ rejected' = FALSE
     /\ failureKind' = "none"
     /\ failureActual' = 0
     /\ failureLimit' = 0
     /\ phase' = IF Len(chosenChunks) = 0 THEN "readyToFinish" ELSE "admitted"
     /\ cursor' = 0
     /\ acceptedEver' = acceptedEver

AdmitSuccess ==
  /\ Scenario \in {"happy", "failure", "streamFailure"}
  /\ Admit(AcceptedChunks, 1)

AdmitZero ==
  /\ Scenario = "edge"
  /\ Admit(Empty, 0)

RenderChunk(index) ==
  /\ phase = "admitted"
  /\ index = cursor + 1
  /\ index <= Len(chunks)
  /\ LET nextBytes == bytesWritten + Len(chunks[index])
     IN /\ nextBytes <= plan.bytes
        /\ nextBytes <= Limits(Scenario).bytes
        /\ bytesWritten' = nextBytes
        /\ staging' = IF index = Len(chunks)
             THEN [complete |-> TRUE, bytes |-> nextBytes, chunks |-> chunks, files |-> fileCount]
             ELSE PartialReport(SubSeq(chunks, 1, index), nextBytes)
        /\ cursor' = index
        /\ phase' = IF index = Len(chunks) THEN "readyToFinish" ELSE "admitted"
  /\ UNCHANGED <<chunks, fileCount, expectedBytes, plan, destination,
                 priorDestination, rejected, mode, failureKind, failureActual,
                 failureLimit, acceptedEver>>

PublishOutput ==
  /\ phase = "readyToFinish"
  /\ bytesWritten = expectedBytes
  /\ staging.complete
  /\ destination' = staging
  /\ plan' = NoPlan
  /\ phase' = "complete"
  /\ acceptedEver' = TRUE
  /\ UNCHANGED <<chunks, fileCount, expectedBytes, bytesWritten, staging,
                 priorDestination, rejected, mode, failureKind,
                 failureActual, failureLimit, cursor>>

BeginNextRequest ==
  /\ Scenario \in {"failure", "streamFailure"}
  /\ phase = "complete"
  /\ destination.complete
  /\ phase' = "ready"
  /\ chunks' = Empty
  /\ fileCount' = 0
  /\ expectedBytes' = 0
  /\ bytesWritten' = 0
  /\ plan' = NoPlan
  /\ staging' = NoOutput
  /\ priorDestination' = destination
  /\ rejected' = FALSE
  /\ mode' = "preflight"
  /\ failureKind' = "none"
  /\ failureActual' = 0
  /\ failureLimit' = 0
  /\ cursor' = 0
  /\ UNCHANGED <<destination, acceptedEver>>

RejectOversized ==
  /\ Scenario = "failure"
  /\ phase = "ready"
  /\ acceptedEver
  /\ destination = AcceptedReport
  /\ destination = priorDestination
  /\ ~WithinBounds(OversizedChunks, 1, Limits(Scenario))
  /\ phase' = "rejected"
  /\ chunks' = OversizedChunks
  /\ fileCount' = 1
  /\ expectedBytes' = ByteTotal(OversizedChunks)
  /\ bytesWritten' = 0
  /\ plan' = NoPlan
  /\ staging' = NoOutput
  /\ rejected' = TRUE
  /\ mode' = "preflight"
  /\ failureKind' = "byte_limit"
  /\ failureActual' = ByteTotal(OversizedChunks)
  /\ failureLimit' = Limits(Scenario).bytes
  /\ cursor' = 0
  /\ UNCHANGED <<destination, priorDestination, acceptedEver>>

RejectSecondFile ==
  /\ Scenario = "failure"
  /\ phase = "ready"
  /\ acceptedEver
  /\ destination = AcceptedReport
  /\ destination = priorDestination
  /\ WithinBounds(PositiveChunks, 1, Limits(Scenario))
  /\ ~WithinBounds(PositiveChunks, 2, Limits(Scenario))
  /\ phase' = "rejected"
  /\ chunks' = PositiveChunks
  /\ fileCount' = 2
  /\ expectedBytes' = ByteTotal(PositiveChunks)
  /\ bytesWritten' = 0
  /\ plan' = NoPlan
  /\ staging' = NoOutput
  /\ rejected' = TRUE
  /\ mode' = "preflight"
  /\ failureKind' = "file_limit"
  /\ failureActual' = 2
  /\ failureLimit' = Limits(Scenario).files
  /\ cursor' = 0
  /\ UNCHANGED <<destination, priorDestination, acceptedEver>>

BeginStreamingAfterValid ==
  /\ Scenario = "streamFailure"
  /\ phase = "ready"
  /\ acceptedEver
  /\ destination = AcceptedReport
  /\ destination = priorDestination
  /\ chunks' = OversizedChunks
  /\ fileCount' = 1
  /\ expectedBytes' = ByteTotal(OversizedChunks)
  /\ bytesWritten' = 0
  /\ plan' = NoPlan
  /\ staging' = NoOutput
  /\ phase' = "streaming"
  /\ mode' = "streaming"
  /\ rejected' = FALSE
  /\ failureKind' = "none"
  /\ failureActual' = 0
  /\ failureLimit' = 0
  /\ cursor' = 0
  /\ UNCHANGED <<destination, priorDestination, acceptedEver>>

RenderStreamChunk(index) ==
  /\ phase = "streaming"
  /\ index = cursor + 1
  /\ index <= Len(chunks)
  /\ LET nextBytes == bytesWritten + Len(chunks[index])
     IN /\ nextBytes <= Limits(Scenario).bytes
        /\ bytesWritten' = nextBytes
        /\ staging' = PartialReport(SubSeq(chunks, 1, index), nextBytes)
        /\ cursor' = index
        /\ phase' = "streaming"
  /\ UNCHANGED <<chunks, fileCount, expectedBytes, plan, destination,
                 priorDestination, rejected, mode, failureKind, failureActual,
                 failureLimit, acceptedEver>>

RejectStreamingByteLimit(index) ==
  /\ phase = "streaming"
  /\ index = cursor + 1
  /\ index <= Len(chunks)
  /\ bytesWritten + Len(chunks[index]) > Limits(Scenario).bytes
  /\ phase' = "writeFailed"
  /\ rejected' = TRUE
  /\ failureKind' = "byte_limit"
  /\ failureActual' = bytesWritten + Len(chunks[index])
  /\ failureLimit' = Limits(Scenario).bytes
  /\ UNCHANGED <<chunks, fileCount, expectedBytes, bytesWritten, plan,
                 staging, destination, priorDestination, mode, cursor,
                 acceptedEver>>

AbortOutput ==
  /\ phase \in {"admitted", "readyToFinish", "streaming", "writeFailed"}
  /\ phase' = "aborted"
  /\ plan' = NoPlan
  /\ staging' = NoOutput
  /\ bytesWritten' = 0
  /\ rejected' = TRUE
  /\ UNCHANGED <<chunks, fileCount, expectedBytes, destination,
                 priorDestination, mode, failureKind, failureActual,
                 failureLimit, cursor, acceptedEver>>

Recover ==
  /\ phase \in {"rejected", "writeFailed", "aborted"}
  /\ phase' = "ready"
  /\ chunks' = Empty
  /\ fileCount' = 0
  /\ expectedBytes' = 0
  /\ bytesWritten' = 0
  /\ plan' = NoPlan
  /\ staging' = NoOutput
  /\ rejected' = FALSE
  /\ mode' = "preflight"
  /\ failureKind' = "none"
  /\ failureActual' = 0
  /\ failureLimit' = 0
  /\ cursor' = 0
  /\ UNCHANGED <<destination, priorDestination, acceptedEver>>

Next ==
  \/ AdmitSuccess
  \/ AdmitZero
  \/ Admit(OversizedChunks, 1)
  \/ Admit(AcceptedChunks, 2)
  \/ BeginStreamingAfterValid
  \/ \E index \in 1..MaxChunks: RenderChunk(index)
  \/ \E index \in 1..MaxChunks: RenderStreamChunk(index)
  \/ \E index \in 1..MaxChunks: RejectStreamingByteLimit(index)
  \/ PublishOutput
  \/ BeginNextRequest
  \/ RejectOversized
  \/ RejectSecondFile
  \/ AbortOutput
  \/ Recover
  \/ (phase \in {"complete", "rejected", "writeFailed", "aborted"} /\ UNCHANGED vars)

Spec == Init /\ [][Next]_vars

OutputType(output) ==
  /\ output.complete \in BOOLEAN
  /\ output.bytes \in 0..MaxBytes
  /\ output.chunks \in {Empty, PrefixChunks, AcceptedChunks}
  /\ output.files \in 0..MaxFiles
  /\ output.complete => output.bytes = ByteTotal(output.chunks)

TypeOK ==
  /\ Scenario \in Scenarios
  /\ phase \in {"ready", "admitted", "readyToFinish", "complete", "rejected", "streaming", "writeFailed", "aborted"}
  /\ mode \in {"preflight", "streaming"}
  /\ fileCount \in 0..MaxFiles
  /\ expectedBytes \in 0..6
  /\ bytesWritten \in 0..MaxBytes
  /\ plan = NoPlan \/ (plan.approved = TRUE /\ plan.bytes \in 0..MaxBytes /\ plan.files \in 0..MaxFiles)
  /\ OutputType(staging)
  /\ OutputType(destination)
  /\ OutputType(priorDestination)
  /\ rejected \in BOOLEAN
  /\ failureKind \in {"none", "byte_limit", "file_limit"}
  /\ failureActual \in 0..6
  /\ failureLimit \in 0..MaxBytes
  /\ cursor \in 0..MaxChunks
  /\ acceptedEver \in BOOLEAN

AdmissionMatchesLimits ==
  phase \in {"admitted", "readyToFinish"} =>
    /\ plan.approved
    /\ plan.bytes = ByteTotal(chunks)
    /\ plan.files = fileCount
    /\ expectedBytes = ByteTotal(chunks)
    /\ WithinBounds(chunks, fileCount, Limits(Scenario))

PreflightRejectedResultTyped ==
  phase = "rejected" =>
    /\ plan = NoPlan
    /\ (failureKind = "byte_limit" => failureActual > failureLimit)
    /\ (failureKind = "file_limit" => failureActual > failureLimit)
NoPartialPublication ==
  phase \in {"ready", "admitted", "readyToFinish", "rejected", "streaming", "writeFailed", "aborted"} =>
    destination = priorDestination

NoStaleSuccessAfterReject ==
  rejected => plan = NoPlan /\ destination = priorDestination
WrittenNeverExceedsLimit == bytesWritten <= Limits(Scenario).bytes
PreflightFailureClearsStaging ==
  phase = "rejected" => staging = NoOutput /\ bytesWritten = 0
StreamingFailureRetainsPrefix ==
  phase = "writeFailed" =>
    /\ rejected
    /\ plan = NoPlan
    /\ staging = PartialReport(PrefixChunks, 2)
    /\ bytesWritten = 2
    /\ failureKind = "byte_limit"
    /\ failureActual = 5
    /\ failureLimit = MaxBytes
    /\ destination = priorDestination
PublishedReportMatchesCompleteRequest ==
  phase = "complete" =>
    /\ staging.complete
    /\ staging.bytes = expectedBytes
    /\ staging.chunks = chunks
    /\ staging.files = fileCount
    /\ destination = staging
    /\ bytesWritten = expectedBytes
AbortClearsReservation ==
  phase = "aborted" => plan = NoPlan /\ staging = NoOutput /\ bytesWritten = 0
FailurePreservesPreparedDestination ==
  phase \in {"rejected", "writeFailed", "aborted"} => destination = priorDestination

CompletedFrameMatchesAdmittedChunks ==
  phase = "complete" => destination.chunks = chunks

Safety ==
  /\ TypeOK
  /\ AdmissionMatchesLimits
  /\ NoPartialPublication
  /\ NoStaleSuccessAfterReject
  /\ PreflightRejectedResultTyped
  /\ WrittenNeverExceedsLimit
  /\ PreflightFailureClearsStaging
  /\ StreamingFailureRetainsPrefix
  /\ PublishedReportMatchesCompleteRequest
  /\ CompletedFrameMatchesAdmittedChunks
  /\ AbortClearsReservation
  /\ FailurePreservesPreparedDestination

HappyWitness ==
  Scenario = "happy" /\ phase = "complete"
  /\ destination = AcceptedReport
FailureWitness ==
  Scenario = "failure" /\ phase = "rejected" /\ rejected
  /\ acceptedEver /\ plan = NoPlan /\ staging = NoOutput
  /\ priorDestination = AcceptedReport /\ destination = priorDestination
  /\ failureKind = "byte_limit" /\ failureActual = 5 /\ failureLimit = MaxBytes
EdgeWitness ==
  Scenario = "edge" /\ phase = "complete"
  /\ destination = EmptyReport
StreamFailureWitness ==
  Scenario = "streamFailure" /\ phase = "writeFailed" /\ rejected
  /\ staging = PartialReport(PrefixChunks, 2)
  /\ bytesWritten = 2
  /\ acceptedEver /\ plan = NoPlan
  /\ priorDestination = AcceptedReport /\ destination = priorDestination
  /\ failureKind = "byte_limit" /\ failureActual = 5 /\ failureLimit = MaxBytes
RecoveredStreamFailure ==
  Scenario = "streamFailure" /\ phase = "ready" /\ acceptedEver
  /\ destination = AcceptedReport /\ priorDestination = AcceptedReport
  /\ plan = NoPlan /\ staging = NoOutput /\ bytesWritten = 0 /\ ~rejected
FileLimitWitness ==
  Scenario = "failure" /\ phase = "rejected" /\ failureKind = "file_limit"
  /\ failureActual = 2 /\ failureLimit = 1 /\ plan = NoPlan
  /\ destination = AcceptedReport /\ priorDestination = AcceptedReport
NotReachedFileLimit == ~FileLimitWitness
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedEdge == ~EdgeWitness
NotReachedStreamFailure == ~StreamFailureWitness
NotReachedRecoveredStreamFailure == ~RecoveredStreamFailure
====
