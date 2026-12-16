---- MODULE TemplateParse ----
EXTENDS Naturals, Sequences

KnownNames == {"executive", "inventory", "findings", "actions"}
AllNames == KnownNames \cup {"executives", "action", "findingsx", "", "inventor"}

VARIABLES phase, index, templateLen, names, parsed, errorIndex

vars == <<phase, index, templateLen, names, parsed, errorIndex>>

Init ==
    /\ phase = "parsing"
    /\ index = 1
    /\ templateLen \in 0..4
    /\ names \in [1..templateLen -> AllNames]
    /\ parsed = <<>>
    /\ errorIndex = 0

Advance ==
    /\ phase = "parsing"
    /\ index <= templateLen
    /\ names[index] \in KnownNames
    /\ parsed' = parsed \o <<names[index]>>
    /\ index' = index + 1
    /\ phase' = IF index = templateLen THEN "accepted" ELSE "parsing"
    /\ UNCHANGED <<templateLen, names, errorIndex>>

Reject ==
    /\ phase = "parsing"
    /\ index <= templateLen
    /\ names[index] \notin KnownNames
    /\ phase' = "rejected"
    /\ errorIndex' = index
    /\ UNCHANGED <<index, templateLen, names, parsed>>

AcceptEmpty ==
    /\ phase = "parsing"
    /\ templateLen = 0
    /\ phase' = "accepted"
    /\ UNCHANGED <<index, templateLen, names, parsed, errorIndex>>

Terminal == (phase = "accepted" \/ phase = "rejected") /\ UNCHANGED vars

Next == (Advance \/ Reject \/ AcceptEmpty \/ Terminal)

Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ phase \in {"parsing", "accepted", "rejected"}
    /\ index \in 1..5
    /\ templateLen \in 0..4
    /\ names \in [1..templateLen -> AllNames]
    /\ parsed \in Seq(KnownNames)
    /\ Len(parsed) <= templateLen
    /\ errorIndex \in 0..4

OrderedIdentifiers ==
    phase = "accepted" =>
        Len(parsed) = templateLen /\
        (\A i \in 1..templateLen : names[i] = parsed[i])

RejectAtFirstUnknown ==
    phase = "rejected" =>
        errorIndex >= 1 /\ errorIndex <= templateLen /\
        names[errorIndex] \notin KnownNames /\
        (\A j \in 1..errorIndex - 1 : names[j] \in KnownNames)

NoSilentDrop ==
    phase = "accepted" => Len(parsed) = templateLen

CanonicalOrder ==
    phase = "accepted" =>
        ((parsed = <<"executive", "inventory", "findings", "actions">>) <=>
         (templateLen = 4 /\ names[1] = "executive" /\ names[2] = "inventory"
          /\ names[3] = "findings" /\ names[4] = "actions"))

NotReachedHappy ==
    ~(phase = "accepted" /\ templateLen = 4 /\
      names[1] = "executive" /\ names[2] = "inventory" /\
      names[3] = "findings" /\ names[4] = "actions")

NotReachedFailure ==
    ~(phase = "rejected" /\ templateLen >= 2 /\
      names[1] = "executive" /\ names[2] = "executives" /\ errorIndex = 2)

NotReachedEdge ==
    ~(phase = "accepted" /\ templateLen = 0 /\ Len(parsed) = 0)

====