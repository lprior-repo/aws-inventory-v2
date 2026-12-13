---- MODULE DiscoveryLeases ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Workers, DiscoveryKeys, ResolvedKeys, AbsentScopes,
          CacheCapacity, ResolvedCapacity, MaxClock, MaxTTL,
          MaxSkipped, ExpiryGuard

NoURL == "no-url"
NoEntry == <<NoURL, 0>>
NoKey == "no-key"
NoResolvedKey == "no-resolved-key"
NoResolved == "no-resolved"
URLs == {"endpoint-a", "endpoint-b"}
ResolvedValues == {"modeled-a", "modeled-b", "modeled-c"}
RequestPhases == {"Idle", "Checking", "Discovering", "Discovered", "Ready", "Inserted", "Done", "Failed", "Cancelled"}
ResolvePhases == {"Idle", "Done"}
ExpiryValues == 0..(MaxClock + MaxTTL)
CacheEntryValues == {<<u, e>> : u \in URLs, e \in ExpiryValues}
CacheValues == CacheEntryValues \cup {NoEntry}
AbsentPairs == {<<s, u>> : s \in AbsentScopes, u \in URLs}

ASSUME /\ Workers # {}
       /\ DiscoveryKeys # {}
       /\ ResolvedKeys # {}
       /\ AbsentScopes # {}
       /\ CacheCapacity > 0
       /\ ResolvedCapacity > 0
       /\ MaxClock > 0
       /\ MaxTTL > 0
       /\ MaxSkipped > 0

VARIABLES cache, clock, requestPhase, requestKey, requestStartedAt,
          candidateURL, candidateTTL, requestURL, hitKey, expiredUse,
          resolvedCache, resolvePhase, resolveKey, resolveResult,
          absent, skippedScopes, cancelled

vars == <<cache, clock, requestPhase, requestKey, requestStartedAt,
          candidateURL, candidateTTL, requestURL, hitKey, expiredUse,
          resolvedCache, resolvePhase, resolveKey, resolveResult,
          absent, skippedScopes, cancelled>>

Init ==
    /\ cache = [k \in DiscoveryKeys |-> NoEntry]
    /\ clock = 0
    /\ requestPhase = [w \in Workers |-> "Idle"]
    /\ requestKey = [w \in Workers |-> NoKey]
    /\ requestStartedAt = [w \in Workers |-> 0]
    /\ candidateURL = [w \in Workers |-> NoURL]
    /\ candidateTTL = [w \in Workers |-> 0]
    /\ requestURL = [w \in Workers |-> NoURL]
    /\ hitKey = [w \in Workers |-> NoKey]
    /\ expiredUse = FALSE
    /\ resolvedCache = [k \in ResolvedKeys |-> NoResolved]
    /\ resolvePhase = [w \in Workers |-> "Idle"]
    /\ resolveKey = [w \in Workers |-> NoResolvedKey]
    /\ resolveResult = [w \in Workers |-> NoResolved]
    /\ absent = {}
    /\ skippedScopes = 0
    /\ cancelled = FALSE

