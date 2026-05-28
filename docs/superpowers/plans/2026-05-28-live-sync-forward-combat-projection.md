# Live Sync Forward Combat Projection Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust forward-combat projection core that uses static-dump combat data plus account-specific data from the live HTTP sync snapshot only.

**Architecture:** Add a small embedded combat static catalog, pure combat formulas, a snapshot-to-input translation layer, live modifier aggregation, deterministic projection, and a compact dashboard readout. Do not port Python fitting, reports, or validation artifacts; ineligible formulas are omitted rather than exposed with missing inputs.

**Tech Stack:** Rust 2021, serde/serde_json, existing Dioxus 0.7 app, existing Axum sync receiver, Cargo tests, existing decoded-static generator pattern.

**Spec:** `docs/superpowers/specs/2026-05-28-live-sync-forward-combat-projection-design.md`

---

## Scope Check

This plan implements one usable slice:

- Generate and embed static combat data from decoded statics.
- Reconstruct player ship combat baselines from live sync ship rows.
- Aggregate supported live/profile modifiers from synced rows and static effect definitions.
- Project deterministic single-target rounds using eligible formulas only.
- Surface readiness and projection output in the dashboard.

It does not add Python report support, formula fitting, battle observation replay, runtime decoded-static selection, or mechanics that require unavailable account-specific data.

## File Structure

| File | Action | Responsibility |
|---|---|---|
| `src/bin/build_combat_static_catalog.rs` | Create | Generate compact combat statics from decoded-static JSON |
| `src/core/combat_static_catalog.rs` | Create | Runtime static combat catalog types and lookup helpers |
| `src/core/combat_model.rs` | Create | Pure mechanics: triangle, raw weapon damage, shield allocation |
| `src/core/projection_input.rs` | Create | Convert `RawSnapshot + CombatStaticCatalog` into typed projection inputs and readiness gaps |
| `src/core/combat_modifiers.rs` | Create | Aggregate supported live/profile modifiers from sync rows and static effect definitions |
| `src/core/projection.rs` | Create | Deterministic round-by-round forward projection |
| `src/core/app_state.rs` | Modify | Add projection readiness to `DashboardModel` |
| `src/core/mod.rs` | Modify | Export new core modules |
| `src/views/dashboard.rs` | Modify | Show combat readiness and projection output |
| `tests/combat_static_catalog_tests.rs` | Create | Static catalog fixture coverage |
| `tests/combat_model_tests.rs` | Create | Pure formula coverage |
| `tests/projection_input_tests.rs` | Create | Snapshot translation and readiness gap coverage |
| `tests/combat_modifiers_tests.rs` | Create | Live modifier aggregation coverage |
| `tests/projection_tests.rs` | Create | End-to-end deterministic projection coverage |

---

### Task 1: Static Combat Catalog Generator

**Files:**
- Create: `src/bin/build_combat_static_catalog.rs`
- Create: `src/core/combat_static_catalog.rs`
- Modify: `src/core/mod.rs`
- Test: `tests/combat_static_catalog_tests.rs`

- [ ] **Step 1: Write the failing runtime catalog test**

Create `tests/combat_static_catalog_tests.rs`:

```rust
use stfc_crew_optimizer_rust::core::combat_static_catalog::{CombatStaticCatalog, HullType};

#[test]
fn resolves_static_ship_from_synced_hull_components_tier_and_level() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let ship = catalog
        .static_ship("hull-1", &["armor-1".to_string(), "shield-1".to_string(), "engine-1".to_string(), "weapon-1".to_string()], 2, 10)
        .expect("ship resolves");

    assert_eq!(ship.hull.id, "hull-1");
    assert_eq!(ship.hull.hull_type, HullType::Battleship);
    assert_eq!(ship.base.hull_hp, 1100.0);
    assert_eq!(ship.base.shield_hp, 500.0);
    assert_eq!(ship.base.armor_plating, 210.0);
    assert_eq!(ship.base.shield_absorption, 120.0);
    assert_eq!(ship.base.dodge, 70.0);
    assert_eq!(ship.base.accuracy, 90.0);
    assert_eq!(ship.weapons[0].id, "weapon-1");
}

#[test]
fn reports_missing_static_ship_inputs() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let err = catalog
        .static_ship("missing-hull", &[], 1, 1)
        .expect_err("missing hull fails");

    assert_eq!(err.to_string(), "missing static hull missing-hull");
}

const FIXTURE: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {
    "hull-1": {
      "id": "hull-1",
      "name": "Test Battleship",
      "hull_type": "HULLTYPE_BATTLESHIP",
      "default_component_ids": ["armor-1", "shield-1", "engine-1", "weapon-1"]
    }
  },
  "components": {
    "armor-1": {
      "id": "armor-1",
      "name": "Armor",
      "component_type": "COMPONENTTYPE_ARMOR",
      "hull_hp": 1000.0,
      "armor_plating": 200.0
    },
    "shield-1": {
      "id": "shield-1",
      "name": "Shield",
      "component_type": "COMPONENTTYPE_SHIELD",
      "shield_hp": 500.0,
      "shield_absorption": 120.0,
      "shield_mitigation": 0.8
    },
    "engine-1": {
      "id": "engine-1",
      "name": "Engine",
      "component_type": "COMPONENTTYPE_IMPULSE",
      "dodge": 70.0
    },
    "weapon-1": {
      "id": "weapon-1",
      "name": "Weapon",
      "component_type": "COMPONENTTYPE_WEAPON",
      "weapon": {
        "minimum_damage": 100.0,
        "maximum_damage": 300.0,
        "shots": 2.0,
        "warm_up": 1,
        "cooldown": 2,
        "accuracy": 90.0,
        "penetration": 80.0,
        "modulation": 60.0,
        "crit_chance": 0.1,
        "crit_modifier": 1.5
      }
    }
  },
  "ship_tier_modifiers": {
    "hull-1": {
      "2": {
        "hull_hp": 100.0,
        "armor_plating": 10.0
      }
    }
  },
  "modifier_effects": {}
}"#;
```

- [ ] **Step 2: Run the test and verify it fails**

Run:

```bash
cargo test --test combat_static_catalog_tests
```

Expected: FAIL because `core::combat_static_catalog` is not defined.

- [ ] **Step 3: Implement runtime catalog types and lookup**

Create `src/core/combat_static_catalog.rs`:

