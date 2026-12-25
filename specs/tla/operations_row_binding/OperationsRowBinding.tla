--------------------- MODULE OperationsRowBinding ---------------------
EXTENDS Naturals, TLC

CONSTANTS CheckEpoch, CheckRebound, StaleGuard
VARIABLE state
vars == <<state>>

EmptyReport == [view |-> 0, route |-> 0, db |-> 0]
EmptyClick == [epoch |-> 0, route |-> 0]
NoOpen == [route |-> 0, pressed |-> 0, drawn |-> 0,
           capturedEpoch |-> 0, activeEpoch |-> 0]
NoLoad == 2

Init ==
    state = [db |-> 0, view |-> 0, epoch |-> 0, loadDb |-> NoLoad,
             report |-> EmptyReport,
             painted |-> EmptyClick, held |-> EmptyClick,
             opened |-> NoOpen]

StartLoad(route) ==
    /\ route \in 1..2
    /\ (state.loadDb = NoLoad \/ state.loadDb # state.db)
    /\ state' = [state EXCEPT !.loadDb = state.db]

Load(route) ==
    /\ route \in 1..2
    /\ state.loadDb # NoLoad
    /\ (~StaleGuard \/ state.loadDb = state.db)
    /\ state' = [state EXCEPT !.report = [view |-> state.view, route |-> route,
                                          db |-> state.loadDb],
                              !.opened = NoOpen,
                              !.loadDb = NoLoad]

ChangeView ==
    /\ state.epoch < 2
    /\ state' = [state EXCEPT !.view = 1 - @, !.epoch = @ + 1,
                              !.opened = NoOpen]

ChangeDatabase ==
    /\ state.epoch < 2
    /\ state' = [state EXCEPT !.db = 1 - @, !.epoch = @ + 1,
                              !.report = EmptyReport, !.opened = NoOpen]

Repaint ==
    LET bound == IF state.report.route # 0 /\ state.report.view = state.view
                 THEN [epoch |-> state.epoch, route |-> state.report.route]
                 ELSE EmptyClick
    IN state' = [state EXCEPT !.painted = bound, !.opened = NoOpen]

Press ==
    /\ state.held = EmptyClick
    /\ state.painted # EmptyClick
    /\ state' = [state EXCEPT !.held = state.painted, !.opened = NoOpen]

Activate(captured, remainsHeld) ==
    LET allowed == captured.route # 0
                   /\ state.painted.route # 0
                   /\ (~CheckEpoch \/ captured.epoch = state.epoch)
                   /\ (~CheckRebound \/ captured = state.painted)
        receipt == [route |-> captured.route, pressed |-> captured.route,
                    drawn |-> state.painted.route,
                    capturedEpoch |-> captured.epoch, activeEpoch |-> state.epoch]
    IN state' = [state EXCEPT !.opened = IF allowed THEN receipt ELSE NoOpen,
                             !.held = remainsHeld]

Release ==
    /\ state.held # EmptyClick
    /\ Activate(state.held, EmptyClick)

AccessPress == Activate(state.painted, state.held)

Next == (\E route \in 1..2 : (StartLoad(route) \/ Load(route)))
        \/ ChangeView \/ ChangeDatabase \/ Repaint \/ Press \/ Release \/ AccessPress

Spec == Init /\ [][Next]_vars

ScopeUnchanged ==
    LET o == state.opened IN o.route = 0 \/ (o.route = o.pressed /\ o.route = o.drawn)

ContextUnchanged ==
    LET o == state.opened IN o.route = 0 \/ o.capturedEpoch = o.activeEpoch

ReportMatchesDatabase == state.report.route = 0 \/ state.report.db = state.db
=======================================================================