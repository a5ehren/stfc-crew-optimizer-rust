# Exact Crew Optimization Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build exact crew optimization for one selected target and one selected objective, including exact below-deck selection under the supported deterministic expected-value formula.

**Architecture:** Keep the existing `OptimizationReport` API stable for the app, but add exact audit metadata and route combat-backed optimization through a new `exact_optimizer` module. Split formula evaluation into a typed `crew_effects` module so search code enumerates legal assignments and delegates all combat, reward, and probabilistic synergy value to one evaluator.

**Tech Stack:** Rust 2021, serde/serde_json, existing combat projection modules, existing Dioxus 0.7 dashboard, Cargo tests.

**Spec:** `docs/superpowers/specs/2026-06-03-exact-crew-optimization-design.md`

---

## Scope Check

This plan implements one exact optimization request at a time:

- one selected target
- one selected objective
- one hard-counter ship, or up to two policy-selected fallback ships
- exact captain, bridge, and below-deck search for each selected ship
- exact expected-value handling for supported direct modifiers and supported condition probabilities
- fail-closed behavior for relevant unsupported effects

This plan does not implement global target-space exploration, multi-target Pareto frontiers, user cancellation, or preset management.

## File Structure

| File | Action | Responsibility |
|---|---|---|
| `src/core/optimizer.rs` | Modify | Keep public report/result/request types, add audit types, delegate combat-backed exact optimization |
| `src/core/exact_optimizer.rs` | Create | Ship policy, exact role enumeration, exact search loop, below-deck solver, projection caching, advisory timing |
| `src/core/crew_effects.rs` | Create | Typed evaluator for supported officer combat/reward effects and condition probabilities |
| `src/core/mod.rs` | Modify | Export new core modules |
| `src/views/dashboard.rs` | Modify | Surface exactness/audit notes through the existing warning and result UI |
| `tests/exact_optimizer_tests.rs` | Create | Exact ship selection, role enumeration, below-deck solver, full exact search, advisory audit |
| `tests/crew_effects_tests.rs` | Create | Direct modifier effects, unsupported effects, and probabilistic Burning-style synergy |
| `tests/optimizer_tests.rs` | Modify | Update combat-backed optimizer expectations from capped top-three search to exact per-ship winners |
| `tests/app_state_tests.rs` | Modify | Assert app optimization returns exact audit metadata |

---

### Task 1: Exact Audit Schema And Module Skeleton

**Files:**
- Modify: `src/core/optimizer.rs`
- Modify: `src/core/mod.rs`
- Create: `src/core/exact_optimizer.rs`
- Test: `tests/exact_optimizer_tests.rs`

- [ ] **Step 1: Write the failing audit serialization test**

Create `tests/exact_optimizer_tests.rs` with this initial test:

```rust
use stfc_crew_optimizer_rust::core::optimizer::{
    ExactnessStatus, OptimizationAudit, ProjectionCacheAudit,
};

#[test]
fn exact_audit_serializes_stable_status_and_cache_counts() {
    let audit = OptimizationAudit {
        exactness_status: ExactnessStatus::Exact,
        searched_ships: Vec::new(),
        eligible_captains: 3,
        eligible_bridge_officers: 4,
        eligible_below_deck_officers: 5,
        bridge_combinations_evaluated: 18,
        below_deck_branches_evaluated: 42,
        below_deck_branches_pruned: 7,
        projection_cache: ProjectionCacheAudit { hits: 2, misses: 3 },
        elapsed_ms: 123,
        advisory_threshold_crossed: false,
        notes: vec!["exact search complete".to_string()],
    };

    let json = serde_json::to_value(&audit).expect("audit serializes");

    assert_eq!(json["exactness_status"], "exact");
    assert_eq!(json["eligible_captains"], 3);
    assert_eq!(json["projection_cache"]["hits"], 2);
    assert_eq!(json["notes"][0], "exact search complete");
}
```

- [ ] **Step 2: Run the failing test**

Run:

```bash
cargo test --test exact_optimizer_tests exact_audit_serializes_stable_status_and_cache_counts
```

Expected: FAIL with unresolved imports for `ExactnessStatus`, `OptimizationAudit`, and `ProjectionCacheAudit`.

- [ ] **Step 3: Add audit types to `src/core/optimizer.rs`**