```rust
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HullType {
    Armada,
    Battleship,
    Explorer,
    Interceptor,
    Destroyer,
    Survey,
    Unknown,
}

impl HullType {
    pub fn from_static(value: &str) -> Self {
        match value {
            "HULLTYPE_ARMADATARGET" => Self::Armada,
            "HULLTYPE_BATTLESHIP" => Self::Battleship,
            "HULLTYPE_EXPLORER" => Self::Explorer,
            "HULLTYPE_INTERCEPTOR" => Self::Interceptor,
            "HULLTYPE_DESTROYER" => Self::Destroyer,
            "HULLTYPE_SURVEY" => Self::Survey,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatStaticCatalog {
    pub build_label: String,
    pub hulls: BTreeMap<String, CombatStaticHull>,
    pub components: BTreeMap<String, CombatStaticComponent>,
    #[serde(default)]
    pub ship_tier_modifiers: BTreeMap<String, BTreeMap<String, CombatBaseStats>>,
    #[serde(default)]
    pub modifier_effects: BTreeMap<String, Vec<CombatModifierEffect>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatStaticHull {
    pub id: String,
    pub name: Option<String>,
    #[serde(rename = "hull_type")]
    pub raw_hull_type: String,
    #[serde(default)]
    pub default_component_ids: Vec<String>,
}

impl CombatStaticHull {
    pub fn hull_type(&self) -> HullType {
        HullType::from_static(&self.raw_hull_type)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatStaticComponent {
    pub id: String,
    pub name: Option<String>,
    pub component_type: String,
    #[serde(default)]
    pub hull_hp: f64,
    #[serde(default)]
    pub shield_hp: f64,
    #[serde(default)]
    pub armor_plating: f64,
    #[serde(default)]
    pub shield_absorption: f64,
    #[serde(default)]
    pub shield_mitigation: f64,
    #[serde(default)]
    pub dodge: f64,
    pub weapon: Option<CombatStaticWeapon>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatStaticWeapon {
    pub minimum_damage: f64,
    pub maximum_damage: f64,
    pub shots: f64,
    pub warm_up: u32,
    pub cooldown: u32,
    pub accuracy: f64,
    pub penetration: f64,
    pub modulation: f64,
    pub crit_chance: f64,
    pub crit_modifier: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct CombatBaseStats {
    #[serde(default)]
    pub hull_hp: f64,
    #[serde(default)]
    pub shield_hp: f64,
    #[serde(default)]
    pub armor_plating: f64,
    #[serde(default)]
    pub shield_absorption: f64,
    #[serde(default)]
    pub shield_mitigation: f64,
    #[serde(default)]
    pub dodge: f64,
    #[serde(default)]
    pub accuracy: f64,
    #[serde(default)]
    pub armor_piercing: f64,
    #[serde(default)]
    pub shield_piercing: f64,
    #[serde(default)]
    pub crit_chance: f64,
    #[serde(default)]
    pub crit_modifier: f64,
}

impl CombatBaseStats {
    pub fn add_assign(&mut self, other: Self) {
        self.hull_hp += other.hull_hp;
        self.shield_hp += other.shield_hp;
        self.armor_plating += other.armor_plating;
        self.shield_absorption += other.shield_absorption;
        self.shield_mitigation += other.shield_mitigation;
        self.dodge += other.dodge;
        self.accuracy += other.accuracy;
        self.armor_piercing += other.armor_piercing;
        self.shield_piercing += other.shield_piercing;
        self.crit_chance += other.crit_chance;
        self.crit_modifier += other.crit_modifier;
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatModifierEffect {
    pub source_id: String,
    pub modifier_code: String,
    pub op: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CombatStaticShip {
    pub hull: ResolvedHull,
    pub base: CombatBaseStats,
    pub weapons: Vec<ResolvedWeapon>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedHull {
    pub id: String,
    pub name: Option<String>,
    pub hull_type: HullType,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedWeapon {
    pub id: String,
    pub name: Option<String>,
    pub stats: CombatStaticWeapon,
}

#[derive(Debug, Error)]
pub enum CombatStaticCatalogError {
    #[error("decode combat static catalog: {0}")]
    Decode(#[from] serde_json::Error),
    #[error("missing static hull {0}")]
    MissingHull(String),
}

impl CombatStaticCatalog {
    pub fn from_json(json: &str) -> Result<Self, CombatStaticCatalogError> {
        Ok(serde_json::from_str(json)?)
    }

    pub fn static_ship(
        &self,
        hull_id: &str,
        component_ids: &[String],
        tier: i64,
        _level: i64,
    ) -> Result<CombatStaticShip, CombatStaticCatalogError> {
        let hull = self
            .hulls
            .get(hull_id)
            .ok_or_else(|| CombatStaticCatalogError::MissingHull(hull_id.to_string()))?;
        let ids = if component_ids.is_empty() {
            &hull.default_component_ids
        } else {
            component_ids
        };
        let mut base = CombatBaseStats::default();
        let mut weapons = Vec::new();

        for component_id in ids {
            let Some(component) = self.components.get(component_id) else {
                continue;
            };
            base.hull_hp += component.hull_hp;
            base.shield_hp += component.shield_hp;
            base.armor_plating += component.armor_plating;
            base.shield_absorption += component.shield_absorption;
            base.shield_mitigation = component.shield_mitigation.max(base.shield_mitigation);
            base.dodge += component.dodge;
            if let Some(weapon) = &component.weapon {
                base.accuracy = base.accuracy.max(weapon.accuracy);
                base.armor_piercing = base.armor_piercing.max(weapon.penetration);
                base.shield_piercing = base.shield_piercing.max(weapon.modulation);
                base.crit_chance = base.crit_chance.max(weapon.crit_chance);
                base.crit_modifier = base.crit_modifier.max(weapon.crit_modifier);
                weapons.push(ResolvedWeapon {
                    id: component.id.clone(),
                    name: component.name.clone(),
                    stats: weapon.clone(),
                });
            }
        }

        if let Some(tiers) = self.ship_tier_modifiers.get(hull_id) {
            if let Some(modifiers) = tiers.get(&tier.to_string()) {
                base.add_assign(*modifiers);
            }
        }

        Ok(CombatStaticShip {
            hull: ResolvedHull {
                id: hull.id.clone(),
                name: hull.name.clone(),
                hull_type: hull.hull_type(),
            },
            base,
            weapons,
        })
    }
}
```

Modify `src/core/mod.rs`:

```rust
pub mod app_state;
pub mod buff_summary;
pub mod combat_static_catalog;
pub mod raw_snapshot;
pub mod receiver;
pub mod snapshot_store;
pub mod static_catalog;
pub mod sync_payload;
```

- [ ] **Step 4: Run the test and verify it passes**

Run:

```bash
cargo test --test combat_static_catalog_tests
```

Expected: PASS.

- [ ] **Step 5: Add the decoded-static generator**

Create `src/bin/build_combat_static_catalog.rs`:

