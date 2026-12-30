---- MODULE BattleLifecycle ----
(*
 * Formal state machine of engine-rust's turn, card-transaction, invocation-frame
 * stack, and action-again protocol.
 *
 * Mirrors:
 *  - engine-rust/src/replay/flow_turns.rs   (execute_actor_turn, MAX_ACTIONS_PER_TURN)
 *  - engine-rust/src/replay/flow.rs         (execute_card_transaction, CARD_PLAY_PHASES)
 *  - engine-rust/src/replay/effect_invocation.rs (effect_invocation_stack, temporary unwind)
 *  - engine-rust/src/replay/action_again.rs (priority single-source consumption & blockers)
 *)
EXTENDS Integers, Sequences, FiniteSets, TLC

CONSTANTS MaxTurns, MaxActionsPerTurn, MaxDepth

TurnStages ==
    {"Idle", "TurnStart", "CardPreflight", "CardPrepare",
     "CardEffect", "CardFinish", "TurnEnd", "BattleEnd", "StrictError"}

FrameKinds == {"Played", "Repeated", "Temporary"}
FramePhases == {"BeforeBody", "Body", "CaughtException", "AfterHooks", "Settlement"}

VARIABLES stage, turn, actionsThisTurn, strictMode, rankedRules,
          stack, slotUsed, savedOuterWindow, activeWindow,
          carryDirty, consumedCount, everTerminal

vars ==
    <<stage, turn, actionsThisTurn, strictMode, rankedRules,
      stack, slotUsed, savedOuterWindow, activeWindow,
      carryDirty, consumedCount, everTerminal>>

FrameRecord == [kind: FrameKinds, phase: FramePhases, savedUsed: BOOLEAN]

TypeOK ==
    /\ stage \in TurnStages
    /\ turn \in 0..MaxTurns
    /\ actionsThisTurn \in 0..MaxActionsPerTurn
    /\ strictMode \in BOOLEAN
    /\ rankedRules \in BOOLEAN
    /\ Len(stack) \in 0..MaxDepth
    /\ \A i \in 1..Len(stack) : stack[i] \in FrameRecord
    /\ slotUsed \in BOOLEAN
    /\ savedOuterWindow \in BOOLEAN
    /\ activeWindow \in BOOLEAN
    /\ carryDirty \in BOOLEAN
    /\ consumedCount \in 0..1
    /\ everTerminal \in BOOLEAN

Init ==
    /\ stage = "Idle"
    /\ turn = 0
    /\ actionsThisTurn = 0
    /\ strictMode \in BOOLEAN
    /\ rankedRules \in BOOLEAN
    /\ stack = <<>>
    /\ slotUsed = FALSE
    /\ savedOuterWindow = FALSE
    /\ activeWindow = FALSE
    /\ carryDirty = FALSE
    /\ consumedCount = 0
    /\ everTerminal = FALSE

StartTurn ==
    /\ stage = "Idle"
    /\ IF turn >= MaxTurns
       THEN /\ stage' = "BattleEnd"
            /\ everTerminal' = TRUE
            /\ UNCHANGED <<turn, actionsThisTurn, strictMode, rankedRules,
                         stack, slotUsed, savedOuterWindow, activeWindow,
                         carryDirty, consumedCount>>
       ELSE /\ turn' = turn + 1
            /\ actionsThisTurn' = 0
            /\ stage' = "TurnStart"
            /\ UNCHANGED <<strictMode, rankedRules, stack, slotUsed,
                         savedOuterWindow, activeWindow, carryDirty,
                         consumedCount, everTerminal>>

TurnStartToBattleEnd ==
    /\ stage = "TurnStart"
    /\ stage' = "BattleEnd"
    /\ everTerminal' = TRUE
    /\ UNCHANGED <<turn, actionsThisTurn, strictMode, rankedRules,
                 stack, slotUsed, savedOuterWindow, activeWindow,
                 carryDirty, consumedCount>>

TurnStartSkipCannotAct ==
    /\ stage = "TurnStart"
    /\ stage' = "TurnEnd"
    /\ UNCHANGED <<turn, actionsThisTurn, strictMode, rankedRules,
                 stack, slotUsed, savedOuterWindow, activeWindow,
                 carryDirty, consumedCount, everTerminal>>

TurnStartEnterActing ==
    /\ stage = "TurnStart"
    /\ stage' = "CardPreflight"
    /\ consumedCount' = 0
    /\ UNCHANGED <<turn, actionsThisTurn, strictMode, rankedRules,
                 stack, slotUsed, savedOuterWindow, activeWindow,
                 carryDirty, everTerminal>>

