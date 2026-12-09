---- MODULE CredentialsCache_TTrace_1796785898 ----
EXTENDS Sequences, TLCExt, CredentialsCache, Toolbox, Naturals, TLC

_expression ==
    LET CredentialsCache_TEExpression == INSTANCE CredentialsCache_TEExpression
    IN CredentialsCache_TEExpression!expression
----

_trace ==
    LET CredentialsCache_TETrace == INSTANCE CredentialsCache_TETrace
    IN CredentialsCache_TETrace!trace
----

_inv ==
    ~(
        TLCGet("level") = Len(_TETrace)
        /\
        res = (<<"Served", "none">>)
        /\
        cache = ([st |-> "Ready", exp |-> 2, refM |-> 3, wallRef |-> 1, retryAt |-> 0, fkind |-> "none"])
        /\
        ops = (<<1, 1>>)
        /\
        pc = (<<"Idle", "Finishing">>)
        /\
        servedExpired = (TRUE)
        /\
        dl = (<<0, 4>>)
        /\
        jumps = (0)
        /\
        holder = (0)
        /\
        m = (2)
        /\
        skew = (0)
    )
----

_init ==
    /\ holder = _TETrace[1].holder
    /\ jumps = _TETrace[1].jumps
    /\ ops = _TETrace[1].ops
    /\ servedExpired = _TETrace[1].servedExpired
    /\ skew = _TETrace[1].skew
    /\ m = _TETrace[1].m
    /\ res = _TETrace[1].res
    /\ cache = _TETrace[1].cache
    /\ pc = _TETrace[1].pc
    /\ dl = _TETrace[1].dl
----

_next ==
    /\ \E i,j \in DOMAIN _TETrace:
        /\ \/ /\ j = i + 1
              /\ i = TLCGet("level")
        /\ holder  = _TETrace[i].holder
        /\ holder' = _TETrace[j].holder
        /\ jumps  = _TETrace[i].jumps
        /\ jumps' = _TETrace[j].jumps
        /\ ops  = _TETrace[i].ops
        /\ ops' = _TETrace[j].ops
        /\ servedExpired  = _TETrace[i].servedExpired
        /\ servedExpired' = _TETrace[j].servedExpired
        /\ skew  = _TETrace[i].skew
        /\ skew' = _TETrace[j].skew
        /\ m  = _TETrace[i].m
        /\ m' = _TETrace[j].m
        /\ res  = _TETrace[i].res
        /\ res' = _TETrace[j].res
        /\ cache  = _TETrace[i].cache
        /\ cache' = _TETrace[j].cache
        /\ pc  = _TETrace[i].pc
        /\ pc' = _TETrace[j].pc
        /\ dl  = _TETrace[i].dl
        /\ dl' = _TETrace[j].dl

\* Uncomment the ASSUME below to write the states of the error trace
\* to the given file in Json format. Note that you can pass any tuple
\* to `JsonSerialize`. For example, a sub-sequence of _TETrace.
    \* ASSUME
    \*     LET J == INSTANCE Json
    \*         IN J!JsonSerialize("CredentialsCache_TTrace_1796785898.json", _TETrace)

=============================================================================

 Note that you can extract this module `CredentialsCache_TEExpression`
  to a dedicated file to reuse `expression` (the module in the 
  dedicated `CredentialsCache_TEExpression.tla` file takes precedence 
  over the module `CredentialsCache_TEExpression` below).

---- MODULE CredentialsCache_TEExpression ----
EXTENDS Sequences, TLCExt, CredentialsCache, Toolbox, Naturals, TLC

expression == 
    [
        \* To hide variables of the `CredentialsCache` spec from the error trace,
        \* remove the variables below.  The trace will be written in the order
        \* of the fields of this record.
        holder |-> holder
        ,jumps |-> jumps
        ,ops |-> ops
        ,servedExpired |-> servedExpired
        ,skew |-> skew
        ,m |-> m
        ,res |-> res
        ,cache |-> cache
        ,pc |-> pc
        ,dl |-> dl
        
        \* Put additional constant-, state-, and action-level expressions here:
        \* ,_stateNumber |-> _TEPosition
        \* ,_holderUnchanged |-> holder = holder'
        
        \* Format the `holder` variable as Json value.
        \* ,_holderJson |->
        \*     LET J == INSTANCE Json
        \*     IN J!ToJson(holder)
        
        \* Lastly, you may build expressions over arbitrary sets of states by
        \* leveraging the _TETrace operator.  For example, this is how to
        \* count the number of times a spec variable changed up to the current
        \* state in the trace.
        \* ,_holderModCount |->
        \*     LET F[s \in DOMAIN _TETrace] ==
        \*         IF s = 1 THEN 0
        \*         ELSE IF _TETrace[s].holder # _TETrace[s-1].holder
        \*             THEN 1 + F[s-1] ELSE F[s-1]
        \*     IN F[_TEPosition - 1]
    ]