```rust
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
struct Catalog {
    build_label: String,
    hulls: BTreeMap<String, Hull>,
    components: BTreeMap<String, Component>,
    ship_tier_modifiers: BTreeMap<String, BTreeMap<String, Stats>>,
    modifier_effects: BTreeMap<String, Vec<Effect>>,
}

#[derive(Debug, Serialize)]
struct Hull {
    id: String,
    name: Option<String>,
    hull_type: String,
    default_component_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
struct Component {
    id: String,
    name: Option<String>,
    component_type: String,
    #[serde(skip_serializing_if = "is_zero")]
    hull_hp: f64,
    #[serde(skip_serializing_if = "is_zero")]
    shield_hp: f64,
    #[serde(skip_serializing_if = "is_zero")]
    armor_plating: f64,
    #[serde(skip_serializing_if = "is_zero")]
    shield_absorption: f64,
    #[serde(skip_serializing_if = "is_zero")]
    shield_mitigation: f64,
    #[serde(skip_serializing_if = "is_zero")]
    dodge: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    weapon: Option<Weapon>,
}

#[derive(Debug, Serialize)]
struct Weapon {
    minimum_damage: f64,
    maximum_damage: f64,
    shots: f64,
    warm_up: u32,
    cooldown: u32,
    accuracy: f64,
    penetration: f64,
    modulation: f64,
    crit_chance: f64,
    crit_modifier: f64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
struct Stats {
    #[serde(skip_serializing_if = "is_zero")]
    hull_hp: f64,
    #[serde(skip_serializing_if = "is_zero")]
    shield_hp: f64,
    #[serde(skip_serializing_if = "is_zero")]
    armor_plating: f64,
    #[serde(skip_serializing_if = "is_zero")]
    shield_absorption: f64,
    #[serde(skip_serializing_if = "is_zero")]
    shield_mitigation: f64,
    #[serde(skip_serializing_if = "is_zero")]
    dodge: f64,
    #[serde(skip_serializing_if = "is_zero")]
    accuracy: f64,
    #[serde(skip_serializing_if = "is_zero")]
    armor_piercing: f64,
    #[serde(skip_serializing_if = "is_zero")]
    shield_piercing: f64,
    #[serde(skip_serializing_if = "is_zero")]
    crit_chance: f64,
    #[serde(skip_serializing_if = "is_zero")]
    crit_modifier: f64,
}

#[derive(Debug, Serialize)]
struct Effect {
    source_id: String,
    modifier_code: String,
    op: String,
    values: Vec<f64>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let decoded_dir = PathBuf::from(
        args.next()
            .expect("usage: build_combat_static_catalog <decoded-static-dir> <out-json>"),
    );
    let out_path = PathBuf::from(
        args.next()
            .expect("usage: build_combat_static_catalog <decoded-static-dir> <out-json>"),
    );

    let catalog = Catalog {
        build_label: "combat-static-v1".to_string(),
        hulls: read_hulls(&decoded_dir)?,
        components: read_components(&decoded_dir)?,
        ship_tier_modifiers: read_ship_tier_modifiers(&decoded_dir)?,
        modifier_effects: read_modifier_effects(&decoded_dir)?,
    };

    std::fs::write(out_path, serde_json::to_string_pretty(&catalog)?)?;
    eprintln!(
        "combat static catalog: hulls={} components={} tier_hulls={} modifier_sources={}",
        catalog.hulls.len(),
        catalog.components.len(),
        catalog.ship_tier_modifiers.len(),
        catalog.modifier_effects.len()
    );
    Ok(())
}

fn read_json(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

fn text(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_owned)
}

fn id_key(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn number(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(0.0)
}

fn is_zero(value: &f64) -> bool {
    value.abs() < f64::EPSILON
}

fn read_hulls(decoded_dir: &Path) -> Result<BTreeMap<String, Hull>, Box<dyn std::error::Error>> {
    let data = read_json(&decoded_dir.join("HullSpecs.json"))?;
    let specs = data
        .get("hullSpecs")
        .and_then(Value::as_object)
        .ok_or("HullSpecs.json missing hullSpecs object")?;
    let mut hulls = BTreeMap::new();
    for (id, raw) in specs {
        let components = raw
            .get("componentDefaults")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(id_key)
            .filter(|id| id != "-1")
            .collect();
        hulls.insert(
            id.clone(),
            Hull {
                id: id.clone(),
                name: text(raw.get("name")),
                hull_type: text(raw.get("type")).unwrap_or_else(|| "HULLTYPE_UNKNOWN".to_string()),
                default_component_ids: components,
            },
        );
    }
    Ok(hulls)
}

fn read_components(decoded_dir: &Path) -> Result<BTreeMap<String, Component>, Box<dyn std::error::Error>> {
    let data = read_json(&decoded_dir.join("ComponentSpecs.json"))?;
    let specs = data
        .get("componentSpecs")
        .and_then(Value::as_object)
        .ok_or("ComponentSpecs.json missing componentSpecs object")?;
    let mut components = BTreeMap::new();
    for (id, raw) in specs {
        let armor = raw.get("armorSpec");
        let shield = raw.get("shieldSpec");
        let impulse = raw.get("impulseSpec");
        let weapon_spec = raw.get("weaponSpec").and_then(|spec| spec.get("attack"));
        let weapon = weapon_spec.map(|attack| Weapon {
            minimum_damage: number(attack.get("minimumDamage")),
            maximum_damage: number(attack.get("maximumDamage")),
            shots: number(attack.get("shots")),
            warm_up: number(attack.get("warmUp")).round().max(0.0) as u32,
            cooldown: number(attack.get("coolDown")).round().max(0.0) as u32,
            accuracy: number(attack.get("accuracy")),
            penetration: number(attack.get("penetration")),
            modulation: number(attack.get("modulation")),
            crit_chance: number(attack.get("critChance")),
            crit_modifier: number(attack.get("critModifier")),
        });
        let component_type = if armor.is_some() {
            "COMPONENTTYPE_ARMOR"
        } else if shield.is_some() {
            "COMPONENTTYPE_SHIELD"
        } else if impulse.is_some() {
            "COMPONENTTYPE_IMPULSE"
        } else if weapon.is_some() {
            "COMPONENTTYPE_WEAPON"
        } else {
            "COMPONENTTYPE_UNKNOWN"
        };
        components.insert(
            id.clone(),
            Component {
                id: id.clone(),
                name: text(raw.get("name")),
                component_type: component_type.to_string(),
                hull_hp: number(armor.and_then(|value| value.get("hp"))),
                shield_hp: number(shield.and_then(|value| value.get("hp"))),
                armor_plating: number(armor.and_then(|value| value.get("plating"))),
                shield_absorption: number(shield.and_then(|value| value.get("absorption"))),
                shield_mitigation: number(shield.and_then(|value| value.get("mitigation"))),
                dodge: number(impulse.and_then(|value| value.get("dodge"))),
                weapon,
            },
        );
    }
    Ok(components)
}

fn read_ship_tier_modifiers(
    decoded_dir: &Path,
) -> Result<BTreeMap<String, BTreeMap<String, Stats>>, Box<dyn std::error::Error>> {
    let path = decoded_dir.join("ShipTierSpecs.json");
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let data = read_json(&path)?;
    let Some(specs) = data.get("shipTierSpecs").and_then(Value::as_object) else {
        return Ok(BTreeMap::new());
    };
    let mut by_hull = BTreeMap::new();
    for (id, spec) in specs {
        let hull_id = spec.get("hullId").and_then(id_key).unwrap_or_else(|| id.clone());
        let mut tiers = BTreeMap::new();
        if let Some(raw_tiers) = spec.get("tierStatModifiers").and_then(Value::as_object) {
            for (tier, raw) in raw_tiers {
                let mut stats = Stats::default();
                if let Some(modifiers) = raw.get("statModifiers").and_then(Value::as_object) {
                    for (code, value) in modifiers {
                        match code.as_str() {
                            "60" => stats.shield_hp += number(Some(value)),
                            "61" => stats.hull_hp += number(Some(value)),
                            "11" => stats.dodge += number(Some(value)),
                            "-3" | "12" => stats.armor_plating += number(Some(value)),
                            "-2" | "13" => stats.shield_absorption += number(Some(value)),
                            "6" => stats.accuracy += number(Some(value)),
                            "7" => stats.armor_piercing += number(Some(value)),
                            "8" => stats.shield_piercing += number(Some(value)),
                            "9" => stats.crit_chance += number(Some(value)),
                            "10" => stats.crit_modifier += number(Some(value)),
                            _ => {}
                        }
                    }
                }
                tiers.insert(tier.clone(), stats);
            }
        }
        by_hull.insert(hull_id, tiers);
    }
    Ok(by_hull)
}

fn read_modifier_effects(
    decoded_dir: &Path,
) -> Result<BTreeMap<String, Vec<Effect>>, Box<dyn std::error::Error>> {
    let mut effects = BTreeMap::new();
    read_effect_object(decoded_dir, "ResearchSpecs.json", "researchEffects", &mut effects)?;
    read_effect_object(decoded_dir, "StarbaseBuffs.json", "starbaseBuffsSpecs", &mut effects)?;
    read_effect_object(decoded_dir, "ForbiddenTechBuffs.json", "forbiddenTechBuffsSpecs", &mut effects)?;
    read_effect_object(decoded_dir, "ShipBonusBuffSpecs.json", "shipBonusSpecs", &mut effects)?;
    read_effect_object(decoded_dir, "ShipLevelUpBonusBuffsSpecs.json", "shipLevelUpBonusBuffSpecs", &mut effects)?;
    Ok(effects)
}

fn read_effect_object(
    decoded_dir: &Path,
    file_name: &str,
    key: &str,
    effects: &mut BTreeMap<String, Vec<Effect>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = decoded_dir.join(file_name);
    if !path.exists() {
        return Ok(());
    }
    let data = read_json(&path)?;
    let Some(object) = data.get(key).and_then(Value::as_object) else {
        return Ok(());
    };
    for (source_id, raw) in object {
        let Some(modifier_code) = text(raw.get("modifierCode")) else {
            continue;
        };
        let values = raw
            .get("rankedBuffValues")
            .or_else(|| raw.get("rankedValues"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .collect::<Vec<_>>();
        if values.is_empty() {
            continue;
        }
        effects.entry(source_id.clone()).or_default().push(Effect {
            source_id: source_id.clone(),
            modifier_code,
            op: text(raw.get("op")).unwrap_or_else(|| "BUFFOPERATION_UNKNOWN".to_string()),
            values,
        });
    }
    Ok(())
}
```

