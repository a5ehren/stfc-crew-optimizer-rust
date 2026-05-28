# Live Sync Forward Combat Projection Design

## Context

This project is a local Dioxus/Rust app that receives the existing `stfc-mod` HTTP sync stream and stores a latest raw snapshot. The combat projection feature should run in this app only when every account-specific runtime input is available from that live sync snapshot.

The Python combat-model tooling in `../stfc-mod` remains the place for fitting, backtesting, reports, and formula experimentation. Rust ports only formulas that have already been reduced to deterministic runtime inputs.

## Decisions

- The Rust app may use numeric game data generated from the static dump: hulls, components, weapons, ship tiers, static buff definitions, officer specs, trait specs, research effects, module effects, forbidden tech effects, slot specs, and labels.
- The Rust app may use account-specific data only from the HTTP endpoint snapshot: synced ships, components, ship tiers and levels, officers, active traits, research, modules, global buffs, forbidden tech, slots, and crew presets.
- A formula is not exposed as an option unless `RawSnapshot + CombatStaticCatalog` can build all of its required runtime inputs.
- Captured battle observations, decoded-static report artifacts, mitigation-analysis fits, Python report JSON, and any account-specific data not present in the live sync snapshot are not runtime inputs.
- Unsupported mechanics are omitted rather than shown as degraded options. The UI may show readiness gaps, but it must not offer a formula that requires missing data.

## Architecture

Add a combat projection layer beside the existing sync and summary core:

- `combat_static_catalog`: embedded static combat data generated from the decoded static dump.
- `combat_model`: pure formula functions with no Dioxus, HTTP, file-system, or snapshot dependencies.
- `projection_input`: translation from `RawSnapshot + CombatStaticCatalog` into typed projection inputs.
- `projection`: deterministic forward projection over selected attacker, defender, and model options.
- `views/dashboard`: display model readiness and projection output without report or fitting workflows.

The generator can extend the existing `build_static_catalog` path or add a separate generator, but the runtime app should keep using embedded static data. Runtime users should not select decoded-static directories.

## Static Combat Catalog

The static combat catalog should include the smallest data needed for forward projection:

- Hull metadata: ID, display label, type, grade, tier max, default components, core stat modifiers, ship bonus IDs, activated ability IDs.
- Component metadata: component ID, type, tier, and component combat stats.
- Weapon metadata: min and max damage, shots, warmup, cooldown, accuracy, armor piercing, shield piercing, crit chance, and crit modifier.
- Ship tier modifiers needed to reconstruct live ship stats from synced ship tier and level.
- Client ship stat lookup rows when they are required for level-based baseline stats.
- Static buff/effect definitions for research, modules, global buffs, forbidden tech, officers, traits, ship bonuses, and ship level-up bonuses.
- Modifier labels and formula-stage metadata for supported modifier codes.

The catalog should stay intentionally smaller than the full decoded static dump. If a formula needs a new static table, add that table through the generator and tests before exposing the formula.

## Formula Eligibility

The first eligible formula family is deterministic PvE-style single-target projection:

- Reconstruct baseline ship state from static hull/component/weapon data plus synced ship `hull_id`, `components`, `tier`, and `level`.
- Apply live account/profile modifiers that can be resolved from synced research, modules, global buffs, forbidden tech, officers, traits, slots, crew preset, and static effect definitions.
- Compute weapon raw damage from static weapon min/max damage, effective shots, expected hit, and expected crit.
- Compute normal mitigation with the combat triangle from attacker accuracy/armor piercing/shield piercing and defender dodge/armor plating/shield absorption.
- Allocate post-mitigation damage to shield and hull using static shield mitigation.
- Advance projected shield/hull state round by round using static weapon warmup and cooldown.

Isolytic and apex stages are eligible only after their modifier values can be resolved from live sync rows and static effect definitions. Until then they are not selectable.

Any formula that needs observed battle damage, fitted coefficients, hidden account state, battle-capture-only fields, or report-only surfaces is ineligible in this project.

## Data Flow

On startup:

1. Load the current raw snapshot.
2. Load the embedded static combat catalog.
3. Build a projection-readiness model from available ships, presets, officers, buffs, research, modules, forbidden tech, and slots.
4. Render only the projections whose inputs are complete.

When a sync POST arrives:

1. Merge it into the existing raw snapshot.
2. Recompute projection readiness.
3. Preserve missing-input reasons for inspection.
4. Refresh the UI.

Projection inputs should be explicit typed structs, not ad hoc `serde_json::Value` traversal inside formula code. JSON traversal belongs at the snapshot translation boundary.

## Error Handling

Missing static catalog entries, unresolved live buff sources, unsupported modifier operations, missing crew selections, or absent target data make a model unavailable. They should produce structured readiness gaps such as `missing_static_hull`, `unsupported_modifier_code`, `missing_crew_preset`, or `unresolved_target_ship`.

Formula code should avoid implicit zero defaults for required combat inputs. Zero is valid only where the game formula defines it as a real default, such as absent optional bonus lanes.

## UI

The dashboard should stay operational and compact:

- Show available ships and projection readiness.
- Show why no combat model is currently selectable when inputs are incomplete.
- Show supported formula names only when all required inputs are present.
- Show projected round rows with weapon, raw damage, mitigation, shield damage, hull damage, and remaining state.

Do not add report generation, fitting controls, backtest controls, or Python artifact upload paths to the Rust UI.

## Testing

Use TDD for implementation. Core tests should cover:

- Static catalog generation from small decoded-static fixtures.
- Snapshot translation from live sync rows into typed projection inputs.
- Formula eligibility rejecting models with incomplete inputs.
- Combat triangle mechanics against known Python `stfc-mod` constants.
- Shield/hull allocation and weapon scheduling.
- End-to-end projection from a Rust snapshot fixture plus static catalog fixture.

Verification should include `cargo test`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `git diff --check`.

## Out Of Scope

- Python report generation or report rendering.
- Formula fitting or backtesting in Rust.
- Captured battle observation replay.
- Runtime use of `reports/combat-model/*`.
- Runtime decoded-static directory selection.
- Formulas that require account-specific data absent from the HTTP endpoint snapshot.