=============================================================================



Parsing and semantic processing can take forever if the trace below is long.
 In this case, it is advised to uncomment the module below to deserialize the
 trace from a generated binary file.

\*
\*---- MODULE CredentialsCache_TETrace ----
\*EXTENDS IOUtils, CredentialsCache, TLC
\*
\*trace == IODeserialize("CredentialsCache_TTrace_1796785898.bin", TRUE)
\*
\*=============================================================================
\*

---- MODULE CredentialsCache_TETrace ----
EXTENDS CredentialsCache, TLC

trace == 
    <<
    ([res |-> <<"none", "none">>,cache |-> [st |-> "Empty", exp |-> 0, refM |-> 0, wallRef |-> 0, retryAt |-> 0, fkind |-> "none"],ops |-> <<0, 0>>,pc |-> <<"Idle", "Idle">>,servedExpired |-> FALSE,dl |-> <<0, 0>>,jumps |-> 0,holder |-> 0,m |-> 0,skew |-> 0]),
    ([res |-> <<"none", "none">>,cache |-> [st |-> "Empty", exp |-> 0, refM |-> 0, wallRef |-> 0, retryAt |-> 0, fkind |-> "none"],ops |-> <<0, 0>>,pc |-> <<"Idle", "Idle">>,servedExpired |-> FALSE,dl |-> <<0, 0>>,jumps |-> 0,holder |-> 0,m |-> 1,skew |-> 0]),
    ([res |-> <<"none", "none">>,cache |-> [st |-> "Empty", exp |-> 0, refM |-> 0, wallRef |-> 0, retryAt |-> 0, fkind |-> "none"],ops |-> <<0, 0>>,pc |-> <<"Idle", "Idle">>,servedExpired |-> FALSE,dl |-> <<0, 0>>,jumps |-> 0,holder |-> 0,m |-> 2,skew |-> 0]),
    ([res |-> <<"none", "none">>,cache |-> [st |-> "Empty", exp |-> 0, refM |-> 0, wallRef |-> 0, retryAt |-> 0, fkind |-> "none"],ops |-> <<0, 1>>,pc |-> <<"Idle", "Waiting">>,servedExpired |-> FALSE,dl |-> <<0, 4>>,jumps |-> 0,holder |-> 0,m |-> 2,skew |-> 0]),
    ([res |-> <<"none", "none">>,cache |-> [st |-> "Empty", exp |-> 0, refM |-> 0, wallRef |-> 0, retryAt |-> 0, fkind |-> "none"],ops |-> <<0, 1>>,pc |-> <<"Idle", "Fetching">>,servedExpired |-> FALSE,dl |-> <<0, 4>>,jumps |-> 0,holder |-> 2,m |-> 2,skew |-> 0]),
    ([res |-> <<"none", "none">>,cache |-> [st |-> "Ready", exp |-> 2, refM |-> 3, wallRef |-> 1, retryAt |-> 0, fkind |-> "none"],ops |-> <<0, 1>>,pc |-> <<"Idle", "Finishing">>,servedExpired |-> FALSE,dl |-> <<0, 4>>,jumps |-> 0,holder |-> 0,m |-> 2,skew |-> 0]),
    ([res |-> <<"Served", "none">>,cache |-> [st |-> "Ready", exp |-> 2, refM |-> 3, wallRef |-> 1, retryAt |-> 0, fkind |-> "none"],ops |-> <<1, 1>>,pc |-> <<"Idle", "Finishing">>,servedExpired |-> TRUE,dl |-> <<0, 4>>,jumps |-> 0,holder |-> 0,m |-> 2,skew |-> 0])
    >>
----


=============================================================================

---- CONFIG CredentialsCache_TTrace_1796785898 ----
CONSTANTS
    Callers = { 1 , 2 }
    MaxT = 6
    ResolveTO = 2
    Backoff = 1
    RB = 1
    NonExpTTL = 3
    MaxWaiters = 1
    MaxOps = 2
    Skews = { 0 , 1 , 2 , 3 }
    SkewBase = 2
    MaxJumps = 1
    Exps = { 2 , 4 , 1000 }
    NOEXP = 1000

INVARIANT
    _inv

CHECK_DEADLOCK
    \* CHECK_DEADLOCK off because of PROPERTY or INVARIANT above.
    FALSE

INIT
    _init

NEXT
    _next

CONSTANT
    _TETrace <- _trace

ALIAS
    _expression
=============================================================================
\* Generated on Tue Dec 08 21:11:39 CST 2026