- [ ] **Step 6: Verify the generator compiles**

Run:

```bash
cargo check --bin build_combat_static_catalog
```

Expected: PASS.

- [ ] **Step 7: Commit**

Run:

```bash
git add src/bin/build_combat_static_catalog.rs src/core/combat_static_catalog.rs src/core/mod.rs tests/combat_static_catalog_tests.rs
git commit -m "feat: add combat static catalog"
```

Expected: commit succeeds.

---

### Task 2: Pure Combat Formula Mechanics

**Files:**
- Create: `src/core/combat_model.rs`
- Modify: `src/core/mod.rs`
- Test: `tests/combat_model_tests.rs`

- [ ] **Step 1: Write failing formula tests**

Create `tests/combat_model_tests.rs`:

```rust
use stfc_crew_optimizer_rust::core::combat_model::{
    apply_shield_allocation, combat_triangle_mitigation, mitigation_component,
    weapon_expected_raw_damage, HullWeights,
};
use stfc_crew_optimizer_rust::core::combat_static_catalog::{CombatStaticWeapon, HullType};

#[test]
fn mitigation_component_matches_current_python_curve() {
    assert!((mitigation_component(1100.0, 1000.0) - 0.5).abs() < 1e-12);
    assert!((mitigation_component(0.0, 1000.0) - (1.0 / (1.0 + 4.0_f64.powf(1.1)))).abs() < 1e-12);
    assert_eq!(mitigation_component(1000.0, 0.0), 0.0);
}

#[test]
fn combat_triangle_uses_hull_weighted_product() {
    let mitigation = combat_triangle_mitigation(
        1100.0,
        1100.0,
        1100.0,
        1000.0,
        1000.0,
        1000.0,
        HullType::Battleship,
    );

    let expected = 1.0 - (1.0 - 0.55 * 0.5) * (1.0 - 0.2 * 0.5) * (1.0 - 0.2 * 0.5);
    assert!((mitigation - expected).abs() < 1e-12);
}

#[test]
fn hull_weights_match_python_model() {
    assert_eq!(HullWeights::for_hull(HullType::Armada), HullWeights { armor: 0.3, shield: 0.3, dodge: 0.3 });
    assert_eq!(HullWeights::for_hull(HullType::Battleship), HullWeights { armor: 0.55, shield: 0.2, dodge: 0.2 });
    assert_eq!(HullWeights::for_hull(HullType::Explorer), HullWeights { armor: 0.2, shield: 0.55, dodge: 0.2 });
    assert_eq!(HullWeights::for_hull(HullType::Interceptor), HullWeights { armor: 0.2, shield: 0.2, dodge: 0.55 });
    assert_eq!(HullWeights::for_hull(HullType::Destroyer), HullWeights { armor: 0.2, shield: 0.2, dodge: 0.55 });
    assert_eq!(HullWeights::for_hull(HullType::Survey), HullWeights { armor: 0.3, shield: 0.3, dodge: 0.3 });
}

#[test]
fn weapon_raw_damage_uses_midpoint_effective_shots_and_expected_crit() {
    let weapon = CombatStaticWeapon {
        minimum_damage: 100.0,
        maximum_damage: 300.0,
        shots: 2.0,
        warm_up: 1,
        cooldown: 1,
        accuracy: 0.0,
        penetration: 0.0,
        modulation: 0.0,
        crit_chance: 0.25,
        crit_modifier: 2.0,
    };

    assert_eq!(weapon_expected_raw_damage(&weapon, 1.0, 1.0), 250);
}

#[test]
fn shield_allocation_matches_current_damage_stage_order() {
    let allocation = apply_shield_allocation(1000, 0.8, 600);

    assert_eq!(allocation.shield, 600);
    assert_eq!(allocation.hull, 400);
    assert_eq!(allocation.remaining_shield, 0);

    let allocation = apply_shield_allocation(1000, 0.8, 2000);

    assert_eq!(allocation.shield, 800);
    assert_eq!(allocation.hull, 200);
    assert_eq!(allocation.remaining_shield, 1200);
}
```

- [ ] **Step 2: Run the test and verify it fails**

Run:

```bash
cargo test --test combat_model_tests
```

Expected: FAIL because `core::combat_model` is not defined.

- [ ] **Step 3: Implement pure mechanics**

Create `src/core/combat_model.rs`:

```rust
use crate::core::combat_static_catalog::{CombatStaticWeapon, HullType};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HullWeights {
    pub armor: f64,
    pub shield: f64,
    pub dodge: f64,
}

impl HullWeights {
    pub fn for_hull(hull_type: HullType) -> Self {
        match hull_type {
            HullType::Armada => Self { armor: 0.3, shield: 0.3, dodge: 0.3 },
            HullType::Battleship => Self { armor: 0.55, shield: 0.2, dodge: 0.2 },
            HullType::Explorer => Self { armor: 0.2, shield: 0.55, dodge: 0.2 },
            HullType::Interceptor | HullType::Destroyer => Self { armor: 0.2, shield: 0.2, dodge: 0.55 },
            HullType::Survey | HullType::Unknown => Self { armor: 0.3, shield: 0.3, dodge: 0.3 },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldAllocation {
    pub shield: i64,
    pub hull: i64,
    pub remaining_shield: i64,
}

pub fn mitigation_component(defense_value: f64, piercing_value: f64) -> f64 {
    let piercing = piercing_value.max(0.0);
    if piercing == 0.0 {
        return 0.0;
    }
    1.0 / (1.0 + 4.0_f64.powf(1.1 - defense_value / piercing))
}

pub fn combat_triangle_mitigation(
    armor: f64,
    shield: f64,
    dodge: f64,
    armor_piercing: f64,
    shield_piercing: f64,
    accuracy: f64,
    defender_hull_type: HullType,
) -> f64 {
    let weights = HullWeights::for_hull(defender_hull_type);
    let armor_component = mitigation_component(armor, armor_piercing);
    let shield_component = mitigation_component(shield, shield_piercing);
    let dodge_component = mitigation_component(dodge, accuracy);
    let unmitigated = (1.0 - weights.armor * armor_component)
        * (1.0 - weights.shield * shield_component)
        * (1.0 - weights.dodge * dodge_component);
    (1.0 - unmitigated).clamp(0.0, 0.95)
}

pub fn weapon_expected_raw_damage(
    weapon: &CombatStaticWeapon,
    damage_multiplier: f64,
    shot_count_modifier: f64,
) -> i64 {
    let shots = weapon.shots.round().max(0.0) as i64;
    if shots == 0 {
        return 0;
    }
    let effective_shots = (shots + shot_count_modifier.round() as i64).max(0);
    let base_midpoint = (weapon.minimum_damage + weapon.maximum_damage) / 2.0;
    let damage_per_shot = base_midpoint / shots as f64;
    let crit_multiplier = 1.0 + weapon.crit_chance.max(0.0) * (weapon.crit_modifier.max(0.0) - 1.0).max(0.0);
    (damage_per_shot * effective_shots as f64 * crit_multiplier * damage_multiplier.max(0.0)).round() as i64
}

pub fn apply_shield_allocation(
    total_unmitigated_damage: i64,
    shield_mitigation: f64,
    shield_before: i64,
) -> ShieldAllocation {
    let total = total_unmitigated_damage.max(0);
    let shield_available = shield_before.max(0);
    let shield = ((total as f64) * shield_mitigation.clamp(0.0, 1.0)).floor() as i64;
    let shield = shield.min(shield_available);
    let hull = (total - shield).max(0);
    ShieldAllocation {
        shield,
        hull,
        remaining_shield: (shield_available - shield).max(0),
    }
}
```

