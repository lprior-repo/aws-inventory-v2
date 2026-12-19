---- MODULE AssessmentAir20 ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario
ReportId == "aws-inventory-v2-air20"
Scenarios == {"happy", "failure", "edge", "parent-traversal-after-directory"}
Phases == {"ready", "resolving", "accepted", "rejected", "complete"}
Destination == <<"report-destination">>
AllowedExtensions == {"csv", "html", "json", "parquet", "pdf"}

ValidPath == [absolute |-> FALSE, symlink |-> FALSE, directories |-> <<"quarterly">>, filename |-> "executive.json"]
ParentTraversalPath == [absolute |-> FALSE, symlink |-> FALSE, directories |-> <<"..">>, filename |-> "executive.json"]
ParentTraversalAfterDirectoryPath == [absolute |-> FALSE, symlink |-> FALSE, directories |-> <<"quarterly", "..", "reports">>, filename |-> "executive.json"]
AbsolutePath == [absolute |-> TRUE, symlink |-> FALSE, directories |-> <<"outside">>, filename |-> "executive.json"]
DisallowedExtensionPath == [absolute |-> FALSE, symlink |-> FALSE, directories |-> <<"quarterly">>, filename |-> "executive.exe"]
EmptyStemPath == [absolute |-> FALSE, symlink |-> FALSE, directories |-> <<>>, filename |-> ".json"]
InvalidComponentPath == [absolute |-> FALSE, symlink |-> FALSE, directories |-> <<"quarterly", "">>, filename |-> "executive.json"]
SymlinkPath == [absolute |-> FALSE, symlink |-> TRUE, directories |-> <<"linked">>, filename |-> "executive.json"]
RecoveryPath == [absolute |-> FALSE, symlink |-> FALSE, directories |-> <<"recovered">>, filename |-> "summary.csv"]
PathDomain == {ValidPath, ParentTraversalPath, ParentTraversalAfterDirectoryPath, AbsolutePath, DisallowedExtensionPath, EmptyStemPath, InvalidComponentPath, SymlinkPath, RecoveryPath}

ValidRequest == [reportId |-> ReportId, id |-> "valid", path |-> ValidPath]
ParentRequest == [reportId |-> ReportId, id |-> "parent", path |-> ParentTraversalPath]
ParentAfterDirectoryRequest == [reportId |-> ReportId, id |-> "parent-after-directory", path |-> ParentTraversalAfterDirectoryPath]
AbsoluteRequest == [reportId |-> ReportId, id |-> "absolute", path |-> AbsolutePath]
ExtensionRequest == [reportId |-> ReportId, id |-> "extension", path |-> DisallowedExtensionPath]
StemRequest == [reportId |-> ReportId, id |-> "empty-stem", path |-> EmptyStemPath]
InvalidComponentRequest == [reportId |-> ReportId, id |-> "invalid-component", path |-> InvalidComponentPath]
SymlinkRequest == [reportId |-> ReportId, id |-> "symlink", path |-> SymlinkPath]
RecoveryRequest == [reportId |-> ReportId, id |-> "recovery", path |-> RecoveryPath]
RequestDomain == {ValidRequest, ParentRequest, ParentAfterDirectoryRequest, AbsoluteRequest, ExtensionRequest, StemRequest, InvalidComponentRequest, SymlinkRequest, RecoveryRequest}
Requests == CASE Scenario = "happy" -> <<ValidRequest>>
    [] Scenario = "failure" -> <<ValidRequest, ParentRequest, ParentAfterDirectoryRequest, AbsoluteRequest, ExtensionRequest, SymlinkRequest, RecoveryRequest>>
    [] Scenario = "edge" -> <<StemRequest, InvalidComponentRequest>>
    [] Scenario = "parent-traversal-after-directory" -> <<ValidRequest, ParentAfterDirectoryRequest, RecoveryRequest>>
    [] OTHER -> <<>>
