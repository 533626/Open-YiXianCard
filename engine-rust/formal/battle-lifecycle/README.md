# Battle lifecycle formal contract (`engine-rust`)

Verifies the turn loop, card-play transaction boundary, nested `effect_invocation_stack`
frame discipline, and bounded action-again / strict-vs-synthetic loop-guard protocol.

## What TLC checks (`BattleLifecycle.tla`)
- `TypeOK`: well-typed stages, turn counter, actions-per-turn counter, invocation stack.
- `BattleEndAbsorbing`: `BattleEnd` and `StrictError` are terminal and absorbing.
- `StackEmptyOutsideCardEffect`: no leaked invocation frames outside `CardEffect` (e.g. across `FinishTransaction`, `TurnEnd`, or `BattleEnd`).
- `NestedFramesAreTemporary`: every frame at depth >= 2 is `EffectInvocationKind::Temporary`.
- `OuterWindowRestoredOnReturn`: popping temporary frames back to depth 1 restores the outer frame's window flags verbatim.
- `SingleSourceConsumedPerAction`: at most one action-again priority source is consumed per card completion.
- `ActionsPerTurnBounded`: per-turn actions never exceed `MaxActionsPerTurn`.
- `SyntheticNeverStrictErrors`: synthetic evaluation (`synthetic_decision_fallback_seed.is_some()`) breaks infinite action-again loops cleanly into `TurnEnd` without entering `StrictError`.

## Rerun

```bash
./engine-rust/formal/battle-lifecycle/run.sh
cargo test --locked --manifest-path engine-rust/Cargo.toml --lib tests_turn_action_lifecycle
```