Modify `src/core/mod.rs` to add:

```rust
pub mod combat_model;
```

- [ ] **Step 4: Run the test and verify it passes**

Run:

```bash
cargo test --test combat_model_tests
```

Expected: PASS.

- [ ] **Step 5: Commit**

Run:

```bash
git add src/core/combat_model.rs src/core/mod.rs tests/combat_model_tests.rs
git commit -m "feat: add combat projection mechanics"
```

Expected: commit succeeds.

---

### Task 3: Live Snapshot Projection Inputs

**Files:**
- Create: `src/core/projection_input.rs`
- Modify: `src/core/mod.rs`
- Test: `tests/projection_input_tests.rs`

- [ ] **Step 1: Write failing projection input tests**

Create `tests/projection_input_tests.rs`:

```rust
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::projection_input::{build_projection_sources, ProjectionGap};
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn builds_player_ship_profiles_from_live_ship_rows_and_static_catalog() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    let batch = parse_sync_body(
        br#"[{"type":"ship","psid":100,"hull_id":"hull-1","tier":2,"level":10,"components":["armor-1","shield-1","engine-1","weapon-1"]}]"#,
    )
    .expect("batch");

    snapshot.apply_batch(&batch, None);

    let sources = build_projection_sources(&snapshot, &catalog);

    assert!(sources.gaps.is_empty());
    assert_eq!(sources.player_ships.len(), 1);
    assert_eq!(sources.player_ships[0].player_ship_id, "100");
    assert_eq!(sources.player_ships[0].static_ship.base.hull_hp, 1100.0);
}

#[test]
fn records_gap_for_ship_with_missing_static_hull() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(br#"[{"type":"ship","psid":100,"hull_id":"missing","tier":1,"level":1,"components":[]}]"#).unwrap(),
        None,
    );

    let sources = build_projection_sources(&snapshot, &catalog);

    assert_eq!(sources.player_ships.len(), 0);
    assert_eq!(
        sources.gaps,
        vec![ProjectionGap {
            code: "missing_static_hull".to_string(),
            subject: "100".to_string(),
            detail: "missing static hull missing".to_string(),
        }]
    );
}

#[test]
fn snapshot_row_components_accept_numbers_and_strings() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[{"type":"ship","psid":100,"hull_id":"hull-1","tier":2,"level":10,"components":[1,"shield-1","engine-1","weapon-1"]}]"#,
        )
        .unwrap(),
        None,
    );

    let sources = build_projection_sources(&snapshot, &catalog);

    assert_eq!(sources.gaps.len(), 0);
    assert_eq!(sources.player_ships[0].component_ids[0], "1");
}

const FIXTURE_CATALOG: &str = include_str!("fixtures/combat_static_catalog_fixture.json");
```

Create `tests/fixtures/combat_static_catalog_fixture.json` by copying the JSON fixture from Task 1 and adding an alias component `"1"` equivalent to `"armor-1"`:

```json
{
  "build_label": "combat-fixture",
  "hulls": {
    "hull-1": {
      "id": "hull-1",
      "name": "Test Battleship",
      "hull_type": "HULLTYPE_BATTLESHIP",
      "default_component_ids": ["armor-1", "shield-1", "engine-1", "weapon-1"]
    }
  },
  "components": {
    "1": {"id": "1", "name": "Armor Alias", "component_type": "COMPONENTTYPE_ARMOR", "hull_hp": 1000.0, "armor_plating": 200.0},
    "armor-1": {"id": "armor-1", "name": "Armor", "component_type": "COMPONENTTYPE_ARMOR", "hull_hp": 1000.0, "armor_plating": 200.0},
    "shield-1": {"id": "shield-1", "name": "Shield", "component_type": "COMPONENTTYPE_SHIELD", "shield_hp": 500.0, "shield_absorption": 120.0, "shield_mitigation": 0.8},
    "engine-1": {"id": "engine-1", "name": "Engine", "component_type": "COMPONENTTYPE_IMPULSE", "dodge": 70.0},
    "weapon-1": {"id": "weapon-1", "name": "Weapon", "component_type": "COMPONENTTYPE_WEAPON", "weapon": {"minimum_damage": 100.0, "maximum_damage": 300.0, "shots": 2.0, "warm_up": 1, "cooldown": 2, "accuracy": 90.0, "penetration": 80.0, "modulation": 60.0, "crit_chance": 0.1, "crit_modifier": 1.5}}
  },
  "ship_tier_modifiers": {
    "hull-1": {
      "2": {"hull_hp": 100.0, "armor_plating": 10.0}
    }
  },
  "modifier_effects": {}
}
```

- [ ] **Step 2: Run the test and verify it fails**

Run:

```bash
cargo test --test projection_input_tests
```

Expected: FAIL because `core::projection_input` is not defined.

- [ ] **Step 3: Implement projection input translation**

Create `src/core/projection_input.rs`:

```rust
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::combat_static_catalog::{CombatStaticCatalog, CombatStaticShip};
use crate::core::raw_snapshot::RawSnapshot;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectionGap {
    pub code: String,
    pub subject: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectionSources {
    pub player_ships: Vec<PlayerShipProfile>,
    pub gaps: Vec<ProjectionGap>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerShipProfile {
    pub player_ship_id: String,
    pub hull_id: String,
    pub tier: i64,
    pub level: i64,
    pub component_ids: Vec<String>,
    pub static_ship: CombatStaticShip,
}

pub fn build_projection_sources(
    snapshot: &RawSnapshot,
    catalog: &CombatStaticCatalog,
) -> ProjectionSources {
    let mut player_ships = Vec::new();
    let mut gaps = Vec::new();

    for row in snapshot.rows("ship") {
        let Some(player_ship_id) = string_field(row, "psid") else {
            gaps.push(gap("missing_player_ship_id", "ship", "ship row missing psid"));
            continue;
        };
        let Some(hull_id) = string_field(row, "hull_id") else {
            gaps.push(gap("missing_hull_id", &player_ship_id, "ship row missing hull_id"));
            continue;
        };
        let tier = integer_field(row, "tier").unwrap_or(1);
        let level = integer_field(row, "level").unwrap_or(1);
        let component_ids = row
            .get("components")
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(value_to_string).collect::<Vec<_>>())
            .unwrap_or_default();

        match catalog.static_ship(&hull_id, &component_ids, tier, level) {
            Ok(static_ship) => player_ships.push(PlayerShipProfile {
                player_ship_id,
                hull_id,
                tier,
                level,
                component_ids,
                static_ship,
            }),
            Err(error) => gaps.push(gap("missing_static_hull", &player_ship_id, &error.to_string())),
        }
    }

    ProjectionSources { player_ships, gaps }
}

fn gap(code: &str, subject: &str, detail: &str) -> ProjectionGap {
    ProjectionGap {
        code: code.to_string(),
        subject: subject.to_string(),
        detail: detail.to_string(),
    }
}

fn string_field(row: &Value, key: &str) -> Option<String> {
    row.get(key).and_then(value_to_string)
}

fn integer_field(row: &Value, key: &str) -> Option<i64> {
    match row.get(key)? {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn value_to_string(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}
```

Modify `src/core/mod.rs` to add:

```rust
pub mod projection_input;
```

- [ ] **Step 4: Run the test and verify it passes**

Run:

```bash
cargo test --test projection_input_tests
```

Expected: PASS.

- [ ] **Step 5: Commit**

Run:

```bash
git add src/core/projection_input.rs src/core/mod.rs tests/projection_input_tests.rs tests/fixtures/combat_static_catalog_fixture.json
git commit -m "feat: build projection inputs from live sync"
```

Expected: commit succeeds.

---

### Task 4: Supported Live Modifier Aggregation

**Files:**
- Create: `src/core/combat_modifiers.rs`
- Modify: `src/core/mod.rs`
- Test: `tests/combat_modifiers_tests.rs`

