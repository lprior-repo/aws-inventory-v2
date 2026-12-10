---- MODULE PageAuthority ----
EXTENDS Integers, TLC
CONSTANT Overwrite
VARIABLES mask, phase, complete, prefix, memberMisses, resourceMisses, receipt
Vars == <<mask,phase,complete,prefix,memberMisses,resourceMisses,receipt>>
Bit(n) == mask \div n % 2 = 1
AsInt(v) == IF v THEN 1 ELSE 0
Expected ==
  LET a == AsInt(Bit(1) /\ Bit(2))
      p == AsInt(Bit(4) /\ Bit(8))
      count == a*p
  IN <<mask, AsInt(a=1 /\ ~Bit(16)), 1+count, 1+count, count, count, a, p>>
Init == /\ mask \in 0..31 /\ phase = "ready"
        /\ complete = TRUE /\ prefix = TRUE
        /\ memberMisses = 1 /\ resourceMisses = 1 /\ receipt = <<>>
PageOne ==
  /\ phase = "ready" /\ phase' = "page-one"
  /\ complete' = Bit(1) /\ prefix' = Bit(4)
  /\ UNCHANGED <<mask,memberMisses,resourceMisses,receipt>>
PageTwo ==
  /\ phase = "page-one" /\ phase' = "page-two"
  /\ complete' = ((Overwrite \/ complete) /\ Bit(2))
  /\ prefix' = ((Overwrite \/ prefix) /\ Bit(8))
  /\ UNCHANGED <<mask,memberMisses,resourceMisses,receipt>>
Misses ==
  /\ phase = "page-two" /\ phase' = "applied"
  /\ memberMisses' = IF complete /\ prefix THEN memberMisses+1 ELSE memberMisses
  /\ resourceMisses' = IF complete /\ prefix THEN resourceMisses+1 ELSE resourceMisses
  /\ UNCHANGED <<mask,complete,prefix,receipt>>
Receive ==
  /\ phase = "applied" /\ phase' = "received"
  /\ UNCHANGED <<mask,complete,prefix,memberMisses,resourceMisses>>
  /\ LET marker == AsInt(Bit(1) /\ Bit(2) /\ ~Bit(16))
         nom == AsInt(resourceMisses=2)
     IN receipt' = <<mask,marker,resourceMisses,memberMisses,nom,nom,AsInt(complete),AsInt(prefix)>>
  /\ PrintT(receipt')
Idle == /\ phase = "received" /\ UNCHANGED Vars
Next == PageOne \/ PageTwo \/ Misses \/ Receive \/ Idle
Spec == Init /\ [][Next]_Vars
Exact == phase = "received" => receipt = Expected
====