PreflightPass ==
    /\ stage = "CardPreflight"
    /\ stage' = "CardPrepare"
    /\ UNCHANGED <<turn, actionsThisTurn, strictMode, rankedRules,
                 stack, slotUsed, savedOuterWindow, activeWindow,
                 carryDirty, consumedCount, everTerminal>>

PreflightOrPrepareAbort ==
    /\ stage \in {"CardPreflight", "CardPrepare"}
    /\ actionsThisTurn < MaxActionsPerTurn
    /\ actionsThisTurn' = actionsThisTurn + 1
    /\ stage' = "TurnEnd"
    /\ UNCHANGED <<turn, strictMode, rankedRules, stack, slotUsed,
                 savedOuterWindow, activeWindow, carryDirty, consumedCount, everTerminal>>

PrepareOpenRootEffect ==
    /\ stage = "CardPrepare"
    /\ Len(stack) = 0
    /\ \E k \in {"Played", "Repeated"} :
        stack' = <<[kind |-> k, phase |-> "BeforeBody", savedUsed |-> slotUsed]>>
    /\ stage' = "CardEffect"
    /\ activeWindow' = TRUE
    /\ savedOuterWindow' = TRUE
    /\ carryDirty' = TRUE
    /\ UNCHANGED <<turn, actionsThisTurn, strictMode, rankedRules,
                 slotUsed, consumedCount, everTerminal>>

EffectStepPhase ==
    /\ stage = "CardEffect"
    /\ Len(stack) >= 1
    /\ LET top == stack[Len(stack)]
       IN  \/ /\ top.phase = "BeforeBody"
              /\ stack' = [stack EXCEPT ![Len(stack)].phase = "Body"]
              /\ UNCHANGED <<stage, turn, actionsThisTurn, strictMode, rankedRules,
                           slotUsed, savedOuterWindow, activeWindow, carryDirty,
                           consumedCount, everTerminal>>
           \/ /\ top.phase = "Body"
              /\ \E nextP \in {"AfterHooks", "CaughtException"} :
                  stack' = [stack EXCEPT ![Len(stack)].phase = nextP]
              /\ UNCHANGED <<stage, turn, actionsThisTurn, strictMode, rankedRules,
                           slotUsed, savedOuterWindow, activeWindow, carryDirty,
                           consumedCount, everTerminal>>
           \/ /\ top.phase = "AfterHooks"
              /\ stack' = [stack EXCEPT ![Len(stack)].phase = "Settlement"]
              /\ UNCHANGED <<stage, turn, actionsThisTurn, strictMode, rankedRules,
                           slotUsed, savedOuterWindow, activeWindow, carryDirty,
                           consumedCount, everTerminal>>

PushTemporaryFrame ==
    /\ stage = "CardEffect"
    /\ Len(stack) >= 1
    /\ Len(stack) < MaxDepth
    /\ stack[Len(stack)].phase \in {"Body", "AfterHooks"}
    /\ LET frame == [kind |-> "Temporary", phase |-> "BeforeBody", savedUsed |-> slotUsed]
       IN  /\ stack' = Append(stack, frame)
           /\ IF Len(stack) = 1
              THEN savedOuterWindow' = activeWindow
              ELSE UNCHANGED savedOuterWindow
           /\ activeWindow' = FALSE
    /\ UNCHANGED <<stage, turn, actionsThisTurn, strictMode, rankedRules,
                 slotUsed, carryDirty, consumedCount, everTerminal>>

PopTemporaryFrame ==
    /\ stage = "CardEffect"
    /\ Len(stack) >= 2
    /\ stack[Len(stack)].kind = "Temporary"
    /\ stack[Len(stack)].phase \in {"Settlement", "CaughtException"}
    /\ LET top == stack[Len(stack)]
       IN  /\ stack' = SubSeq(stack, 1, Len(stack) - 1)
           /\ slotUsed' = IF rankedRules THEN top.savedUsed ELSE TRUE
           /\ IF Len(stack) = 2
              THEN activeWindow' = savedOuterWindow
              ELSE UNCHANGED activeWindow
           /\ carryDirty' = IF top.phase = "CaughtException" THEN carryDirty ELSE FALSE
    /\ UNCHANGED <<stage, turn, actionsThisTurn, strictMode, rankedRules,
                 savedOuterWindow, consumedCount, everTerminal>>