- [ ] **Step 1: Write failing modifier aggregation tests**

Create `tests/combat_modifiers_tests.rs`:

```rust
use stfc_crew_optimizer_rust::core::combat_modifiers::{aggregate_supported_modifiers, ModifierTotals};
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn aggregates_supported_research_module_buff_and_forbidden_tech_modifiers() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[
              {"type":"research","rid":"research-1","level":2},
              {"type":"module","bid":"module-1","level":1},
              {"type":"buff","bid":"buff-1","level":1},
              {"type":"ft","fid":"ft-1","tier":1,"level":1}
            ]"#,
        )
        .unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert!(result.gaps.is_empty());
    assert_eq!(result.totals, ModifierTotals {
        all_damage: 0.25,
        shot_count: 1.0,
        accuracy: 0.10,
        armor_piercing: 0.20,
        shield_piercing: 0.0,
        dodge: 0.0,
        armor: 0.0,
        shield: 0.0,
        all_piercing: 0.0,
        all_defense: 0.0,
        shield_mitigation: 0.0,
    });
}

#[test]
fn records_gap_for_unsupported_modifier_code() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(br#"[{"type":"research","rid":"research-unsupported","level":1}]"#).unwrap(),
        None,
    );

    let result = aggregate_supported_modifiers(&snapshot, &catalog);

    assert_eq!(result.gaps[0].code, "unsupported_modifier_code");
    assert_eq!(result.gaps[0].subject, "999999");
}

const FIXTURE_CATALOG: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {},
  "components": {},
  "ship_tier_modifiers": {},
  "modifier_effects": {
    "research-1": [{"source_id":"research-1","modifier_code":"2","op":"BUFFOPERATION_MULTIPLYADD","values":[0.1,0.25]}],
    "module-1": [{"source_id":"module-1","modifier_code":"3","op":"BUFFOPERATION_ADD","values":[1.0]}],
    "buff-1": [{"source_id":"buff-1","modifier_code":"6","op":"BUFFOPERATION_MULTIPLYADD","values":[0.10]}],
    "ft-1": [{"source_id":"ft-1","modifier_code":"7","op":"BUFFOPERATION_MULTIPLYADD","values":[0.20]}],
    "research-unsupported": [{"source_id":"research-unsupported","modifier_code":"999999","op":"BUFFOPERATION_ADD","values":[1.0]}]
  }
}"#;
```

- [ ] **Step 2: Run the test and verify it fails**

Run:

```bash
cargo test --test combat_modifiers_tests
```

Expected: FAIL because `core::combat_modifiers` is not defined.

- [ ] **Step 3: Implement supported modifier aggregation**

Create `src/core/combat_modifiers.rs`:

```rust
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::core::combat_static_catalog::{CombatModifierEffect, CombatStaticCatalog};
use crate::core::projection_input::ProjectionGap;
use crate::core::raw_snapshot::RawSnapshot;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ModifierTotals {
    pub all_damage: f64,
    pub shot_count: f64,
    pub accuracy: f64,
    pub armor_piercing: f64,
    pub shield_piercing: f64,
    pub dodge: f64,
    pub armor: f64,
    pub shield: f64,
    pub all_piercing: f64,
    pub all_defense: f64,
    pub shield_mitigation: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModifierAggregation {
    pub totals: ModifierTotals,
    pub gaps: Vec<ProjectionGap>,
}

pub fn aggregate_supported_modifiers(
    snapshot: &RawSnapshot,
    catalog: &CombatStaticCatalog,
) -> ModifierAggregation {
    let mut totals = ModifierTotals::default();
    let mut gaps = Vec::new();

    for (row_type, id_field, level_field) in [
        ("research", "rid", "level"),
        ("module", "bid", "level"),
        ("buff", "bid", "level"),
        ("ft", "fid", "tier"),
    ] {
        for row in snapshot.rows(row_type) {
            let Some(source_id) = string_field(row, id_field) else {
                continue;
            };
            let level = integer_field(row, level_field).unwrap_or(1);
            let Some(effects) = catalog.modifier_effects.get(&source_id) else {
                continue;
            };
            for effect in effects {
                apply_effect(effect, level, &mut totals, &mut gaps);
            }
        }
    }

    ModifierAggregation { totals, gaps }
}

fn apply_effect(
    effect: &CombatModifierEffect,
    level: i64,
    totals: &mut ModifierTotals,
    gaps: &mut Vec<ProjectionGap>,
) {
    let Some(value) = value_at_level(&effect.values, level) else {
        gaps.push(gap("level_outside_ranked_values", &effect.source_id, &effect.modifier_code));
        return;
    };
    if !matches!(effect.op.as_str(), "BUFFOPERATION_ADD" | "BUFFOPERATION_MULTIPLYADD") {
        gaps.push(gap("unsupported_modifier_operation", &effect.source_id, &effect.op));
        return;
    }
    match effect.modifier_code.as_str() {
        "2" => totals.all_damage += value,
        "3" => totals.shot_count += value,
        "6" => totals.accuracy += value,
        "7" => totals.armor_piercing += value,
        "8" => totals.shield_piercing += value,
        "11" => totals.dodge += value,
        "12" => totals.armor += value,
        "13" => totals.shield += value,
        "73" => totals.all_defense += value,
        "74" => totals.all_piercing += value,
        "76" => totals.shield_mitigation += value,
        _ => gaps.push(gap("unsupported_modifier_code", &effect.modifier_code, &effect.source_id)),
    }
}

fn value_at_level(values: &[f64], level: i64) -> Option<f64> {
    let index = usize::try_from(level.checked_sub(1)?).ok()?;
    values.get(index).copied()
}

fn gap(code: &str, subject: &str, detail: &str) -> ProjectionGap {
    ProjectionGap {
        code: code.to_string(),
        subject: subject.to_string(),
        detail: detail.to_string(),
    }
}

fn string_field(row: &Value, key: &str) -> Option<String> {
    match row.get(key)? {
        Value::Number(number) => Some(number.to_string()),
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

fn integer_field(row: &Value, key: &str) -> Option<i64> {
    match row.get(key)? {
        Value::Number(number) => number.as_i64(),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}
```

Modify `src/core/mod.rs`:

```rust
pub mod combat_modifiers;
```

- [ ] **Step 4: Run the test and verify it passes**

Run:

```bash
cargo test --test combat_modifiers_tests
```

Expected: PASS.

- [ ] **Step 5: Commit**

Run:

```bash
git add src/core/combat_modifiers.rs src/core/mod.rs tests/combat_modifiers_tests.rs
git commit -m "feat: aggregate live combat modifiers"
```

Expected: commit succeeds.

---

### Task 5: Deterministic Forward Projection

**Files:**
- Create: `src/core/projection.rs`
- Modify: `src/core/mod.rs`
- Test: `tests/projection_tests.rs`

- [ ] **Step 1: Write failing projection tests**

Create `tests/projection_tests.rs`:

