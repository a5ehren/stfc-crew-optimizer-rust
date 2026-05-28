use stfc_crew_optimizer_rust::core::combat_static_catalog::{CombatStaticCatalog, HullType};

#[test]
fn resolves_static_ship_from_synced_hull_components_tier_and_level() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let ship = catalog
        .static_ship(
            "hull-1",
            &[
                "armor-1".to_string(),
                "shield-1".to_string(),
                "engine-1".to_string(),
                "weapon-1".to_string(),
            ],
            2,
            10,
        )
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