NoRequest == [absent |-> TRUE]
NoPath == [absent |-> TRUE]

HasParentTraversal(path) == \E index \in 1..Len(path.directories): path.directories[index] = ".."
HasAllowedExtension(path) == \E extension \in AllowedExtensions: Len(path.filename) > Len(extension) /\ SubSeq(path.filename, Len(path.filename) - Len(extension), Len(path.filename)) = "." \o extension
HasNonemptyStem(path) == \E extension \in AllowedExtensions: Len(path.filename) > Len(extension) + 1 /\ SubSeq(path.filename, Len(path.filename) - Len(extension), Len(path.filename)) = "." \o extension
SafeComponents(path) == \A index \in 1..Len(path.directories): path.directories[index] # "" /\ path.directories[index] # "." /\ path.directories[index] # ".."
PathValid(path) == ~path.absolute /\ ~path.symlink /\ ~HasParentTraversal(path) /\ SafeComponents(path) /\ HasAllowedExtension(path) /\ HasNonemptyStem(path)
Reason(path) == IF HasParentTraversal(path) THEN "parentTraversal" ELSE IF path.absolute THEN "absolutePath" ELSE IF path.symlink THEN "symlink" ELSE IF ~SafeComponents(path) THEN "invalidComponent" ELSE IF ~HasAllowedExtension(path) THEN "disallowedExtension" ELSE IF ~HasNonemptyStem(path) THEN "emptyStem" ELSE "none"
Resolved(path) == Destination \o path.directories \o <<path.filename>>
Beneath(path) == Len(path) > Len(Destination) /\ SubSeq(path, 1, Len(Destination)) = Destination
Accepted(request) == [reportId |-> request.reportId, id |-> request.id, status |-> "resolved", path |-> Resolved(request.path), reason |-> "none", filesystemModified |-> TRUE]
Rejected(request) == [reportId |-> request.reportId, id |-> request.id, status |-> "rejected", path |-> NoPath, reason |-> Reason(request.path), filesystemModified |-> FALSE]
Expected(request) == IF PathValid(request.path) THEN Accepted(request) ELSE Rejected(request)
OutcomeDomain == {Expected(request) : request \in RequestDomain}

VARIABLES phase, cursor, request, resolved, outcomes, filesystemModified, currentModified
vars == <<phase, cursor, request, resolved, outcomes, filesystemModified, currentModified>>
TypeOK == /\ Scenario \in Scenarios /\ Requests \in Seq(RequestDomain) /\ Len(Requests) \in 1..7
    /\ phase \in Phases /\ cursor \in 1..(Len(Requests) + 1) /\ (request = NoRequest \/ request \in RequestDomain)
    /\ (resolved = NoPath \/ \E candidate \in PathDomain: PathValid(candidate) /\ resolved = Resolved(candidate))
    /\ outcomes \in Seq(OutcomeDomain) /\ Len(outcomes) <= Len(Requests) /\ filesystemModified \in BOOLEAN /\ currentModified \in BOOLEAN
OutcomesMatch == \A index \in 1..Len(outcomes): outcomes[index] = Expected(Requests[index])
AcceptedBeneath == /\ (phase = "accepted" => PathValid(request.path) /\ resolved = Resolved(request.path) /\ Beneath(resolved))
    /\ \A index \in 1..Len(outcomes): outcomes[index].status = "resolved" => Beneath(outcomes[index].path)
CurrentEffectMatches == currentModified = (phase = "accepted")
RejectedUntouched == /\ (phase = "rejected" => ~currentModified /\ resolved = NoPath /\ outcomes[cursor].status = "rejected" /\ ~outcomes[cursor].filesystemModified)
    /\ \A index \in 1..Len(outcomes): outcomes[index].status = "rejected" => outcomes[index].path = NoPath /\ ~outcomes[index].filesystemModified