LiveCacheKeys == {k \in DiscoveryKeys : IF cache[k] = NoEntry THEN FALSE ELSE cache[k][2] > clock}
StoredCacheKeys == {k \in DiscoveryKeys : cache[k] # NoEntry}
StoredResolvedKeys == {k \in ResolvedKeys : resolvedCache[k] # NoResolved}
Oldest(S) == CHOOSE k \in S : \A other \in S : cache[k][2] <= cache[other][2]
ResolvedFor(k) ==
    IF k = "plan-east" THEN "modeled-a"
    ELSE IF k = "plan-west" THEN "modeled-b"
    ELSE "modeled-c"

StartRequest(w, k) ==
    /\ requestPhase[w] = "Idle"
    /\ k \in DiscoveryKeys
    /\ requestPhase' = [requestPhase EXCEPT ![w] = "Checking"]
    /\ requestKey' = [requestKey EXCEPT ![w] = k]
    /\ requestStartedAt' = [requestStartedAt EXCEPT ![w] = clock]
    /\ requestURL' = [requestURL EXCEPT ![w] = NoURL]
    /\ hitKey' = [hitKey EXCEPT ![w] = NoKey]
    /\ resolvePhase' = [resolvePhase EXCEPT ![w] = "Idle"]
    /\ resolveKey' = [resolveKey EXCEPT ![w] = NoResolvedKey]
    /\ resolveResult' = [resolveResult EXCEPT ![w] = NoResolved]
    /\ UNCHANGED <<cache, clock, candidateURL, candidateTTL, expiredUse,
                    resolvedCache, absent, skippedScopes, cancelled>>
CacheHit(w) ==
    /\ requestPhase[w] = "Checking"
    /\ cache[requestKey[w]] # NoEntry
    /\ IF cache[requestKey[w]] = NoEntry THEN FALSE
       ELSE ~ExpiryGuard \/ cache[requestKey[w]][2] > clock
    /\ requestPhase' = [requestPhase EXCEPT ![w] = "Ready"]
    /\ requestURL' = [requestURL EXCEPT ![w] = cache[requestKey[w]][1]]
    /\ hitKey' = [hitKey EXCEPT ![w] = requestKey[w]]
    /\ expiredUse' = (expiredUse \/ (cache[requestKey[w]][2] <= clock))
    /\ UNCHANGED <<cache, clock, requestKey, requestStartedAt, candidateURL,
                    candidateTTL, resolvedCache, resolvePhase, resolveKey,
                    resolveResult, absent, skippedScopes, cancelled>>

CacheMiss(w) ==
    /\ requestPhase[w] = "Checking"
    /\ IF cache[requestKey[w]] = NoEntry THEN TRUE
       ELSE ExpiryGuard /\ cache[requestKey[w]][2] <= clock
    /\ requestPhase' = [requestPhase EXCEPT ![w] = "Discovering"]
    /\ UNCHANGED <<cache, clock, requestKey, requestStartedAt, candidateURL,
                    candidateTTL, requestURL, hitKey, expiredUse, resolvedCache,
                    resolvePhase, resolveKey, resolveResult, absent,
                    skippedScopes, cancelled>>

DiscoveryCall(w) ==
    /\ requestPhase[w] = "Discovering"
    /\ resolvePhase[w] = "Done"
    /\ resolveKey[w] = requestKey[w]
    /\ \E url \in URLs, ttl \in 1..MaxTTL :
          /\ candidateURL' = [candidateURL EXCEPT ![w] = url]
          /\ candidateTTL' = [candidateTTL EXCEPT ![w] = ttl]
          /\ requestPhase' = [requestPhase EXCEPT ![w] = "Discovered"]
    /\ UNCHANGED <<cache, clock, requestKey, requestStartedAt, requestURL,
                    hitKey, expiredUse, resolvedCache, resolvePhase, resolveKey,
                    resolveResult, absent, skippedScopes, cancelled>>
ResolveEndpoint(w) ==
    /\ requestPhase[w] = "Discovering"
    /\ resolvePhase[w] = "Idle"
    /\ requestKey[w] \in ResolvedKeys
    /\ LET k == requestKey[w]
           computed == ResolvedFor(k)
           cached == resolvedCache[k]
           shouldCache == cached = NoResolved /\ Cardinality(StoredResolvedKeys) < ResolvedCapacity
       IN /\ resolveResult' = [resolveResult EXCEPT ![w] = IF cached = NoResolved THEN computed ELSE cached]
          /\ resolvedCache' = IF shouldCache
                THEN [resolvedCache EXCEPT ![k] = computed]
                ELSE resolvedCache
          /\ resolvePhase' = [resolvePhase EXCEPT ![w] = "Done"]
          /\ resolveKey' = [resolveKey EXCEPT ![w] = k]
    /\ UNCHANGED <<cache, clock, requestPhase, requestKey, requestStartedAt,
                    candidateURL, candidateTTL, requestURL, hitKey, expiredUse,
                    absent, skippedScopes, cancelled>>
ResolveProgress == \A w \in Workers :
    (requestPhase[w] = "Discovering" /\ resolvePhase[w] = "Idle")
        ~> (resolvePhase[w] = "Done" \/ requestPhase[w] \in {"Failed", "Cancelled"})

DiscoveryFailure(w) ==
    /\ requestPhase[w] = "Discovering"
    /\ requestPhase' = [requestPhase EXCEPT ![w] = "Failed"]
    /\ UNCHANGED <<cache, clock, requestKey, requestStartedAt, candidateURL,
                    candidateTTL, requestURL, hitKey, expiredUse, resolvedCache,
                    resolvePhase, resolveKey, resolveResult, absent,
                    skippedScopes, cancelled>>

CacheInsert(w) ==
    /\ requestPhase[w] = "Discovered"
    /\ LET k == requestKey[w]
           liveOthers == {other \in LiveCacheKeys : other # k}
           victim == IF k \in StoredCacheKeys \/ Cardinality(liveOthers) < CacheCapacity
                     THEN {} ELSE {Oldest(liveOthers)}
           entry == <<candidateURL[w], requestStartedAt[w] + candidateTTL[w]>>
       IN /\ cache' = [key \in DiscoveryKeys |->
                IF key = k THEN entry
                ELSE IF key \notin LiveCacheKeys \/ key \in victim THEN NoEntry
                ELSE cache[key]]
          /\ requestURL' = [requestURL EXCEPT ![w] = candidateURL[w]]
          /\ requestPhase' = [requestPhase EXCEPT ![w] = "Inserted"]
    /\ UNCHANGED <<clock, requestKey, requestStartedAt, candidateURL,
                    candidateTTL, hitKey, expiredUse, resolvedCache,
                    resolvePhase, resolveKey, resolveResult, absent,
                    skippedScopes, cancelled>>

FinishRequest(w) ==
    /\ requestPhase[w] \in {"Ready", "Inserted"}
    /\ requestPhase' = [requestPhase EXCEPT ![w] = "Done"]
    /\ UNCHANGED <<cache, clock, requestKey, requestStartedAt, candidateURL,
                    candidateTTL, requestURL, hitKey, expiredUse, resolvedCache,
                    resolvePhase, resolveKey, resolveResult, absent,
                    skippedScopes, cancelled>>

CancelRequest(w) ==
    /\ cancelled
    /\ requestPhase[w] \in {"Checking", "Discovering", "Discovered"}
    /\ requestPhase' = [requestPhase EXCEPT ![w] = "Cancelled"]
    /\ UNCHANGED <<cache, clock, requestKey, requestStartedAt, candidateURL,
                    candidateTTL, requestURL, hitKey, expiredUse, resolvedCache,
                    resolvePhase, resolveKey, resolveResult, absent,
                    skippedScopes, cancelled>>

RememberAbsent(pair) ==
    /\ pair \in AbsentPairs
    /\ absent' = absent \cup {pair}
    /\ UNCHANGED <<cache, clock, requestPhase, requestKey, requestStartedAt,
                    candidateURL, candidateTTL, requestURL, hitKey, expiredUse,
                    resolvedCache, resolvePhase, resolveKey, resolveResult,
                    skippedScopes, cancelled>>

SkipKnownAbsent(pair) ==
    /\ pair \in absent
    /\ skippedScopes' = IF skippedScopes < MaxSkipped THEN skippedScopes + 1 ELSE skippedScopes
    /\ UNCHANGED <<cache, clock, requestPhase, requestKey, requestStartedAt,
                    candidateURL, candidateTTL, requestURL, hitKey, expiredUse,
                    resolvedCache, resolvePhase, resolveKey, resolveResult,
                    absent, cancelled>>

AdvanceTime ==
    /\ clock < MaxClock
    /\ clock' = clock + 1
    /\ UNCHANGED <<cache, requestPhase, requestKey, requestStartedAt,
                    candidateURL, candidateTTL, requestURL, hitKey, expiredUse,
                    resolvedCache, resolvePhase, resolveKey, resolveResult,
                    absent, skippedScopes, cancelled>>

Cancel ==
    /\ ~cancelled
    /\ cancelled' = TRUE
    /\ UNCHANGED <<cache, clock, requestPhase, requestKey, requestStartedAt,
                    candidateURL, candidateTTL, requestURL, hitKey, expiredUse,
                    resolvedCache, resolvePhase, resolveKey, resolveResult,
                    absent, skippedScopes>>

Next ==
    \/ \E w \in Workers, k \in DiscoveryKeys : StartRequest(w, k)
    \/ \E w \in Workers : CacheHit(w)
    \/ \E w \in Workers : CacheMiss(w)
    \/ \E w \in Workers : DiscoveryCall(w)
    \/ \E w \in Workers : DiscoveryFailure(w)
    \/ \E w \in Workers : CacheInsert(w)
    \/ \E w \in Workers : FinishRequest(w)
    \/ \E w \in Workers : CancelRequest(w)
    \/ \E w \in Workers : ResolveEndpoint(w)
    \/ \E pair \in AbsentPairs : RememberAbsent(pair)
    \/ \E pair \in AbsentPairs : SkipKnownAbsent(pair)
    \/ AdvanceTime
    \/ Cancel
    \/ IF (\A w \in Workers : requestPhase[w] \in {"Done", "Failed", "Cancelled"})
          /\ (\A w \in Workers : resolvePhase[w] \in {"Done", "Idle"})
       THEN UNCHANGED vars ELSE FALSE

TypeOK ==
    /\ cache \in [DiscoveryKeys -> CacheValues]
    /\ clock \in 0..MaxClock
    /\ requestPhase \in [Workers -> RequestPhases]
    /\ requestKey \in [Workers -> (DiscoveryKeys \cup {NoKey})]
    /\ requestStartedAt \in [Workers -> 0..MaxClock]
    /\ candidateURL \in [Workers -> (URLs \cup {NoURL})]
    /\ candidateTTL \in [Workers -> 0..MaxTTL]
    /\ requestURL \in [Workers -> (URLs \cup {NoURL})]
    /\ hitKey \in [Workers -> (DiscoveryKeys \cup {NoKey})]
    /\ expiredUse \in BOOLEAN
    /\ resolvedCache \in [ResolvedKeys -> (ResolvedValues \cup {NoResolved})]
    /\ resolvePhase \in [Workers -> ResolvePhases]
    /\ resolveKey \in [Workers -> (ResolvedKeys \cup {NoResolvedKey})]
    /\ resolveResult \in [Workers -> (ResolvedValues \cup {NoResolved})]
    /\ absent \subseteq AbsentPairs
    /\ skippedScopes \in 0..MaxSkipped
    /\ cancelled \in BOOLEAN

CacheBound == Cardinality(StoredCacheKeys) <= CacheCapacity
ResolvedCacheBound == Cardinality(StoredResolvedKeys) <= ResolvedCapacity
NoExpiredEndpointUse == ~expiredUse
CacheKeyIsolation == \A w \in Workers : hitKey[w] = NoKey \/ hitKey[w] = requestKey[w]
TrustedEndpointOnly == \A w \in Workers : requestURL[w] \in URLs \cup {NoURL}

Safety == /\ TypeOK
          /\ CacheBound
          /\ ResolvedCacheBound
          /\ NoExpiredEndpointUse
          /\ CacheKeyIsolation
          /\ TrustedEndpointOnly

RequestProgress == \A w \in Workers :
    (requestPhase[w] # "Idle") ~> (requestPhase[w] \in {"Done", "Failed", "Cancelled"})

Spec == Init /\ [][Next]_vars
FairSpec == Spec
    /\ \A worker \in Workers :
          /\ WF_vars(CacheHit(worker) \/ CacheMiss(worker))
          /\ WF_vars(DiscoveryCall(worker) \/ DiscoveryFailure(worker) \/ CancelRequest(worker))
          /\ WF_vars(CacheInsert(worker) \/ FinishRequest(worker))
          /\ WF_vars(ResolveEndpoint(worker))
    /\ WF_vars(AdvanceTime)
    /\ WF_vars(Cancel)
THEOREM FairSpec => RequestProgress /\ ResolveProgress
====
