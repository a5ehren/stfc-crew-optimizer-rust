# Exact Crew Optimization Design

## Goal

Add an exact optimizer mode for one selected target and one selected objective. The optimizer should return the provably best crew for the searched ship context under the supported deterministic combat, loot, and officer-effect formulas.

The target performance goal is to complete a full exact pass in under 15 seconds on the user's current system. This is an advisory performance target only. Exact search must run to completion and must not return a final "best so far" result unless a future explicit cancel feature is designed.

## Scope

This design covers a single optimization request:

- one selected hostile target
- one selected objective
- one or two policy-selected owned ships
- exact captain, bridge, and below-deck officer search for each selected ship

This design does not cover global target-space analysis, generalist crew discovery, Pareto frontier reports, preset management, or stochastic search.

## Ship Selection Policy

Crew search is exact only inside selected ship contexts. Ship selection is intentionally policy-based:

1. If the target has a hard counter ship and the user owns that ship, search only that hard counter.
2. Otherwise, search the strongest owned ship overall.
3. Also search the strongest owned ship that wins the combat triangle against the target, if that ship is different from the strongest overall ship.

The report must record why each ship was searched: `hard_counter`, `strongest_overall`, or `triangle_counter`.

## Exact Crew Search

For each selected ship, the optimizer enumerates every legal captain and unordered pair of legal bridge officers. It must not use top-N candidate caps in exact mode.

Legality filters are allowed and required:

- officer is owned
- officer can be used in the requested role
- PvP-only and non-combat-only skills are excluded when they do not apply
- duplicate officers are not allowed across captain, bridge, and below-deck slots
- target/objective restrictions are applied only when they are formula-backed

For each fixed ship, captain, and bridge pair, the optimizer solves below-deck exactly over the remaining legal below-deck officers and available below-deck slots.

## Effect Evaluation Model

The exact optimizer should depend on a typed crew effect evaluator. Search code should not infer value from partial rank heuristics.

For a given ship, target, captain, bridge pair, and below-deck set, the evaluator returns:

- deterministic combat modifiers such as damage, mitigation, hull, shield, piercing, isolytic, apex, repair, shot count, load speed, and reload speed
- reward modifiers such as standard loot, chest loot, faction reputation, and objective-relevant cargo effects when supported
- state probabilities by relevant phase or round, such as Burning, Hull Breach, Morale, Burning on enemy, Burning on self, or similar condition flags
- expected objective value for the selected objective

Exactness is defined as optimality under this deterministic expected-value evaluator. Probabilistic skills are not simulated with Monte Carlo. They are evaluated through exact expected-value math represented in the formula model.

## Probabilistic Synergies

The evaluator must account for officer effects whose value depends on other officers. For example, a below-deck officer with an 85 percent chance to apply Burning can be more valuable when paired with bridge or captain abilities that trigger while the enemy is Burning.

The formula model should carry enough probability state for these interactions:

- source effects update condition probabilities
- conditional skills read those probabilities
- repeated-round effects combine probabilities according to the supported combat formula
- objective score uses the resulting expected combat and reward values

If the supported formula can model exact state distributions, the evaluator should use them. If it supports expected proc rates only, the proof claim is "optimal under expected-value formula", not "optimal for every random battle realization".

## Exact Below-Deck Solver

Below-deck selection is a small integer optimization problem over the remaining legal officers. The solver should search combinations without replacement and keep the best complete below-deck set for the fixed ship and bridge crew.

The solver may use branch-and-bound, dynamic programming, memoization, or meet-in-the-middle frontiers, but all pruning must be proof-preserving.

Safe pruning rules:

- An upper bound may prune a branch only when the maximum possible score from that branch cannot beat the current incumbent.
- Bounds must include all supported remaining officer effects that can affect the selected objective.
- If an effect cannot be bounded safely, the solver must enumerate through it or use a loose bound that still preserves exactness.

The first implementation approach should be exact exhaustive bridge enumeration plus an exact below-deck subsolver. If that cannot meet the performance target, the planned exact fallback is meet-in-the-middle below-deck frontiers, not heuristic or stochastic search.

## Caching And Performance

The optimizer should cache expensive projections by normalized formula state rather than by officer IDs alone. Different crews that produce the same modifier and probability state should reuse the same combat projection.

Recommended performance layers:

1. Role legality filters only, with no candidate caps in exact mode.
2. Projection cache keyed by normalized effect state.
3. Below-deck branch-and-bound with conservative bounds.
4. Global incumbent pruning across searched branches when a branch has a proven upper bound below the current best score.
5. Advisory timing event when elapsed time crosses 15 seconds.

The 15-second threshold is advisory. When crossed, the optimizer should log or report an event such as `exact crew search exceeded 15s target`, continue to completion, and still mark the final result exact if the search completes normally.

## Unsupported Effects

Exact mode must fail closed for relevant unsupported effects.

If an owned officer has an unmodeled skill that could affect the selected objective or combat outcome, the optimizer must not silently treat that effect as zero in an exact pass. It should return an exactness status such as `unavailable_unsupported_effect` with officer and effect details.

Effects that are provably irrelevant to the selected target/objective may be ignored only when the evaluator can explain why they are irrelevant.

## Reporting

The optimizer should produce both user-facing results and machine-readable audit data.

User-facing result:

- best overall crew first
- per searched ship winner when multiple ships were searched
- ship, captain, bridge officers, and exact below-deck officers
- objective score
- combat projection and reward projection
- important effect contributors and synergy explanations

Audit result:

- target and objective
- searched ships and ship-selection reasons
- eligible officer counts by role
- bridge combinations evaluated
- below-deck combinations or branches evaluated
- branches pruned and pruning reasons
- projection-cache hit and miss counts
- elapsed time
- whether the 15-second advisory threshold was crossed
- exactness status such as `exact`, `exact_with_loose_bounds`, or `unavailable_unsupported_effect`

## Error Handling

Missing target data, missing owned ship data, missing officer data, incomplete combat projection inputs, or unsupported relevant effects should produce structured unavailable statuses instead of degraded exact results.

Formula code should avoid implicit zero defaults for required combat or reward inputs. Zero is valid only where the game formula defines it as a real default.

## Testing

Use focused Rust tests before implementation code.

Test bands:

1. Small exhaustive fixtures where a direct brute-force implementation checks every legal ship, captain, bridge, and below-deck combination and the optimized solver must match exactly.
2. Probabilistic synergy fixtures where a below-deck condition chance changes bridge or captain value, with expected-value math checked by hand.
3. Unsupported-effect fixtures where relevant unmodeled skills make exact optimization unavailable instead of scoring as zero.
4. Performance and audit fixtures that assert role counts, branch counts, pruning counts, cache hits, exactness labels, and advisory threshold reporting without relying on fragile wall-clock behavior.

Verification should include:

- `cargo test`
- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `git diff --check`

## Out Of Scope

- global target-space exploration
- Pareto frontier analysis
- generalist crew discovery across many targets
- stochastic, genetic, or simulated annealing search as the source of proof
- user cancellation or interrupt behavior
- UI redesign beyond showing exact results, audit metadata, and unavailable statuses