```rust
use stfc_crew_optimizer_rust::core::combat_modifiers::ModifierTotals;
use stfc_crew_optimizer_rust::core::combat_static_catalog::CombatStaticCatalog;
use stfc_crew_optimizer_rust::core::projection::{project_single_target, ProjectionRequest};
use stfc_crew_optimizer_rust::core::projection_input::build_projection_sources;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn projects_rounds_from_live_ship_and_static_target() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let mut snapshot = RawSnapshot::default();
    snapshot.apply_batch(
        &parse_sync_body(
            br#"[{"type":"ship","psid":100,"hull_id":"player-hull","tier":1,"level":1,"components":["player-armor","player-shield","player-engine","player-weapon"]}]"#,
        )
        .unwrap(),
        None,
    );
    let sources = build_projection_sources(&snapshot, &catalog);

    let report = project_single_target(ProjectionRequest {
        attacker: sources.player_ships[0].static_ship.clone(),
        defender: catalog.static_ship("hostile-hull", &[], 1, 1).expect("hostile"),
        modifiers: ModifierTotals::default(),
        max_rounds: 2,
    })
    .expect("projection");

    assert_eq!(report.rounds.len(), 2);
    assert_eq!(report.rounds[0].weapon_id, "player-weapon");
    assert!(report.rounds[0].raw_damage > 0);
    assert!(report.rounds[0].mitigation >= 0.0);
    assert!(report.defender_final.hull < report.defender_initial.hull);
}

#[test]
fn applies_damage_and_piercing_modifiers_to_projection() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE_CATALOG).expect("catalog");
    let attacker = catalog.static_ship("player-hull", &[], 1, 1).expect("attacker");
    let defender = catalog.static_ship("hostile-hull", &[], 1, 1).expect("defender");

    let baseline = project_single_target(ProjectionRequest {
        attacker: attacker.clone(),
        defender: defender.clone(),
        modifiers: ModifierTotals::default(),
        max_rounds: 1,
    })
    .expect("baseline");
    let boosted = project_single_target(ProjectionRequest {
        attacker,
        defender,
        modifiers: ModifierTotals {
            all_damage: 1.0,
            all_piercing: 1.0,
            ..ModifierTotals::default()
        },
        max_rounds: 1,
    })
    .expect("boosted");

    assert!(boosted.rounds[0].raw_damage > baseline.rounds[0].raw_damage);
    assert!(boosted.rounds[0].mitigation < baseline.rounds[0].mitigation);
}

const FIXTURE_CATALOG: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {
    "player-hull": {"id":"player-hull","name":"Player","hull_type":"HULLTYPE_BATTLESHIP","default_component_ids":["player-armor","player-shield","player-engine","player-weapon"]},
    "hostile-hull": {"id":"hostile-hull","name":"Hostile","hull_type":"HULLTYPE_EXPLORER","default_component_ids":["hostile-armor","hostile-shield","hostile-engine","hostile-weapon"]}
  },
  "components": {
    "player-armor": {"id":"player-armor","name":"Armor","component_type":"COMPONENTTYPE_ARMOR","hull_hp":1000.0,"armor_plating":100.0},
    "player-shield": {"id":"player-shield","name":"Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":500.0,"shield_absorption":100.0,"shield_mitigation":0.8},
    "player-engine": {"id":"player-engine","name":"Engine","component_type":"COMPONENTTYPE_IMPULSE","dodge":100.0},
    "player-weapon": {"id":"player-weapon","name":"Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"minimum_damage":100.0,"maximum_damage":300.0,"shots":2.0,"warm_up":1,"cooldown":1,"accuracy":100.0,"penetration":100.0,"modulation":100.0,"crit_chance":0.0,"crit_modifier":1.0}},
    "hostile-armor": {"id":"hostile-armor","name":"Armor","component_type":"COMPONENTTYPE_ARMOR","hull_hp":1000.0,"armor_plating":150.0},
    "hostile-shield": {"id":"hostile-shield","name":"Shield","component_type":"COMPONENTTYPE_SHIELD","shield_hp":500.0,"shield_absorption":150.0,"shield_mitigation":0.8},
    "hostile-engine": {"id":"hostile-engine","name":"Engine","component_type":"COMPONENTTYPE_IMPULSE","dodge":150.0},
    "hostile-weapon": {"id":"hostile-weapon","name":"Weapon","component_type":"COMPONENTTYPE_WEAPON","weapon":{"minimum_damage":10.0,"maximum_damage":20.0,"shots":1.0,"warm_up":1,"cooldown":1,"accuracy":50.0,"penetration":50.0,"modulation":50.0,"crit_chance":0.0,"crit_modifier":1.0}}
  },
  "ship_tier_modifiers": {},
  "modifier_effects": {}
}"#;
```

- [ ] **Step 2: Run the test and verify it fails**

Run:

```bash
cargo test --test projection_tests
```

Expected: FAIL because `core::projection` is not defined.

- [ ] **Step 3: Implement deterministic projection**

Create `src/core/projection.rs`:

```rust
use serde::{Deserialize, Serialize};

use crate::core::combat_model::{
    apply_shield_allocation, combat_triangle_mitigation, weapon_expected_raw_damage,
};
use crate::core::combat_modifiers::ModifierTotals;
use crate::core::combat_static_catalog::{CombatBaseStats, CombatStaticShip};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatState {
    pub hull: i64,
    pub shield: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectionRound {
    pub round: u32,
    pub weapon_id: String,
    pub raw_damage: i64,
    pub mitigation: f64,
    pub mitigated_damage: i64,
    pub shield_damage: i64,
    pub hull_damage: i64,
    pub defender_before: CombatState,
    pub defender_after: CombatState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectionReport {
    pub formula: String,
    pub attacker_hull: String,
    pub defender_hull: String,
    pub defender_initial: CombatState,
    pub defender_final: CombatState,
    pub rounds: Vec<ProjectionRound>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectionRequest {
    pub attacker: CombatStaticShip,
    pub defender: CombatStaticShip,
    pub modifiers: ModifierTotals,
    pub max_rounds: u32,
}

pub fn project_single_target(request: ProjectionRequest) -> Result<ProjectionReport, String> {
    let mut defender_state = CombatState {
        hull: request.defender.base.hull_hp.round() as i64,
        shield: request.defender.base.shield_hp.round() as i64,
    };
    let initial = defender_state;
    let mut rounds = Vec::new();
    let attacker_stats = apply_attacker_modifiers(request.attacker.base, request.modifiers);
    let defender_stats = apply_defender_modifiers(request.defender.base, request.modifiers);

    for round in 1..=request.max_rounds {
        for weapon in &request.attacker.weapons {
            if round < weapon.stats.warm_up || (round - weapon.stats.warm_up) % weapon.stats.cooldown.max(1) != 0 {
                continue;
            }
            let before = defender_state;
            let raw_damage = weapon_expected_raw_damage(
                &weapon.stats,
                1.0 + request.modifiers.all_damage,
                request.modifiers.shot_count,
            );
            let mitigation = combat_triangle_mitigation(
                defender_stats.armor_plating,
                defender_stats.shield_absorption,
                defender_stats.dodge,
                attacker_stats.armor_piercing,
                attacker_stats.shield_piercing,
                attacker_stats.accuracy,
                request.defender.hull.hull_type,
            );
            let mitigated_damage = ((raw_damage as f64) * (1.0 - mitigation)).round() as i64;
            let allocation = apply_shield_allocation(
                mitigated_damage,
                (request.defender.base.shield_mitigation + request.modifiers.shield_mitigation).clamp(0.0, 1.0),
                defender_state.shield,
            );
            defender_state = CombatState {
                shield: allocation.remaining_shield,
                hull: (defender_state.hull - allocation.hull).max(0),
            };
            rounds.push(ProjectionRound {
                round,
                weapon_id: weapon.id.clone(),
                raw_damage,
                mitigation,
                mitigated_damage,
                shield_damage: allocation.shield,
                hull_damage: allocation.hull,
                defender_before: before,
                defender_after: defender_state,
            });
            if defender_state.hull == 0 {
                break;
            }
        }
        if defender_state.hull == 0 {
            break;
        }
    }

    Ok(ProjectionReport {
        formula: "static_baseline_live_profile_combat_triangle_v1".to_string(),
        attacker_hull: request.attacker.hull.id,
        defender_hull: request.defender.hull.id,
        defender_initial: initial,
        defender_final: defender_state,
        rounds,
    })
}

fn apply_attacker_modifiers(mut stats: CombatBaseStats, modifiers: ModifierTotals) -> CombatBaseStats {
    stats.accuracy *= 1.0 + modifiers.accuracy + modifiers.all_piercing;
    stats.armor_piercing *= 1.0 + modifiers.armor_piercing + modifiers.all_piercing;
    stats.shield_piercing *= 1.0 + modifiers.shield_piercing + modifiers.all_piercing;
    stats
}

fn apply_defender_modifiers(mut stats: CombatBaseStats, modifiers: ModifierTotals) -> CombatBaseStats {
    stats.dodge *= 1.0 + modifiers.dodge + modifiers.all_defense;
    stats.armor_plating *= 1.0 + modifiers.armor + modifiers.all_defense;
    stats.shield_absorption *= 1.0 + modifiers.shield + modifiers.all_defense;
    stats
}
```

