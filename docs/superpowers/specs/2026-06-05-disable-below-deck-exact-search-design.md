# Disable Below-Deck Exact Search (Temporary)

## Problem

The exact optimizer in `src/core/exact_optimizer.rs` runs `enumerate_projected_below_deck_combinations` for every bridge triple (captain + bridge1 + bridge2). With large officer pools this produces a search space of `|captains| × C(|bridge|, 2) × C(|below_deck|, 2)`, making the optimizer too slow to use during bridge-slot tuning.

## Decision

Set `EXACT_BELOW_DECK_SLOTS` from `2` to `0` in `exact_optimizer.rs:27`.

The existing code already handles `slots = 0` correctly: `enumerate_projected_below_deck_combinations` calls the evaluator immediately with an empty slice, and results get `below_deck: vec![]`. No other code needs to change.

## Re-enabling

Set `EXACT_BELOW_DECK_SLOTS` back to `2`.

## Files

- `src/core/exact_optimizer.rs` — change constant on line 27
