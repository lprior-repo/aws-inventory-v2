---- MODULE SweepPendingReport ----
EXTENDS Integers, TLC
CONSTANT ForgivePending
VARIABLE row, receipt
vars == <<row, receipt>>
(*  Pending code 2 is the native maximal u64, not a small pending count. *)
Rows == {<<p, b, r>> : p \in 0..2, b \in 0..1, r \in {0, 7}}
Init == /\ row \in Rows
        /\ receipt = <<-1, -1>>
Decision(i) ==
    IF i[1] = 0 THEN <<0, i[3]>>
    ELSE IF i[2] = 1 \/ ForgivePending THEN <<0, i[1]>>
    ELSE <<1, i[3]>>
Emit == /\ receipt = <<-1, -1>>
        /\ receipt' = Decision(row)
        /\ PrintT(<<"SWEEP_PENDING", row, receipt'>>)
        /\ UNCHANGED row
Done == /\ receipt # <<-1, -1>>
        /\ UNCHANGED vars
Next == Emit \/ Done
Reportability == receipt = <<-1, -1>> \/
    (IF row[1] = 0 THEN receipt = <<0, row[3]>>
     ELSE IF row[2] = 1 THEN receipt = <<0, row[1]>>
     ELSE receipt = <<1, row[3]>>)
====