NoStaleResult == phase = "rejected" => outcomes[cursor] = Expected(request) /\ outcomes[cursor].status = "rejected" /\ resolved = NoPath
FilesystemMatches == filesystemModified = (\E index \in 1..Len(outcomes): outcomes[index].filesystemModified)
Safety == TypeOK /\ OutcomesMatch /\ AcceptedBeneath /\ RejectedUntouched /\ NoStaleResult /\ FilesystemMatches /\ CurrentEffectMatches

Init == /\ phase = "ready" /\ cursor = 1 /\ request = NoRequest /\ resolved = NoPath /\ outcomes = <<>> /\ filesystemModified = FALSE /\ currentModified = FALSE
Begin == /\ phase = "ready" /\ cursor <= Len(Requests) /\ request = NoRequest /\ phase' = "resolving" /\ request' = Requests[cursor] /\ resolved' = NoPath /\ currentModified' = FALSE /\ UNCHANGED <<cursor, outcomes, filesystemModified>>
Resolve == /\ phase = "resolving" /\ PathValid(request.path) /\ phase' = "accepted" /\ resolved' = Resolved(request.path)
    /\ outcomes' = Append(outcomes, Accepted(request)) /\ filesystemModified' = TRUE /\ currentModified' = TRUE /\ UNCHANGED <<cursor, request>>
Reject == /\ phase = "resolving" /\ ~PathValid(request.path) /\ phase' = "rejected" /\ resolved' = NoPath
    /\ outcomes' = Append(outcomes, Rejected(request)) /\ currentModified' = FALSE /\ UNCHANGED <<cursor, request, filesystemModified>>
Finish == /\ phase \in {"accepted", "rejected"} /\ phase' = IF cursor = Len(Requests) THEN "complete" ELSE "ready"
    /\ cursor' = cursor + 1 /\ request' = NoRequest /\ resolved' = NoPath /\ currentModified' = FALSE /\ UNCHANGED <<outcomes, filesystemModified>>
Terminal == /\ phase = "complete" /\ UNCHANGED vars
Next == Begin \/ Resolve \/ Reject \/ Finish \/ Terminal
Spec == Init /\ [][Next]_vars

ReachedHappy == Scenario = "happy" /\ phase = "complete" /\ outcomes = <<Expected(ValidRequest)>> /\ Beneath(outcomes[1].path) /\ filesystemModified
ReachedFailure == Scenario = "failure" /\ phase = "complete" /\ Len(outcomes) = 7 /\ outcomes[2].reason = "parentTraversal" /\ outcomes[3].reason = "parentTraversal" /\ outcomes[4].reason = "absolutePath" /\ outcomes[5].reason = "disallowedExtension" /\ outcomes[6].reason = "symlink" /\ outcomes[7].id = "recovery" /\ outcomes[7].status = "resolved" /\ outcomes[2].path = NoPath /\ outcomes[3].path = NoPath /\ ~outcomes[2].filesystemModified /\ ~outcomes[3].filesystemModified /\ filesystemModified
ReachedEdge == Scenario = "edge" /\ phase = "complete" /\ Len(outcomes) = 2 /\ outcomes[1].reason = "emptyStem" /\ outcomes[1].path = NoPath /\ outcomes[2].reason = "invalidComponent" /\ outcomes[2].path = NoPath /\ ~filesystemModified
ReachedTraversalAfterDirectory == Scenario = "parent-traversal-after-directory" /\ phase = "complete" /\ Len(outcomes) = 3 /\ outcomes[1].status = "resolved" /\ outcomes[2].reason = "parentTraversal" /\ outcomes[2].path = NoPath /\ ~outcomes[2].filesystemModified /\ outcomes[3].id = "recovery" /\ outcomes[3].status = "resolved" /\ outcomes[3].filesystemModified /\ filesystemModified
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
NotReachedTraversalAfterDirectory == ~ReachedTraversalAfterDirectory
====