Add these public types near `OptimizationReport`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExactnessStatus {
    Exact,
    ExactWithLooseBounds,
    UnavailableMissingInputs,
    UnavailableUnsupportedEffect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchedShipReason {
    HardCounter,
    StrongestOverall,
    TriangleCounter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchedShipAudit {
    pub ship_id: String,
    pub display_name: String,
    pub reason: SearchedShipReason,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectionCacheAudit {
    pub hits: usize,
    pub misses: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationAudit {
    pub exactness_status: ExactnessStatus,
    pub searched_ships: Vec<SearchedShipAudit>,
    pub eligible_captains: usize,
    pub eligible_bridge_officers: usize,
    pub eligible_below_deck_officers: usize,
    pub bridge_combinations_evaluated: usize,
    pub below_deck_branches_evaluated: usize,
    pub below_deck_branches_pruned: usize,
    pub projection_cache: ProjectionCacheAudit,
    pub elapsed_ms: u128,
    pub advisory_threshold_crossed: bool,
    pub notes: Vec<String>,
}
```

Then add an optional audit field to `OptimizationReport`:

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptimizationReport {
    pub request: OptimizationRequest,
    pub target: Option<TargetSpec>,
    pub results: Vec<OptimizationResult>,
    pub warnings: Vec<String>,
    pub missing_inputs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audit: Option<OptimizationAudit>,
}
```

Update every `OptimizationReport` construction in `src/core/optimizer.rs` to set `audit: None`.

- [ ] **Step 4: Add the exact optimizer module skeleton**

Create `src/core/exact_optimizer.rs`:

```rust
use crate::core::combat_modifiers::ModifierTotals;
use crate::core::combat_static_catalog::CombatStaticCatalog;
use crate::core::optimizer::{OptimizationReport, OptimizationRequest};
use crate::core::player_profile::PlayerProfile;
use crate::core::projection_input::ProjectionSources;
use crate::core::static_catalog::StaticCatalog;

pub fn optimize_exact_with_combat(
    _catalog: &StaticCatalog,
    _combat_catalog: &CombatStaticCatalog,
    _projection_sources: &ProjectionSources,
    _base_modifiers: ModifierTotals,
    _profile: &PlayerProfile,
    request: OptimizationRequest,
) -> OptimizationReport {
    OptimizationReport {
        request,
        target: None,
        results: Vec::new(),
        warnings: Vec::new(),
        missing_inputs: vec!["exact optimizer skeleton is not wired yet".to_string()],
        audit: None,
    }
}
```

Add module exports in `src/core/mod.rs`:

```rust
pub mod crew_effects;
pub mod exact_optimizer;
```

Create `src/core/crew_effects.rs` with a minimal compile target:

```rust
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CrewEffectState;
```

- [ ] **Step 5: Run the focused test**

Run:

```bash
cargo test --test exact_optimizer_tests exact_audit_serializes_stable_status_and_cache_counts
```

Expected: PASS.

- [ ] **Step 6: Commit audit schema and module skeleton**

Run:

```bash
git add src/core/optimizer.rs src/core/mod.rs src/core/exact_optimizer.rs src/core/crew_effects.rs tests/exact_optimizer_tests.rs
git commit -m "Add exact optimization audit schema"
```

Expected: commit succeeds.

---

### Task 2: Ship Selection Policy

**Files:**
- Modify: `src/core/exact_optimizer.rs`
- Test: `tests/exact_optimizer_tests.rs`

- [ ] **Step 1: Add failing ship selection tests**

Append these tests to `tests/exact_optimizer_tests.rs`:

```rust
use serde_json::json;
use stfc_crew_optimizer_rust::core::exact_optimizer::select_exact_ship_candidates;
use stfc_crew_optimizer_rust::core::optimizer::SearchedShipReason;
use stfc_crew_optimizer_rust::core::player_profile::PlayerProfile;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;

#[test]
fn ship_policy_uses_owned_hard_counter_only() {
    let catalog = StaticCatalog::from_json(SHIP_POLICY_FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&ship_policy_snapshot(true), &catalog);
    let target = catalog.target_by_id("target-explorer").expect("target");

    let ships = select_exact_ship_candidates(&profile, target);

    assert_eq!(ships.len(), 1);
    assert_eq!(ships[0].ship.spec.id, "ship-counter");
    assert_eq!(ships[0].reason, SearchedShipReason::HardCounter);
}

#[test]
fn ship_policy_uses_strongest_overall_and_triangle_counter_without_owned_hard_counter() {
    let catalog = StaticCatalog::from_json(SHIP_POLICY_FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&ship_policy_snapshot(false), &catalog);
    let target = catalog.target_by_id("target-explorer").expect("target");

    let ships = select_exact_ship_candidates(&profile, target);

    assert_eq!(ships.len(), 2);
    assert_eq!(ships[0].ship.spec.id, "ship-strongest");
    assert_eq!(ships[0].reason, SearchedShipReason::StrongestOverall);
    assert_eq!(ships[1].ship.spec.id, "ship-battleship");
    assert_eq!(ships[1].reason, SearchedShipReason::TriangleCounter);
}

fn ship_policy_snapshot(include_counter: bool) -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    let mut ships = vec![
        ("player-strongest", "ship-strongest"),
        ("player-battleship", "ship-battleship"),
    ];
    if include_counter {
        ships.push(("player-counter", "ship-counter"));
    }
    for (psid, hull) in ships {
        snapshot
            .by_type
            .entry("ship".to_string())
            .or_default()
            .insert(psid.to_string(), json!({
                "type": "ship",
                "psid": psid,
                "hull": hull,
                "level": 1,
                "tier": 1
            }));
    }
    snapshot
}

const SHIP_POLICY_FIXTURE: &str = r#"{
  "build_label": "ship-policy-fixture",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [{
    "id": "target-explorer",
    "display_name": "Explorer Target",
    "class": "hostile",
    "level": 40,
    "hull_type": "explorer",
    "attack": 100.0,
    "defense": 100.0,
    "hull": 1000.0,
    "standard_loot": 100.0,
    "chest_loot": 10.0,
    "faction_reputation": 1.0,
    "specialty_ship_id": "ship-counter"
  }],
  "ships": [
    {"id": "ship-counter", "display_name": "Hard Counter", "hull_type": "survey", "attack": 1.0, "defense": 1.0, "hull": 1.0},
    {"id": "ship-strongest", "display_name": "Strongest", "hull_type": "interceptor", "attack": 500.0, "defense": 500.0, "hull": 5000.0},
    {"id": "ship-battleship", "display_name": "Triangle", "hull_type": "battleship", "attack": 100.0, "defense": 100.0, "hull": 1000.0}
  ],
  "officers": []
}"#;
```

- [ ] **Step 2: Run the failing ship selection tests**

Run:

```bash
cargo test --test exact_optimizer_tests ship_policy
```

Expected: FAIL because `select_exact_ship_candidates` is not implemented.

- [ ] **Step 3: Implement ship selection policy**

Add these types and helpers to `src/core/exact_optimizer.rs`:

```rust
use std::collections::BTreeSet;

use crate::core::optimizer::{SearchedShipReason, SearchedShipAudit};
use crate::core::player_profile::OwnedShip;
use crate::core::static_catalog::TargetSpec;

#[derive(Debug, Clone, PartialEq)]
pub struct ExactShipCandidate {
    pub ship: OwnedShip,
    pub reason: SearchedShipReason,
}

pub fn select_exact_ship_candidates(
    profile: &PlayerProfile,
    target: &TargetSpec,
) -> Vec<ExactShipCandidate> {
    let hard_counter_ids = hard_counter_ship_ids(target);
    if !hard_counter_ids.is_empty() {
        let hard_counter_set = hard_counter_ids
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>();
        let mut owned_counters = profile
            .owned_ships
            .iter()
            .filter(|ship| hard_counter_set.contains(ship.spec.id.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        owned_counters.sort_by(ship_identity_order);
        if let Some(ship) = owned_counters.into_iter().next() {
            return vec![ExactShipCandidate {
                ship,
                reason: SearchedShipReason::HardCounter,
            }];
        }
    }

    let mut candidates = Vec::new();
    if let Some(ship) = strongest_ship(profile.owned_ships.iter()) {
        candidates.push(ExactShipCandidate {
            ship,
            reason: SearchedShipReason::StrongestOverall,
        });
    }

    if let Some(ship) = strongest_ship(
        profile
            .owned_ships
            .iter()
            .filter(|ship| wins_triangle(&ship.spec.hull_type, &target.hull_type)),
    ) {
        if !candidates
            .iter()
            .any(|candidate| candidate.ship.ship_id == ship.ship_id)
        {
            candidates.push(ExactShipCandidate {
                ship,
                reason: SearchedShipReason::TriangleCounter,
            });
        }
    }

    candidates
}

pub fn searched_ship_audit(candidate: &ExactShipCandidate) -> SearchedShipAudit {
    SearchedShipAudit {
        ship_id: candidate.ship.ship_id.clone(),
        display_name: candidate.ship.spec.display_name.clone(),
        reason: candidate.reason,
    }
}

fn hard_counter_ship_ids(target: &TargetSpec) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut ids = Vec::new();
    for ship_id in target
        .specialty_ship_ids
        .iter()
        .chain(target.specialty_ship_id.iter())
    {
        if seen.insert(ship_id.as_str()) {
            ids.push(ship_id.clone());
        }
    }
    ids
}

fn strongest_ship<'a>(ships: impl Iterator<Item = &'a OwnedShip>) -> Option<OwnedShip> {
    ships
        .cloned()
        .max_by(|left, right| {
            ship_strength(left)
                .total_cmp(&ship_strength(right))
                .then_with(|| right.spec.display_name.cmp(&left.spec.display_name))
                .then_with(|| right.ship_id.cmp(&left.ship_id))
        })
}

fn ship_strength(ship: &OwnedShip) -> f64 {
    let level_scale = 1.0 + f64::from(ship.level) * 0.01 + f64::from(ship.tier) * 0.05;
    (ship.spec.attack + ship.spec.defense + ship.spec.hull) * level_scale
}

fn ship_identity_order(left: &OwnedShip, right: &OwnedShip) -> std::cmp::Ordering {
    left.spec
        .display_name
        .cmp(&right.spec.display_name)
        .then_with(|| left.ship_id.cmp(&right.ship_id))
}

fn wins_triangle(ship_hull_type: &str, target_hull_type: &str) -> bool {
    matches!(
        (ship_hull_type.to_ascii_lowercase().as_str(), target_hull_type.to_ascii_lowercase().as_str()),
        ("battleship", "explorer")
            | ("explorer", "interceptor")
            | ("interceptor", "battleship")
    )
}
```

- [ ] **Step 4: Run ship selection tests**

Run:

```bash
cargo test --test exact_optimizer_tests ship_policy
```

Expected: PASS.

- [ ] **Step 5: Commit ship selection**

Run:

```bash
git add src/core/exact_optimizer.rs tests/exact_optimizer_tests.rs
git commit -m "Add exact optimizer ship selection policy"
```

Expected: commit succeeds.

---

### Task 3: Exact Role Pools Without Candidate Caps

**Files:**
- Modify: `src/core/exact_optimizer.rs`
- Test: `tests/exact_optimizer_tests.rs`

- [ ] **Step 1: Add failing role-pool tests**

Append these tests:

```rust
use stfc_crew_optimizer_rust::core::exact_optimizer::{
    bridge_combination_count, exact_role_pools,
};
use stfc_crew_optimizer_rust::core::optimizer::Objective;

#[test]
fn exact_role_pools_do_not_cap_large_owned_rosters() {
    let catalog = StaticCatalog::from_json(&large_role_fixture(30)).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&large_role_snapshot(30), &catalog);

    let pools = exact_role_pools(&profile.owned_officers, Objective::StandardLoot);

    assert_eq!(pools.captains.len(), 30);
    assert_eq!(pools.bridge.len(), 30);
    assert_eq!(pools.below_deck.len(), 30);
    assert_eq!(bridge_combination_count(&pools), 30 * 29 * 28 / 2);
}

#[test]
fn exact_role_pools_filter_pvp_and_noncombat_role_skills() {
    let catalog = StaticCatalog::from_json(ROLE_FILTER_FIXTURE).expect("catalog parses");
    let profile = PlayerProfile::from_snapshot(&role_filter_snapshot(), &catalog);

    let pools = exact_role_pools(&profile.owned_officers, Objective::StandardLoot);

    assert_eq!(
        pools
            .captains
            .iter()
            .map(|officer| officer.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Hostile Captain"]
    );
    assert_eq!(
        pools
            .bridge
            .iter()
            .map(|officer| officer.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Hostile Captain", "Hostile Side"]
    );
    assert_eq!(
        pools
            .below_deck
            .iter()
            .map(|officer| officer.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Hostile Below"]
    );
}

fn large_role_fixture(count: usize) -> String {
    let officers = (0..count)
        .map(|index| {
            format!(
                r#"{{
                  "id":"{index}",
                  "display_name":"Officer {index:02}",
                  "captain_ability_id":"cap-{index}",
                  "officer_ability_id":"side-{index}",
                  "below_deck_ability_id":"below-{index}"
                }}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        r#"{{
          "build_label":"large-role-fixture",
          "research":{{}},
          "modules":{{}},
          "forbidden_tech":{{}},
          "buffs_by_id":{{}},
          "targets":[],
          "ships":[],
          "officers":[{officers}]
        }}"#
    )
}

fn large_role_snapshot(count: usize) -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    for index in 0..count {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(index.to_string(), json!({
                "type":"officer",
                "oid": index.to_string(),
                "rank": 1,
                "level": 1
            }));
    }
    snapshot
}

fn role_filter_snapshot() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    for id in ["cap", "pvp", "cargo", "side", "below"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(id.to_string(), json!({"type":"officer","oid":id,"rank":1,"level":1}));
    }
    snapshot
}

const ROLE_FILTER_FIXTURE: &str = r#"{
  "build_label":"role-filter-fixture",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [],
  "ships": [],
  "officers": [
    {"id":"cap","display_name":"Hostile Captain","captain_ability_id":"cap-hostile","officer_ability_id":"side-cap"},
    {"id":"pvp","display_name":"PvP Captain","captain_ability_id":"cap-pvp","captain_ability_pvp_only":true,"officer_ability_id":"side-pvp","officer_ability_pvp_only":true},
    {"id":"cargo","display_name":"Cargo Specialist","captain_ability_id":"cap-cargo","captain_ability_non_combat_only":true,"officer_ability_id":"side-cargo","officer_ability_non_combat_only":true,"below_deck_ability_id":"below-cargo","below_deck_ability_non_combat_only":true},
    {"id":"side","display_name":"Hostile Side","officer_ability_id":"side-hostile"},
    {"id":"below","display_name":"Hostile Below","below_deck_ability_id":"below-hostile"}
  ]
}"#;
```

- [ ] **Step 2: Run the failing role tests**

Run:

```bash
cargo test --test exact_optimizer_tests exact_role_pools
```

Expected: FAIL because the role-pool helpers do not exist.

- [ ] **Step 3: Implement exact role-pool helpers**

Add to `src/core/exact_optimizer.rs`:

```rust
use crate::core::optimizer::Objective;
use crate::core::player_profile::OwnedOfficer;

#[derive(Debug, Clone, PartialEq)]
pub struct ExactRolePools {
    pub captains: Vec<OwnedOfficer>,
    pub bridge: Vec<OwnedOfficer>,
    pub below_deck: Vec<OwnedOfficer>,
}

pub fn exact_role_pools(officers: &[OwnedOfficer], _objective: Objective) -> ExactRolePools {
    let captain_metadata_available = officers.iter().any(has_captain_slot_metadata);
    let bridge_metadata_available = officers.iter().any(has_bridge_slot_metadata);
    let below_deck_metadata_available = officers.iter().any(has_below_deck_slot_metadata);

    let mut captains = officers
        .iter()
        .filter(|officer| !captain_metadata_available || captain_slot_eligible(officer))
        .cloned()
        .collect::<Vec<_>>();
    let mut bridge = officers
        .iter()
        .filter(|officer| !bridge_metadata_available || bridge_slot_eligible(officer))
        .cloned()
        .collect::<Vec<_>>();
    let mut below_deck = officers
        .iter()
        .filter(|officer| !below_deck_metadata_available || below_deck_slot_eligible(officer))
        .cloned()
        .collect::<Vec<_>>();

    captains.sort_by(officer_identity_order);
    bridge.sort_by(officer_identity_order);
    below_deck.sort_by(officer_identity_order);

    ExactRolePools {
        captains,
        bridge,
        below_deck,
    }
}

pub fn bridge_combination_count(pools: &ExactRolePools) -> usize {
    pools
        .captains
        .iter()
        .map(|captain| {
            let available_bridge = pools
                .bridge
                .iter()
                .filter(|officer| officer.officer_id != captain.officer_id)
                .count();
            available_bridge.saturating_mul(available_bridge.saturating_sub(1)) / 2
        })
        .sum()
}

fn has_captain_slot_metadata(officer: &OwnedOfficer) -> bool {
    officer.spec.captain_ability_id.is_some()
        || officer.spec.captain_ability_pvp_only
        || officer.spec.captain_ability_non_combat_only
}

fn has_bridge_slot_metadata(officer: &OwnedOfficer) -> bool {
    officer.spec.officer_ability_id.is_some()
        || officer.spec.officer_ability_pvp_only
        || officer.spec.officer_ability_non_combat_only
}

fn has_below_deck_slot_metadata(officer: &OwnedOfficer) -> bool {
    officer.spec.below_deck_ability_id.is_some()
        || officer.spec.below_deck_ability_pvp_only
        || officer.spec.below_deck_ability_non_combat_only
}

fn captain_slot_eligible(officer: &OwnedOfficer) -> bool {
    officer.spec.captain_ability_id.is_some()
        && !officer.spec.captain_ability_pvp_only
        && !officer.spec.captain_ability_non_combat_only
}

fn bridge_slot_eligible(officer: &OwnedOfficer) -> bool {
    officer.spec.officer_ability_id.is_some()
        && !officer.spec.officer_ability_pvp_only
        && !officer.spec.officer_ability_non_combat_only
}

fn below_deck_slot_eligible(officer: &OwnedOfficer) -> bool {
    officer.spec.below_deck_ability_id.is_some()
        && !officer.spec.below_deck_ability_pvp_only
        && !officer.spec.below_deck_ability_non_combat_only
}

fn officer_identity_order(left: &OwnedOfficer, right: &OwnedOfficer) -> std::cmp::Ordering {
    left.display_name
        .cmp(&right.display_name)
        .then_with(|| left.officer_id.cmp(&right.officer_id))
}
```

- [ ] **Step 4: Run role-pool tests**

Run:

```bash
cargo test --test exact_optimizer_tests exact_role_pools
```

Expected: PASS.

- [ ] **Step 5: Commit exact role pools**

Run:

```bash
git add src/core/exact_optimizer.rs tests/exact_optimizer_tests.rs
git commit -m "Add exact optimizer role pools"
```

Expected: commit succeeds.

---

### Task 4: Direct Crew Effect Evaluation And Fail-Closed Unsupported Effects

**Files:**
- Modify: `src/core/crew_effects.rs`
- Test: `tests/crew_effects_tests.rs`

- [ ] **Step 1: Write failing direct-effect tests**

Create `tests/crew_effects_tests.rs`:

```rust
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::crew_effects::{
    evaluate_crew_effects, CrewMemberEffectInput, EffectSupportError, OfficerRole,
};
use stfc_crew_optimizer_rust::core::optimizer::Objective;
use stfc_crew_optimizer_rust::core::player_profile::OwnedOfficer;
use stfc_crew_optimizer_rust::core::static_catalog::OfficerSpec;

#[test]
fn evaluates_direct_officer_and_ability_modifiers() {
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_EFFECT_FIXTURE).expect("combat");
    let captain = officer("captain", "Captain", Some("cap-loot"), None, None, 0.10, 0.05, 0.20);
    let bridge = officer("bridge", "Bridge", None, Some("side-iso"), None, 0.05, 0.03, 0.0);
    let below = officer("below", "Below", None, None, Some("below-hull"), 0.0, 0.0, 0.0);

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::StandardLoot,
        &[
            CrewMemberEffectInput::new(&captain, OfficerRole::Captain),
            CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge),
            CrewMemberEffectInput::new(&below, OfficerRole::BelowDeck),
        ],
    )
    .expect("effects supported");

    assert_eq!(state.reward.standard_loot, 0.20);
    assert_eq!(state.modifiers.isolytic_damage, 0.15);
    assert_eq!(state.modifiers.hull_hp, 0.25);
    assert_eq!(state.bridge_attack_bonus, 0.25);
    assert_eq!(state.bridge_defense_bonus, 0.13);
}

#[test]
fn relevant_unknown_modifier_fails_closed() {
    let combat_catalog = CombatStaticCatalog::from_json(COMBAT_EFFECT_FIXTURE).expect("combat");
    let captain = officer("captain", "Captain", Some("cap-unknown"), None, None, 0.0, 0.0, 0.0);

    let error = evaluate_crew_effects(
        &combat_catalog,
        Objective::StandardLoot,
        &[CrewMemberEffectInput::new(&captain, OfficerRole::Captain)],
    )
    .expect_err("unknown relevant effect fails");

    assert_eq!(
        error,
        EffectSupportError::UnsupportedModifier {
            source_id: "cap-unknown".to_string(),
            modifier_code: "999999".to_string(),
        }
    );
}

fn officer(
    id: &str,
    name: &str,
    captain_ability_id: Option<&str>,
    officer_ability_id: Option<&str>,
    below_deck_ability_id: Option<&str>,
    attack_bonus: f64,
    defense_bonus: f64,
    loot_bonus: f64,
) -> OwnedOfficer {
    OwnedOfficer {
        officer_id: id.to_string(),
        display_name: name.to_string(),
        level: 1,
        rank: 1,
        spec: OfficerSpec {
            id: id.to_string(),
            display_name: name.to_string(),
            loca_id: None,
            rarity: "RARITY_COMMON".to_string(),
            core_attack: 0.0,
            core_defense: 0.0,
            core_health: 0.0,
            attack_bonus,
            defense_bonus,
            loot_bonus,
            rep_bonus: 0.0,
            captain_ability_id: captain_ability_id.map(str::to_string),
            captain_ability_pvp_only: false,
            captain_ability_non_combat_only: false,
            officer_ability_id: officer_ability_id.map(str::to_string),
            officer_ability_pvp_only: false,
            officer_ability_non_combat_only: false,
            below_deck_ability_id: below_deck_ability_id.map(str::to_string),
            below_deck_ability_pvp_only: false,
            below_deck_ability_non_combat_only: false,
            portrait_path: None,
            portrait_art_id: None,
            portrait_internal_id: None,
            portrait_asset_name: None,
            portrait_identifier: None,
        },
    }
}

const COMBAT_EFFECT_FIXTURE: &str = r#"{
  "build_label": "effect-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "cap-loot": [{
      "source_id": "cap-loot",
      "source_name": "Captain Loot",
      "modifier_code": "71001",
      "modifier_label": "hostile loot",
      "op": "BUFFOPERATION_ADD",
      "values": [0.20],
      "show_percentage": true
    }],
    "side-iso": [{
      "source_id": "side-iso",
      "source_name": "Side Iso",
      "modifier_code": "707",
      "modifier_label": "isolytic damage",
      "op": "BUFFOPERATION_ADD",
      "values": [0.15],
      "show_percentage": true
    }],
    "below-hull": [{
      "source_id": "below-hull",
      "source_name": "Below Hull",
      "modifier_code": "61",
      "modifier_label": "hull hp",
      "op": "BUFFOPERATION_ADD",
      "values": [0.25],
      "show_percentage": true
    }],
    "cap-unknown": [{
      "source_id": "cap-unknown",
      "source_name": "Unknown",
      "modifier_code": "999999",
      "modifier_label": "unknown",
      "op": "BUFFOPERATION_ADD",
      "values": [1.0],
      "show_percentage": true
    }]
  }
}"#;
```

- [ ] **Step 2: Run the failing direct-effect tests**

Run:

```bash
cargo test --test crew_effects_tests
```

Expected: FAIL because the evaluator types and function are not implemented.

- [ ] **Step 3: Implement direct effect evaluation**

Replace `src/core/crew_effects.rs` with:

```rust
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::core::combat_modifiers::{
    add_modifier_total, signed_value_for_operation, ModifierTotals,
};
use crate::core::combat_static_catalog::{CombatModifierEffect, CombatStaticCatalog};
use crate::core::optimizer::Objective;
use crate::core::player_profile::OwnedOfficer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfficerRole {
    Captain,
    Bridge,
    BelowDeck,
}

#[derive(Debug, Clone, Copy)]
pub struct CrewMemberEffectInput<'a> {
    pub officer: &'a OwnedOfficer,
    pub role: OfficerRole,
}

impl<'a> CrewMemberEffectInput<'a> {
    pub fn new(officer: &'a OwnedOfficer, role: OfficerRole) -> Self {
        Self { officer, role }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct RewardEffectState {
    pub standard_loot: f64,
    pub chest_loot: f64,
    pub faction_reputation: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ConditionProbabilities {
    pub burning_enemy: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CrewEffectState {
    pub modifiers: ModifierTotals,
    pub reward: RewardEffectState,
    pub conditions: ConditionProbabilities,
    pub bridge_attack_bonus: f64,
    pub bridge_defense_bonus: f64,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum EffectSupportError {
    #[error("unsupported modifier {modifier_code} from {source_id}")]
    UnsupportedModifier {
        source_id: String,
        modifier_code: String,
    },
    #[error("unsupported operation {op} from {source_id}")]
    UnsupportedOperation { source_id: String, op: String },
    #[error("unsupported condition on {source_id}")]
    UnsupportedCondition { source_id: String },
}

pub fn evaluate_crew_effects(
    combat_catalog: &CombatStaticCatalog,
    objective: Objective,
    members: &[CrewMemberEffectInput<'_>],
) -> Result<CrewEffectState, EffectSupportError> {
    let mut state = CrewEffectState::default();

    for member in members {
        apply_static_officer_bonuses(&mut state, member);
        if let Some(ability_id) = ability_id_for_role(member.officer, member.role) {
            let Some(effects) = combat_catalog.modifier_effects.get(ability_id) else {
                continue;
            };
            for effect in effects {
                apply_direct_effect(&mut state, objective, effect)?;
            }
        }
    }

    Ok(state)
}

fn apply_static_officer_bonuses(
    state: &mut CrewEffectState,
    member: &CrewMemberEffectInput<'_>,
) {
    let weight = match member.role {
        OfficerRole::Captain => 2.0,
        OfficerRole::Bridge => 1.0,
        OfficerRole::BelowDeck => 0.0,
    };
    state.bridge_attack_bonus += member.officer.spec.attack_bonus * weight;
    state.bridge_defense_bonus += member.officer.spec.defense_bonus * weight;
    state.reward.standard_loot += member.officer.spec.loot_bonus * weight;
    state.reward.chest_loot += member.officer.spec.loot_bonus * weight;
    state.reward.faction_reputation += member.officer.spec.rep_bonus * weight;
}

fn ability_id_for_role(officer: &OwnedOfficer, role: OfficerRole) -> Option<&str> {
    match role {
        OfficerRole::Captain => officer.spec.captain_ability_id.as_deref(),
        OfficerRole::Bridge => officer.spec.officer_ability_id.as_deref(),
        OfficerRole::BelowDeck => officer.spec.below_deck_ability_id.as_deref(),
    }
}

fn apply_direct_effect(
    state: &mut CrewEffectState,
    objective: Objective,
    effect: &CombatModifierEffect,
) -> Result<(), EffectSupportError> {
    if !effect.condition_codes.is_empty() || effect.trigger_code.is_some() || effect.target_code.is_some() {
        return Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        });
    }
    let value = effect
        .values
        .first()
        .copied()
        .unwrap_or_default();
    let signed = signed_value_for_operation(&effect.op, value).ok_or_else(|| {
        EffectSupportError::UnsupportedOperation {
            source_id: effect.source_id.clone(),
            op: effect.op.clone(),
        }
    })?;

    if apply_reward_effect(&mut state.reward, objective, &effect.modifier_code, signed) {
        return Ok(());
    }
    if add_modifier_total(&mut state.modifiers, &effect.modifier_code, signed) {
        return Ok(());
    }
    if modifier_code_irrelevant_for_current_objectives(&effect.modifier_code) {
        return Ok(());
    }

    Err(EffectSupportError::UnsupportedModifier {
        source_id: effect.source_id.clone(),
        modifier_code: effect.modifier_code.clone(),
    })
}

fn apply_reward_effect(
    reward: &mut RewardEffectState,
    objective: Objective,
    modifier_code: &str,
    value: f64,
) -> bool {
    match modifier_code {
        "27" | "28" | "71001" => {
            if matches!(objective, Objective::StandardLoot | Objective::StandardLootPerKill) {
                reward.standard_loot += value;
            }
            true
        }
        "37" | "38" | "39" | "40" | "103" => {
            if objective == Objective::FactionReputation {
                reward.faction_reputation += value;
            }
            true
        }
        _ => false,
    }
}

fn modifier_code_irrelevant_for_current_objectives(modifier_code: &str) -> bool {
    matches!(modifier_code, "66" | "67" | "105" | "106")
}
```

- [ ] **Step 4: Run direct-effect tests**

Run:

```bash
cargo test --test crew_effects_tests
```

Expected: PASS.

- [ ] **Step 5: Commit crew effect evaluator base**

Run:

```bash
git add src/core/crew_effects.rs tests/crew_effects_tests.rs
git commit -m "Add crew effect evaluator"
```

Expected: commit succeeds.

---

### Task 5: Probabilistic Condition Synergy Evaluation

**Files:**
- Modify: `src/core/crew_effects.rs`
- Test: `tests/crew_effects_tests.rs`

- [ ] **Step 1: Add failing Burning synergy test**

Append this test to `tests/crew_effects_tests.rs`:

```rust
#[test]
fn burning_probability_enables_conditional_bridge_damage_bonus() {
    let combat_catalog = CombatStaticCatalog::from_json(BURNING_EFFECT_FIXTURE).expect("combat");
    let bridge = officer("bridge", "Burning Punisher", None, Some("side-burning-damage"), None, 0.0, 0.0, 0.0);
    let below = officer("below", "Neelix Style Below", None, None, Some("below-burning"), 0.0, 0.0, 0.0);

    let state = evaluate_crew_effects(
        &combat_catalog,
        Objective::KillsPerHull,
        &[
            CrewMemberEffectInput::new(&bridge, OfficerRole::Bridge),
            CrewMemberEffectInput::new(&below, OfficerRole::BelowDeck),
        ],
    )
    .expect("burning synergy supported");

    assert_eq!(state.conditions.burning_enemy, 0.85);
    assert!((state.modifiers.all_damage - 0.425).abs() < 0.000001);
}

const BURNING_EFFECT_FIXTURE: &str = r#"{
  "build_label": "burning-effect-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "below-burning": [{
      "source_id": "below-burning",
      "source_name": "Apply Burning",
      "modifier_code": "0",
      "modifier_label": "apply burning",
      "op": "BUFFOPERATION_ADD",
      "values": [0.0],
      "attributes": {
        "condition": "burning_enemy",
        "chance": 0.85
      },
      "show_percentage": true
    }],
    "side-burning-damage": [{
      "source_id": "side-burning-damage",
      "source_name": "Burning Damage",
      "modifier_code": "2",
      "modifier_label": "all damage",
      "op": "BUFFOPERATION_ADD",
      "values": [0.50],
      "attributes": {
        "requires_condition": "burning_enemy"
      },
      "show_percentage": true
    }]
  }
}"#;
```

- [ ] **Step 2: Run the failing Burning test**

Run:

```bash
cargo test --test crew_effects_tests burning_probability_enables_conditional_bridge_damage_bonus
```

Expected: FAIL because condition attributes are not interpreted.

- [ ] **Step 3: Implement supported condition attributes**

In `src/core/crew_effects.rs`, change `evaluate_crew_effects` to apply condition sources before conditional readers:

```rust
pub fn evaluate_crew_effects(
    combat_catalog: &CombatStaticCatalog,
    objective: Objective,
    members: &[CrewMemberEffectInput<'_>],
) -> Result<CrewEffectState, EffectSupportError> {
    let mut state = CrewEffectState::default();
    let mut deferred = Vec::new();

    for member in members {
        apply_static_officer_bonuses(&mut state, member);
        if let Some(ability_id) = ability_id_for_role(member.officer, member.role) {
            let Some(effects) = combat_catalog.modifier_effects.get(ability_id) else {
                continue;
            };
            for effect in effects {
                if apply_condition_source(&mut state, effect)? {
                    continue;
                }
                deferred.push(effect);
            }
        }
    }

    for effect in deferred {
        apply_direct_or_conditional_effect(&mut state, objective, effect)?;
    }

    Ok(state)
}
```

Rename `apply_direct_effect` to `apply_direct_or_conditional_effect` and add condition scaling:

```rust
fn apply_direct_or_conditional_effect(
    state: &mut CrewEffectState,
    objective: Objective,
    effect: &CombatModifierEffect,
) -> Result<(), EffectSupportError> {
    if !effect.condition_codes.is_empty() || effect.trigger_code.is_some() || effect.target_code.is_some() {
        return Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        });
    }
    let condition_multiplier = required_condition_probability(state, effect)?;
    let value = effect.values.first().copied().unwrap_or_default() * condition_multiplier;
    let signed = signed_value_for_operation(&effect.op, value).ok_or_else(|| {
        EffectSupportError::UnsupportedOperation {
            source_id: effect.source_id.clone(),
            op: effect.op.clone(),
        }
    })?;

    if apply_reward_effect(&mut state.reward, objective, &effect.modifier_code, signed) {
        return Ok(());
    }
    if add_modifier_total(&mut state.modifiers, &effect.modifier_code, signed) {
        return Ok(());
    }
    if modifier_code_irrelevant_for_current_objectives(&effect.modifier_code) {
        return Ok(());
    }

    Err(EffectSupportError::UnsupportedModifier {
        source_id: effect.source_id.clone(),
        modifier_code: effect.modifier_code.clone(),
    })
}

fn apply_condition_source(
    state: &mut CrewEffectState,
    effect: &CombatModifierEffect,
) -> Result<bool, EffectSupportError> {
    let Some(condition) = effect.attributes.get("condition").and_then(|value| value.as_str()) else {
        return Ok(false);
    };
    let chance = effect
        .attributes
        .get("chance")
        .and_then(|value| value.as_f64())
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    match condition {
        "burning_enemy" => {
            state.conditions.burning_enemy =
                1.0 - (1.0 - state.conditions.burning_enemy) * (1.0 - chance);
            Ok(true)
        }
        _ => Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        }),
    }
}

fn required_condition_probability(
    state: &CrewEffectState,
    effect: &CombatModifierEffect,
) -> Result<f64, EffectSupportError> {
    let Some(condition) = effect
        .attributes
        .get("requires_condition")
        .and_then(|value| value.as_str())
    else {
        return Ok(1.0);
    };
    match condition {
        "burning_enemy" => Ok(state.conditions.burning_enemy),
        _ => Err(EffectSupportError::UnsupportedCondition {
            source_id: effect.source_id.clone(),
        }),
    }
}
```

- [ ] **Step 4: Run crew effects tests**

Run:

```bash
cargo test --test crew_effects_tests
```

Expected: PASS.

- [ ] **Step 5: Commit probabilistic condition support**

Run:

```bash
git add src/core/crew_effects.rs tests/crew_effects_tests.rs
git commit -m "Add probabilistic crew condition effects"
```

Expected: commit succeeds.

---

### Task 6: Exact Below-Deck Solver

**Files:**
- Modify: `src/core/exact_optimizer.rs`
- Test: `tests/exact_optimizer_tests.rs`

- [ ] **Step 1: Add failing below-deck solver test**

Append this test:

```rust
use stfc_crew_optimizer_rust::core::exact_optimizer::{
    solve_exact_below_deck, BelowDeckSearchInput,
};

#[test]
fn below_deck_solver_matches_bruteforce_for_supported_effects() {
    let static_catalog = StaticCatalog::from_json(BELOW_DECK_FIXTURE).expect("static catalog");
    let combat_catalog = CombatStaticCatalog::from_json(BELOW_DECK_COMBAT_FIXTURE).expect("combat");
    let profile = PlayerProfile::from_snapshot(&below_deck_snapshot(), &static_catalog);
    let pools = exact_role_pools(&profile.owned_officers, Objective::KillsPerHull);
    let ship = profile
        .owned_ships
        .iter()
        .find(|ship| ship.ship_id == "player-ship")
        .expect("ship");
    let captain = pools
        .captains
        .iter()
        .find(|officer| officer.officer_id == "cap")
        .expect("captain");
    let first = pools
        .bridge
        .iter()
        .find(|officer| officer.officer_id == "side-a")
        .expect("side a");
    let second = pools
        .bridge
        .iter()
        .find(|officer| officer.officer_id == "side-b")
        .expect("side b");

    let solved = solve_exact_below_deck(BelowDeckSearchInput {
        combat_catalog: &combat_catalog,
        objective: Objective::KillsPerHull,
        ship,
        captain,
        first_bridge: first,
        second_bridge: second,
        below_deck_pool: &pools.below_deck,
        slots: 2,
    })
    .expect("below-deck solves");

    assert_eq!(
        solved
            .officers
            .iter()
            .map(|officer| officer.officer_id.as_str())
            .collect::<Vec<_>>(),
        vec!["below-burning", "below-iso"]
    );
    assert!(solved.branches_evaluated > 0);
    assert!(solved.score > 0.0);
}

fn below_deck_snapshot() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert("player-ship".to_string(), json!({
            "type": "ship",
            "psid": "player-ship",
            "hull": "ship-real",
            "level": 1,
            "tier": 1
        }));
    for oid in ["cap", "side-a", "side-b", "below-iso", "below-burning", "below-weak"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(oid.to_string(), json!({"type":"officer","oid":oid,"rank":1,"level":1}));
    }
    snapshot
}

const BELOW_DECK_FIXTURE: &str = r#"{
  "build_label":"below-deck-fixture",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [],
  "ships": [{
    "id":"ship-real",
    "display_name":"Real Ship",
    "hull_type":"battleship",
    "attack":100.0,
    "defense":100.0,
    "hull":1000.0
  }],
  "officers": [
    {"id":"cap","display_name":"Captain","captain_ability_id":"cap-hostile"},
    {"id":"side-a","display_name":"Side A","officer_ability_id":"side-burning-damage"},
    {"id":"side-b","display_name":"Side B","officer_ability_id":"side-hostile"},
    {"id":"below-iso","display_name":"Below Iso","below_deck_ability_id":"below-iso"},
    {"id":"below-burning","display_name":"Below Burning","below_deck_ability_id":"below-burning"},
    {"id":"below-weak","display_name":"Below Weak","below_deck_ability_id":"below-weak"}
  ]
}"#;

const BELOW_DECK_COMBAT_FIXTURE: &str = r#"{
  "build_label": "below-deck-combat-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "client_ship_stat_lookup": {},
  "officer_core_stat_thresholds": {},
  "modifier_effects": {
    "below-iso": [{"source_id":"below-iso","source_name":"Iso","modifier_code":"707","modifier_label":"isolytic","op":"BUFFOPERATION_ADD","values":[0.20],"show_percentage":true}],
    "below-burning": [{"source_id":"below-burning","source_name":"Burning","modifier_code":"0","modifier_label":"burning","op":"BUFFOPERATION_ADD","values":[0.0],"attributes":{"condition":"burning_enemy","chance":0.85},"show_percentage":true}],
    "below-weak": [{"source_id":"below-weak","source_name":"Weak","modifier_code":"61","modifier_label":"hull","op":"BUFFOPERATION_ADD","values":[0.01],"show_percentage":true}],
    "side-burning-damage": [{"source_id":"side-burning-damage","source_name":"Burning Damage","modifier_code":"2","modifier_label":"damage","op":"BUFFOPERATION_ADD","values":[0.50],"attributes":{"requires_condition":"burning_enemy"},"show_percentage":true}],
    "cap-hostile": [],
    "side-hostile": []
  }
}"#;
```

- [ ] **Step 2: Run the failing below-deck test**

Run:

```bash
cargo test --test exact_optimizer_tests below_deck_solver_matches_bruteforce_for_supported_effects
```

Expected: FAIL because `solve_exact_below_deck` is not implemented.

- [ ] **Step 3: Implement exact below-deck search**

Add these types and functions to `src/core/exact_optimizer.rs`:

```rust
use crate::core::crew_effects::{evaluate_crew_effects, CrewMemberEffectInput, OfficerRole};

#[derive(Debug, Clone, Copy)]
pub struct BelowDeckSearchInput<'a> {
    pub combat_catalog: &'a CombatStaticCatalog,
    pub objective: Objective,
    pub ship: &'a OwnedShip,
    pub captain: &'a OwnedOfficer,
    pub first_bridge: &'a OwnedOfficer,
    pub second_bridge: &'a OwnedOfficer,
    pub below_deck_pool: &'a [OwnedOfficer],
    pub slots: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BelowDeckSearchResult {
    pub officers: Vec<OwnedOfficer>,
    pub score: f64,
    pub branches_evaluated: usize,
    pub branches_pruned: usize,
}

pub fn solve_exact_below_deck(
    input: BelowDeckSearchInput<'_>,
) -> Result<BelowDeckSearchResult, EffectSupportError> {
    let bridge_ids = [
        input.captain.officer_id.as_str(),
        input.first_bridge.officer_id.as_str(),
        input.second_bridge.officer_id.as_str(),
    ];
    let mut candidates = input
        .below_deck_pool
        .iter()
        .filter(|officer| !bridge_ids.contains(&officer.officer_id.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    candidates.sort_by(officer_identity_order);
    let slots = input.slots.min(candidates.len());

    let mut search = BelowDeckSearch {
        input,
        candidates,
        selected: Vec::new(),
        best: BelowDeckSearchResult {
            officers: Vec::new(),
            score: f64::NEG_INFINITY,
            branches_evaluated: 0,
            branches_pruned: 0,
        },
    };
    search.visit(0, slots)?;
    search.best.officers.sort_by(officer_identity_order);
    Ok(search.best)
}

struct BelowDeckSearch<'a> {
    input: BelowDeckSearchInput<'a>,
    candidates: Vec<OwnedOfficer>,
    selected: Vec<usize>,
    best: BelowDeckSearchResult,
}

impl BelowDeckSearch<'_> {
    fn visit(&mut self, start: usize, slots_left: usize) -> Result<(), EffectSupportError> {
        if slots_left == 0 {
            self.best.branches_evaluated += 1;
            let selected = self
                .selected
                .iter()
                .map(|index| self.candidates[*index].clone())
                .collect::<Vec<_>>();
            let score = self.score_selection(&selected)?;
            if score > self.best.score
                || (score == self.best.score
                    && officer_list_order(&selected, &self.best.officers) == std::cmp::Ordering::Less)
            {
                self.best.score = score;
                self.best.officers = selected;
            }
            return Ok(());
        }

        let remaining = self.candidates.len().saturating_sub(start);
        if remaining < slots_left {
            return Ok(());
        }

        for index in start..=self.candidates.len() - slots_left {
            self.selected.push(index);
            self.visit(index + 1, slots_left - 1)?;
            self.selected.pop();
        }
        Ok(())
    }

    fn score_selection(&self, below_deck: &[OwnedOfficer]) -> Result<f64, EffectSupportError> {
        let mut members = vec![
            CrewMemberEffectInput::new(self.input.captain, OfficerRole::Captain),
            CrewMemberEffectInput::new(self.input.first_bridge, OfficerRole::Bridge),
            CrewMemberEffectInput::new(self.input.second_bridge, OfficerRole::Bridge),
        ];
        for officer in below_deck {
            members.push(CrewMemberEffectInput::new(officer, OfficerRole::BelowDeck));
        }
        let effects = evaluate_crew_effects(self.input.combat_catalog, self.input.objective, &members)?;
        Ok(effect_bound_score(self.input.objective, &effects))
    }
}

fn effect_bound_score(
    objective: Objective,
    effects: &crate::core::crew_effects::CrewEffectState,
) -> f64 {
    let combat_score = effects.modifiers.all_damage
        + effects.modifiers.isolytic_damage
        + effects.modifiers.hull_hp
        + effects.modifiers.shield_hp
        + effects.modifiers.all_defense
        + effects.modifiers.all_piercing;
    match objective {
        Objective::StandardLoot | Objective::StandardLootPerKill => {
            combat_score + effects.reward.standard_loot
        }
        Objective::ChestLoot => combat_score + effects.reward.chest_loot,
        Objective::FactionReputation => combat_score + effects.reward.faction_reputation,
        Objective::KillsPerHull => combat_score,
    }
}

fn officer_list_order(left: &[OwnedOfficer], right: &[OwnedOfficer]) -> std::cmp::Ordering {
    left.iter()
        .map(|officer| (officer.display_name.as_str(), officer.officer_id.as_str()))
        .cmp(right.iter().map(|officer| {
            (officer.display_name.as_str(), officer.officer_id.as_str())
        }))
}
```

This first exact solver enumerates all below-deck combinations for correctness. Branch-and-bound pruning is added in Task 8 after full scoring and cache keys exist, so pruning can be proven against the real objective score.

- [ ] **Step 4: Run below-deck tests**

Run:

```bash
cargo test --test exact_optimizer_tests below_deck_solver_matches_bruteforce_for_supported_effects
```

Expected: PASS.

- [ ] **Step 5: Commit exact below-deck solver**

Run:

```bash
git add src/core/exact_optimizer.rs tests/exact_optimizer_tests.rs
git commit -m "Add exact below-deck solver"
```

Expected: commit succeeds.

---

### Task 7: Full Exact Combat Search Integration

**Files:**
- Modify: `src/core/exact_optimizer.rs`
- Modify: `src/core/optimizer.rs`
- Test: `tests/exact_optimizer_tests.rs`
- Test: `tests/optimizer_tests.rs`

- [ ] **Step 1: Add failing full-search test**

Append this test to `tests/exact_optimizer_tests.rs`:

```rust
use stfc_crew_optimizer_rust::core::combat_modifiers::ModifierTotals;
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::exact_optimizer::optimize_exact_with_combat;
use stfc_crew_optimizer_rust::core::projection_input::build_projection_sources;

#[test]
fn exact_search_returns_one_exact_winner_for_policy_selected_ship() {
    let catalog = StaticCatalog::from_json(EXACT_SEARCH_FIXTURE).expect("static catalog");
    let combat_catalog = CombatStaticCatalog::from_json(EXACT_SEARCH_COMBAT_FIXTURE).expect("combat catalog");
    let snapshot = exact_search_snapshot();
    let profile = PlayerProfile::from_snapshot(&snapshot, &catalog);
    let projection_sources = build_projection_sources(&snapshot, &combat_catalog);

    let report = optimize_exact_with_combat(
        &catalog,
        &combat_catalog,
        &projection_sources,
        ModifierTotals::default(),
        &profile,
        OptimizationRequest::new("target-hull-hostile-hull", Objective::KillsPerHull),
    );

    let audit = report.audit.as_ref().expect("exact audit");
    assert_eq!(audit.exactness_status, ExactnessStatus::Exact);
    assert_eq!(audit.searched_ships.len(), 1);
    assert_eq!(audit.searched_ships[0].reason, SearchedShipReason::HardCounter);
    assert_eq!(report.results.len(), 1);
    let result = &report.results[0];
    assert_eq!(result.ship.ship_id, "player-real-ship");
    assert_eq!(result.crew.captain.officer_id, "cap");
    assert_eq!(
        result
            .crew
            .below_deck
            .iter()
            .map(|officer| officer.officer_id.as_str())
            .collect::<Vec<_>>(),
        vec!["below-burning", "below-iso"]
    );
    assert!(audit.bridge_combinations_evaluated > 0);
    assert!(audit.below_deck_branches_evaluated > 0);
}
```

Use the existing `COMBAT_FIXTURE_CATALOG` shape from `tests/optimizer_tests.rs` as the source for `EXACT_SEARCH_COMBAT_FIXTURE`, and add a hard-counter target plus officers from the below-deck fixture. The snapshot must include one combat-ready ship row with components:

```rust
fn exact_search_snapshot() -> RawSnapshot {
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("ship".to_string())
        .or_default()
        .insert("player-real-ship".to_string(), json!({
            "type": "ship",
            "psid": "player-real-ship",
            "hull_id": "player-hull",
            "tier": 1,
            "level": 1,
            "components": ["player-armor", "player-shield", "player-engine", "player-weapon"]
        }));
    for oid in ["cap", "side-a", "side-b", "below-iso", "below-burning", "below-weak"] {
        snapshot
            .by_type
            .entry("officer".to_string())
            .or_default()
            .insert(oid.to_string(), json!({"type":"officer","oid":oid,"rank":1,"level":1}));
    }
    snapshot
}
```

- [ ] **Step 2: Run the failing full-search test**

Run:

```bash
cargo test --test exact_optimizer_tests exact_search_returns_one_exact_winner_for_policy_selected_ship
```

Expected: FAIL because `optimize_exact_with_combat` still returns the skeleton report.

- [ ] **Step 3: Implement full exact search**

Replace the skeleton body of `optimize_exact_with_combat` in `src/core/exact_optimizer.rs` with a real search:

```rust
pub fn optimize_exact_with_combat(
    catalog: &StaticCatalog,
    combat_catalog: &CombatStaticCatalog,
    projection_sources: &ProjectionSources,
    base_modifiers: ModifierTotals,
    profile: &PlayerProfile,
    request: OptimizationRequest,
) -> OptimizationReport {
    let started = std::time::Instant::now();
    let mut missing_inputs = profile.missing_inputs.clone();
    let mut warnings = Vec::new();
    let Some(target) = catalog.target_by_id(&request.target_id).cloned() else {
        missing_inputs.push(format!("target {} is missing from static catalog", request.target_id));
        return unavailable_report(
            request,
            None,
            warnings,
            missing_inputs,
            ExactnessStatus::UnavailableMissingInputs,
            started,
        );
    };

    let ship_candidates = select_exact_ship_candidates(profile, &target);
    if ship_candidates.is_empty() {
        missing_inputs.push("no eligible owned ships are available for this target".to_string());
    }
    let role_pools = exact_role_pools(&profile.owned_officers, request.objective);
    if role_pools.captains.is_empty() {
        missing_inputs.push("no eligible captain candidates are available".to_string());
    }
    if role_pools.bridge.len() < 2 {
        missing_inputs.push("at least two eligible bridge officer candidates are required".to_string());
    }
    if !missing_inputs.is_empty() {
        return unavailable_report(
            request,
            Some(target),
            warnings,
            missing_inputs,
            ExactnessStatus::UnavailableMissingInputs,
            started,
        );
    }

    let projected_profiles = projection_sources
        .player_ships
        .iter()
        .map(|profile| (profile.player_ship_id.as_str(), profile))
        .collect::<std::collections::BTreeMap<_, _>>();
    let target_ship = match target_combat_ship(combat_catalog, &target) {
        Ok(target_ship) => target_ship,
        Err(error) => {
            missing_inputs.push(format!("target {} is missing combat static data: {error}", target.id));
            return unavailable_report(
                request,
                Some(target),
                warnings,
                missing_inputs,
                ExactnessStatus::UnavailableMissingInputs,
                started,
            );
        }
    };

    let mut audit = OptimizationAudit {
        exactness_status: ExactnessStatus::Exact,
        searched_ships: ship_candidates.iter().map(searched_ship_audit).collect(),
        eligible_captains: role_pools.captains.len(),
        eligible_bridge_officers: role_pools.bridge.len(),
        eligible_below_deck_officers: role_pools.below_deck.len(),
        bridge_combinations_evaluated: 0,
        below_deck_branches_evaluated: 0,
        below_deck_branches_pruned: 0,
        projection_cache: ProjectionCacheAudit::default(),
        elapsed_ms: 0,
        advisory_threshold_crossed: false,
        notes: Vec::new(),
    };
    let mut best_results = Vec::new();

    for ship_candidate in &ship_candidates {
        let Some(player_profile) = projected_profiles.get(ship_candidate.ship.ship_id.as_str()) else {
            missing_inputs.push(format!("ship {} has no live combat projection profile", ship_candidate.ship.ship_id));
            continue;
        };
        let best = match search_ship_crews(
            combat_catalog,
            &target,
            &target_ship,
            &ship_candidate.ship,
            player_profile,
            base_modifiers,
            &request,
            &role_pools,
            &mut audit,
        ) {
            Ok(Some(best)) => best,
            Ok(None) => continue,
            Err(error) => {
                audit.exactness_status = ExactnessStatus::UnavailableUnsupportedEffect;
                missing_inputs.push(format!("unsupported officer effect: {error}"));
                return OptimizationReport {
                    request,
                    target: Some(target),
                    results: Vec::new(),
                    warnings,
                    missing_inputs,
                    audit: Some(finalize_audit(audit, started)),
                };
            }
        };
        push_result(&mut best_results, best);
    }

    audit.elapsed_ms = started.elapsed().as_millis();
    audit.advisory_threshold_crossed = audit.elapsed_ms >= 15_000;
    if audit.advisory_threshold_crossed {
        audit.notes.push("exact crew search exceeded 15s target".to_string());
    }
    if !missing_inputs.is_empty() && best_results.is_empty() {
        audit.exactness_status = ExactnessStatus::UnavailableMissingInputs;
    }

    OptimizationReport {
        request,
        target: Some(target),
        results: best_results,
        warnings,
        missing_inputs,
        audit: Some(audit),
    }
}
```

Implement the helper functions used above in the same module:

- `target_combat_ship`
- `search_ship_crews`
- `score_full_candidate`
- `crew_effect_members`
- `combat_projection_for_exact_candidate`
- `score_projection`
- `push_result`
- `unavailable_report`
- `finalize_audit`

Use the existing projection functions directly:

```rust
use crate::core::projection::{
    project_single_target_with_context, ProjectionBattleClass, ProjectionContext,
    ProjectionRequest, ProjectionSide,
};
```

Keep the battle-class mapping consistent with the current optimizer:

```rust
fn projection_battle_class_for_target(target: &TargetSpec) -> ProjectionBattleClass {
    let search_text = format!(
        "{} {} {}",
        target.target_class, target.family_name, target.display_name
    )
    .to_lowercase();
    if search_text.contains("wave") && search_text.contains("defense") {
        ProjectionBattleClass::WaveDefense
    } else if target.target_class == "armada" {
        ProjectionBattleClass::Armada
    } else if target.target_class == "hostile" {
        ProjectionBattleClass::StandardHostile
    } else {
        ProjectionBattleClass::Other
    }
}
```

Score full candidates by applying `CrewEffectState` to `base_modifiers`, projecting outgoing and incoming combat, setting reward per kill from the selected objective, and using:

```rust
fn score_projection(objective: Objective, reward_per_kill: f64, projection: &CombatProjection) -> f64 {
    match objective {
        Objective::KillsPerHull => projection.kills_per_hull,
        Objective::StandardLootPerKill => reward_per_kill,
        _ => reward_per_kill / projection.hull_spent_per_kill.max(1.0),
    }
}
```

Make `search_ship_crews` return `Result<Option<OptimizationResult>, EffectSupportError>`. Any `EffectSupportError` from `evaluate_crew_effects` or `solve_exact_below_deck` must become `ExactnessStatus::UnavailableUnsupportedEffect` on the report, not a low score.

- [ ] **Step 4: Delegate `optimize_with_combat` to exact search**

In `src/core/optimizer.rs`, import and call the exact optimizer at the start of `optimize_with_combat`:

```rust
use crate::core::exact_optimizer::optimize_exact_with_combat;

pub fn optimize_with_combat(
    catalog: &StaticCatalog,
    combat_catalog: &CombatStaticCatalog,
    projection_sources: &ProjectionSources,
    modifier_totals: ModifierTotals,
    profile: &PlayerProfile,
    request: OptimizationRequest,
) -> OptimizationReport {
    optimize_exact_with_combat(
        catalog,
        combat_catalog,
        projection_sources,
        modifier_totals,
        profile,
        request,
    )
}
```

Leave non-combat `optimize` on the current estimate path for now. It is used by existing non-combat tests and does not have live combat inputs.

- [ ] **Step 5: Update existing combat optimizer tests**

In `tests/optimizer_tests.rs`, update combat-backed tests that currently expect three capped results. For `optimizer_uses_combat_projection_sources_when_available`, assert exact audit instead:

```rust
assert_eq!(report.results.len(), 1);
assert_eq!(
    report.audit.as_ref().expect("audit").exactness_status,
    ExactnessStatus::Exact
);
assert!(report
    .results
    .iter()
    .all(|result| result.projection.hull_capacity == 1000.0));
```

For below-deck combat tests, keep the below-deck assertions and change result count expectations to `1` or `!report.results.is_empty()` depending on whether the test fixture searches one or two ships.

- [ ] **Step 6: Run exact and optimizer tests**

Run:

```bash
cargo test --test exact_optimizer_tests exact_search_returns_one_exact_winner_for_policy_selected_ship
cargo test --test optimizer_tests combat_optimizer
```

Expected: both commands PASS.

- [ ] **Step 7: Commit exact combat integration**

Run:

```bash
git add src/core/exact_optimizer.rs src/core/optimizer.rs tests/exact_optimizer_tests.rs tests/optimizer_tests.rs
git commit -m "Wire exact combat crew optimization"
```

Expected: commit succeeds.

---

### Task 8: Projection Cache, Branch Bounds, And Advisory Timing

**Files:**
- Modify: `src/core/exact_optimizer.rs`
- Test: `tests/exact_optimizer_tests.rs`

- [ ] **Step 1: Add failing audit/performance tests**

Append these tests:

```rust
use stfc_crew_optimizer_rust::core::exact_optimizer::{
    advisory_threshold_crossed, normalized_effect_cache_key,
};

#[test]
fn advisory_threshold_is_reported_without_stopping_exactness() {
    assert!(!advisory_threshold_crossed(14_999));
    assert!(advisory_threshold_crossed(15_000));
}

#[test]
fn effect_cache_key_matches_equivalent_modifier_states() {
    let mut left = ModifierTotals::default();
    let mut right = ModifierTotals::default();
    left.all_damage = -0.0;
    right.all_damage = 0.0;

    assert_eq!(
        normalized_effect_cache_key(left, Default::default()),
        normalized_effect_cache_key(right, Default::default())
    );
}
```

- [ ] **Step 2: Run failing audit/performance tests**

Run:

```bash
cargo test --test exact_optimizer_tests advisory_threshold effect_cache_key
```

Expected: FAIL because the helper functions are missing.

- [ ] **Step 3: Implement advisory and cache helpers**

Add to `src/core/exact_optimizer.rs`:

```rust
pub fn advisory_threshold_crossed(elapsed_ms: u128) -> bool {
    elapsed_ms >= 15_000
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct EffectCacheKey {
    modifiers: [u64; 31],
    burning_enemy: u64,
}

pub fn normalized_effect_cache_key(
    modifiers: ModifierTotals,
    conditions: crate::core::crew_effects::ConditionProbabilities,
) -> EffectCacheKey {
    EffectCacheKey {
        modifiers: modifier_totals_cache_key(modifiers),
        burning_enemy: f64_cache_bits(conditions.burning_enemy),
    }
}

fn modifier_totals_cache_key(modifiers: ModifierTotals) -> [u64; 31] {
    [
        f64_cache_bits(modifiers.all_damage),
        f64_cache_bits(modifiers.shot_count),
        f64_cache_bits(modifiers.all_load_speed),
        f64_cache_bits(modifiers.all_reload_speed),
        f64_cache_bits(modifiers.accuracy),
        f64_cache_bits(modifiers.armor_piercing),
        f64_cache_bits(modifiers.shield_piercing),
        f64_cache_bits(modifiers.dodge),
        f64_cache_bits(modifiers.armor),
        f64_cache_bits(modifiers.shield),
        f64_cache_bits(modifiers.all_piercing),
        f64_cache_bits(modifiers.all_defense),
        f64_cache_bits(modifiers.shield_mitigation),
        f64_cache_bits(modifiers.shield_bypass),
        f64_cache_bits(modifiers.hull_hp),
        f64_cache_bits(modifiers.shield_hp),
        f64_cache_bits(modifiers.crit_chance),
        f64_cache_bits(modifiers.crit_modifier),
        f64_cache_bits(modifiers.shield_repair),
        f64_cache_bits(modifiers.hull_repair),
        f64_cache_bits(modifiers.officer_attack),
        f64_cache_bits(modifiers.officer_defense),
        f64_cache_bits(modifiers.officer_health),
        f64_cache_bits(modifiers.officer_all),
        f64_cache_bits(modifiers.wave_defense_damage),
        f64_cache_bits(modifiers.shield_regen_time),
        f64_cache_bits(modifiers.isolytic_damage),
        f64_cache_bits(modifiers.isolytic_defense),
        f64_cache_bits(modifiers.apex_barrier),
        f64_cache_bits(modifiers.hyperthermic_stabilizer),
        f64_cache_bits(modifiers.hyperthermic_decay),
    ]
}

fn f64_cache_bits(value: f64) -> u64 {
    if value == 0.0 {
        0.0f64.to_bits()
    } else {
        value.to_bits()
    }
}
```

Use `advisory_threshold_crossed(audit.elapsed_ms)` in `optimize_exact_with_combat`.

- [ ] **Step 4: Use projection cache in full search**

In `search_ship_crews`, create a `BTreeMap<EffectCacheKey, Result<CombatProjection, String>>`. Before projecting a candidate, build a key from the final `ModifierTotals` plus condition probabilities. Increment `audit.projection_cache.hits` or `audit.projection_cache.misses` on lookup.

The cache lookup shape should be:

```rust
let cache_key = normalized_effect_cache_key(modifier_totals, effect_state.conditions);
let projection = if let Some(cached) = projection_cache.get(&cache_key) {
    audit.projection_cache.hits += 1;
    cached.clone().ok()?
} else {
    audit.projection_cache.misses += 1;
    let computed = combat_projection_for_exact_candidate(...);
    projection_cache.insert(cache_key, computed.clone());
    computed.ok()?
};
```

- [ ] **Step 5: Add conservative below-deck pruning**

In `solve_exact_below_deck`, add a branch upper bound that is safe for the current supported evaluator:

```rust
fn optimistic_remaining_score(
    objective: Objective,
    current_score: f64,
    candidates: &[OwnedOfficer],
    start: usize,
    slots_left: usize,
) -> f64 {
    let mut bonuses = candidates[start..]
        .iter()
        .map(|officer| {
            officer.spec.attack_bonus.max(0.0)
                + officer.spec.defense_bonus.max(0.0)
                + officer.spec.loot_bonus.max(0.0)
                + officer.spec.rep_bonus.max(0.0)
                + officer.spec.core_attack.max(0.0)
                + officer.spec.core_defense.max(0.0)
                + officer.spec.core_health.max(0.0)
        })
        .collect::<Vec<_>>();
    bonuses.sort_by(|left, right| right.total_cmp(left));
    let remaining = bonuses.into_iter().take(slots_left).sum::<f64>();
    match objective {
        Objective::KillsPerHull => current_score + remaining,
        _ => current_score + remaining,
    }
}
```

Use this only to prune when it is lower than the incumbent. If condition effects or unsupported bounded effects are present in remaining candidates, skip pruning for that branch and enumerate it. Increment `branches_pruned` only when a branch is actually skipped.

- [ ] **Step 6: Run audit and exact tests**

Run:

```bash
cargo test --test exact_optimizer_tests advisory_threshold effect_cache_key
cargo test --test exact_optimizer_tests below_deck_solver_matches_bruteforce_for_supported_effects
cargo test --test exact_optimizer_tests exact_search_returns_one_exact_winner_for_policy_selected_ship
```

Expected: all commands PASS.

- [ ] **Step 7: Commit cache and advisory reporting**

Run:

```bash
git add src/core/exact_optimizer.rs tests/exact_optimizer_tests.rs
git commit -m "Add exact optimizer cache and advisory audit"
```

Expected: commit succeeds.

---

### Task 9: App And Dashboard Audit Surfacing

**Files:**
- Modify: `src/views/dashboard.rs`
- Modify: `tests/app_state_tests.rs`
- Test: `tests/dashboard_layout_tests.rs`

- [ ] **Step 1: Add failing app-state audit assertion**

In `tests/app_state_tests.rs`, update `searches_targets_and_optimizes_against_latest_snapshot`:

```rust
let audit = report.audit.as_ref().expect("exact audit");
assert!(matches!(
    audit.exactness_status,
    ExactnessStatus::Exact | ExactnessStatus::UnavailableMissingInputs
));
```

Import `ExactnessStatus`:

```rust
use stfc_crew_optimizer_rust::core::optimizer::ExactnessStatus;
```

- [ ] **Step 2: Add failing dashboard audit rendering test**

In `tests/dashboard_layout_tests.rs`, add an assertion to the optimizer rendering test that the output contains the exactness confidence note. Use the existing rendered RSX string pattern and assert:

```rust
assert!(dashboard.contains("exact crew search"));
```

- [ ] **Step 3: Run failing app/dashboard tests**

Run:

```bash
cargo test --test app_state_tests searches_targets_and_optimizes_against_latest_snapshot
cargo test --test dashboard_layout_tests
```

Expected: app-state may already pass once Task 7 is complete; dashboard test fails until audit text is rendered.

- [ ] **Step 4: Add audit notes to dashboard result rendering**

In `src/views/dashboard.rs`, update `OptimizerResults` to include audit notes in the existing warning list. Build these strings before `rsx!`:

```rust
let audit_notes = report
    .audit
    .as_ref()
    .map(|audit| {
        let mut notes = vec![format!(
            "exact crew search: {:?}, elapsed {}ms, bridge crews {}, below-deck branches {}",
            audit.exactness_status,
            audit.elapsed_ms,
            audit.bridge_combinations_evaluated,
            audit.below_deck_branches_evaluated
        )];
        if audit.advisory_threshold_crossed {
            notes.push("exact crew search exceeded 15s target".to_string());
        }
        notes.extend(audit.notes.clone());
        notes
    })
    .unwrap_or_default();
let has_warnings = !report.warnings.is_empty()
    || !report.missing_inputs.is_empty()
    || !audit_notes.is_empty();
```

Render `audit_notes` in the existing `warning-list`:

```rust
for note in audit_notes.iter() {
    p { "{note}" }
}
```

- [ ] **Step 5: Run app/dashboard tests**

Run:

```bash
cargo test --test app_state_tests searches_targets_and_optimizes_against_latest_snapshot
cargo test --test dashboard_layout_tests
```

Expected: both commands PASS.

- [ ] **Step 6: Commit audit surfacing**

Run:

```bash
git add src/views/dashboard.rs tests/app_state_tests.rs tests/dashboard_layout_tests.rs
git commit -m "Surface exact optimization audit"
```

Expected: commit succeeds.

---

### Task 10: Final Verification

**Files:**
- All changed files

- [ ] **Step 1: Run formatting check**

Run:

```bash
cargo fmt -- --check
```

Expected: PASS.

- [ ] **Step 2: Run focused test suite**

Run:

```bash
cargo test --test crew_effects_tests
cargo test --test exact_optimizer_tests
cargo test --test optimizer_tests
cargo test --test app_state_tests
cargo test --test dashboard_layout_tests
```

Expected: PASS.

- [ ] **Step 3: Run full test suite**

Run:

```bash
cargo test
```

Expected: PASS. If a pre-existing unrelated fixture failure appears, capture the exact test name and error before deciding whether it belongs in this work.

- [ ] **Step 4: Run clippy**

Run:

```bash
cargo clippy --all-targets -- -D warnings
```

Expected: PASS.

- [ ] **Step 5: Check diff hygiene**

Run:

```bash
git diff --check
git status --short
```

Expected: `git diff --check` exits 0. `git status --short` shows only intentional files if final changes are not yet committed.

- [ ] **Step 6: Commit final verification fixes if needed**

If verification required small fixes, commit them:

```bash
git add <fixed-files>
git commit -m "Fix exact optimization verification issues"
```

Expected: commit succeeds when there are fixes. If there are no fixes, skip this commit.