CloseRootEffect ==
    /\ stage = "CardEffect"
    /\ Len(stack) = 1
    /\ stack[1].kind \in {"Played", "Repeated"}
    /\ stack[1].phase \in {"Settlement", "CaughtException"}
    /\ LET top == stack[1]
       IN  /\ stack' = <<>>
           /\ carryDirty' = IF top.phase = "CaughtException" THEN carryDirty ELSE FALSE
           /\ activeWindow' = FALSE
           /\ savedOuterWindow' = FALSE
           /\ slotUsed' = TRUE
           /\ stage' = "CardFinish"
    /\ UNCHANGED <<turn, actionsThisTurn, strictMode, rankedRules,
                 consumedCount, everTerminal>>

FinishCardLethal ==
    /\ stage = "CardFinish"
    /\ actionsThisTurn < MaxActionsPerTurn
    /\ actionsThisTurn' = actionsThisTurn + 1
    /\ stage' = "BattleEnd"
    /\ everTerminal' = TRUE
    /\ consumedCount' = 0
    /\ UNCHANGED <<turn, strictMode, rankedRules, stack, slotUsed,
                 savedOuterWindow, activeWindow, carryDirty>>

\* Action-again resolution: either no source / blocked -> TurnEnd, or exactly one
\* priority source consumed -> either continue acting (bounded by MaxActionsPerTurn)
\* or hit loop guard (StrictError in strict mode, TurnEnd in synthetic mode).
FinishCardResolveActionAgain ==
    /\ stage = "CardFinish"
    /\ actionsThisTurn < MaxActionsPerTurn
    /\ LET nextActions == actionsThisTurn + 1
       IN  /\ actionsThisTurn' = nextActions
           /\ \/ \* No source or blocked (immortal binding / entangle / limit): stop turn acting
                 /\ consumedCount' = 0
                 /\ stage' = "TurnEnd"
                 /\ UNCHANGED everTerminal
              \/ \* Exactly 1 priority source consumed and unblocked
                 /\ consumedCount' = 1
                 /\ IF nextActions >= MaxActionsPerTurn
                    THEN IF strictMode
                         THEN /\ stage' = "StrictError"
                              /\ everTerminal' = TRUE
                         ELSE /\ stage' = "TurnEnd"
                              /\ UNCHANGED everTerminal
                    ELSE /\ stage' = "CardPreflight"
                         /\ UNCHANGED everTerminal
    /\ UNCHANGED <<turn, strictMode, rankedRules, stack, slotUsed,
                 savedOuterWindow, activeWindow, carryDirty>>

CompleteTurnEnd ==
    /\ stage = "TurnEnd"
    /\ \/ /\ stage' = "Idle"
          /\ UNCHANGED everTerminal
       \/ /\ stage' = "BattleEnd"
          /\ everTerminal' = TRUE
    /\ consumedCount' = 0
    /\ UNCHANGED <<turn, actionsThisTurn, strictMode, rankedRules,
                 stack, slotUsed, savedOuterWindow, activeWindow, carryDirty>>

Done ==
    /\ stage \in {"BattleEnd", "StrictError"}
    /\ UNCHANGED vars

Next ==
    \/ StartTurn
    \/ TurnStartToBattleEnd
    \/ TurnStartSkipCannotAct
    \/ TurnStartEnterActing
    \/ PreflightPass
    \/ PreflightOrPrepareAbort
    \/ PrepareOpenRootEffect
    \/ EffectStepPhase
    \/ PushTemporaryFrame
    \/ PopTemporaryFrame
    \/ CloseRootEffect
    \/ FinishCardLethal
    \/ FinishCardResolveActionAgain
    \/ CompleteTurnEnd
    \/ Done

\* --- Safety Invariants ---

BattleEndAbsorbing ==
    everTerminal => stage \in {"BattleEnd", "StrictError"}

StackEmptyOutsideCardEffect ==
    (stage # "CardEffect") => Len(stack) = 0

NestedFramesAreTemporary ==
    \A i \in 2..Len(stack) : stack[i].kind = "Temporary"

OuterWindowRestoredOnReturn ==
    (stage = "CardEffect" /\ Len(stack) = 1) => activeWindow = savedOuterWindow

SingleSourceConsumedPerAction ==
    consumedCount <= 1

ActionsPerTurnBounded ==
    actionsThisTurn <= MaxActionsPerTurn

SyntheticNeverStrictErrors ==
    (~strictMode) => (stage # "StrictError")

====