Modify `src/core/mod.rs`:

```rust
pub mod projection;
```

- [ ] **Step 4: Run the test and verify it passes**

Run:

```bash
cargo test --test projection_tests
```

Expected: PASS.

- [ ] **Step 5: Commit**

Run:

```bash
git add src/core/projection.rs src/core/mod.rs tests/projection_tests.rs
git commit -m "feat: project live sync combat rounds"
```

Expected: commit succeeds.

---

### Task 6: Dashboard Readiness And Projection Output

**Files:**
- Modify: `src/core/app_state.rs`
- Modify: `src/views/dashboard.rs`
- Test: `tests/app_state_tests.rs`

- [ ] **Step 1: Write failing app-state test**

Append to `tests/app_state_tests.rs`:

```rust
#[test]
fn dashboard_reports_projection_readiness_from_loaded_state() {
    let dir = tempfile::tempdir().expect("tempdir");
    let app = AppHandle::load(
        dir.path().join("snapshot.json"),
        empty_catalog(),
        "http://127.0.0.1:0/sync".to_string(),
    );

    let model = app.dashboard();

    assert_eq!(model.combat_ready_ship_count, 0);
    assert_eq!(model.combat_gap_count, 0);
}
```

- [ ] **Step 2: Run the test and verify it fails**

Run:

```bash
cargo test --test app_state_tests
```

Expected: FAIL because `DashboardModel` does not include combat readiness fields.

- [ ] **Step 3: Add readiness fields to dashboard model**

Modify `src/core/app_state.rs`:

```rust
use crate::core::combat_static_catalog::CombatStaticCatalog;
use crate::core::projection_input::build_projection_sources;
```

Add fields to `DashboardModel`:

```rust
pub combat_ready_ship_count: usize,
pub combat_gap_count: usize,
pub combat_gaps: Vec<String>,
```

In `AppHandle::dashboard()`, create a temporary combat catalog load once a real embedded catalog exists. For this task, keep the implementation isolated with a helper:

```rust
let combat_readiness = self
    .combat_catalog()
    .map(|catalog| build_projection_sources(&guard.snapshot, &catalog))
    .ok();
let combat_ready_ship_count = combat_readiness
    .as_ref()
    .map(|readiness| readiness.player_ships.len())
    .unwrap_or(0);
let combat_gaps = combat_readiness
    .map(|readiness| {
        readiness
            .gaps
            .into_iter()
            .map(|gap| format!("{}: {} ({})", gap.code, gap.subject, gap.detail))
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
```

Add the fields to the returned `DashboardModel`:

```rust
combat_ready_ship_count,
combat_gap_count: combat_gaps.len(),
combat_gaps,
```

Add this helper to `impl AppHandle`:

```rust
fn combat_catalog(&self) -> Option<CombatStaticCatalog> {
    None
}
```

This helper intentionally returns `None` until Task 7 wires the real embedded combat catalog. It lets the UI fields exist without inventing fake runtime data.

- [ ] **Step 4: Update dashboard UI**

Modify `src/views/dashboard.rs` to add one compact combat readiness section near the existing metadata tiles:

```rust
section {
    class: "panel",
    h2 { "Combat Projection" }
    div { class: "stat-grid",
        MetadataTile { label: "Ready Ships".to_string(), value: model().combat_ready_ship_count.to_string() }
        MetadataTile { label: "Readiness Gaps".to_string(), value: model().combat_gap_count.to_string() }
    }
    if !model().combat_gaps.is_empty() {
        ul {
            class: "detail-list",
            for gap in model().combat_gaps.iter() {
                li { "{gap}" }
            }
        }
    }
}
```

- [ ] **Step 5: Run the test and verify it passes**

Run:

```bash
cargo test --test app_state_tests
```

Expected: PASS.

- [ ] **Step 6: Commit**

Run:

```bash
git add src/core/app_state.rs src/views/dashboard.rs tests/app_state_tests.rs
git commit -m "feat: show combat projection readiness"
```

Expected: commit succeeds.

---

### Task 7: Embedded Combat Static Catalog Wiring

**Files:**
- Modify: `src/core/combat_static_catalog.rs`
- Modify: `src/core/app_state.rs`
- Add: `src/static_catalog/combat.compact.json`
- Test: `tests/combat_static_catalog_tests.rs`

- [ ] **Step 1: Write failing embedded catalog test**

Append to `tests/combat_static_catalog_tests.rs`:

```rust
#[test]
fn loads_embedded_combat_catalog() {
    let catalog = CombatStaticCatalog::embedded().expect("embedded combat catalog parses");

    assert!(!catalog.build_label.is_empty());
    assert!(!catalog.hulls.is_empty());
    assert!(!catalog.components.is_empty());
}
```

- [ ] **Step 2: Run the test and verify it fails**

Run:

```bash
cargo test --test combat_static_catalog_tests loads_embedded_combat_catalog
```

Expected: FAIL because `CombatStaticCatalog::embedded` is not defined.

- [ ] **Step 3: Add embedded loader**

Modify `src/core/combat_static_catalog.rs`:

```rust
const EMBEDDED_COMBAT_CATALOG: &str = include_str!("../static_catalog/combat.compact.json");
```

Add to `impl CombatStaticCatalog`:

```rust
pub fn embedded() -> Result<Self, CombatStaticCatalogError> {
    Self::from_json(EMBEDDED_COMBAT_CATALOG)
}
```

- [ ] **Step 4: Generate the embedded catalog**

Run this from the Rust project root:

```bash
cargo run --bin build_combat_static_catalog -- \
  /Users/ebendler/projects/stfc-mod/reports/combat-model/decoded-static \
  src/static_catalog/combat.compact.json
```

Expected: command exits `0` and prints nonzero hull/component counts.

- [ ] **Step 5: Wire app state to the embedded catalog**

Modify `src/core/app_state.rs` helper from Task 6:

```rust
fn combat_catalog(&self) -> Option<CombatStaticCatalog> {
    CombatStaticCatalog::embedded().ok()
}
```

- [ ] **Step 6: Run focused tests**

Run:

```bash
cargo test --test combat_static_catalog_tests --test app_state_tests
```

Expected: PASS.

- [ ] **Step 7: Commit**

Run:

```bash
git add src/core/combat_static_catalog.rs src/core/app_state.rs src/static_catalog/combat.compact.json tests/combat_static_catalog_tests.rs
git commit -m "feat: embed combat static catalog"
```

Expected: commit succeeds.

---

### Task 8: Full Verification

**Files:**
- All changed files

- [ ] **Step 1: Run the Rust test suite**

Run:

```bash
cargo test
```

Expected: PASS.

- [ ] **Step 2: Check formatting**

Run:

```bash
cargo fmt --check
```

Expected: PASS with no diff.

- [ ] **Step 3: Run clippy**

Run:

```bash
cargo clippy --all-targets -- -D warnings
```

Expected: PASS.

- [ ] **Step 4: Check whitespace**

Run:

```bash
git diff --check
```

Expected: PASS with no output.

- [ ] **Step 5: Run a desktop smoke command**

Run:

```bash
dx serve --platform desktop
```

Expected: the app starts and the dashboard includes the Combat Projection readiness section. Stop the dev server after confirming startup.

- [ ] **Step 6: Final status**

Run:

```bash
git status --short --branch
```

Expected: branch shows only intentional committed work or no changes.
