use std::collections::{BTreeMap, BTreeSet};

use stfc_crew_optimizer_rust::core::static_catalog::{CatalogEffect, StaticCatalog};

#[test]
fn loads_embedded_catalog() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    assert!(!catalog.build_label.is_empty());
    assert!(!catalog.research.is_empty());
    assert!(!catalog.modules.is_empty());
    assert!(!catalog.forbidden_tech.is_empty());
    assert!(!catalog.buffs_by_id.is_empty());
    assert!(!catalog.game_data_version.is_empty());
    assert!(!catalog.targets.is_empty());
    assert!(!catalog.ships.is_empty());
    assert!(!catalog.officers.is_empty());
    assert!(catalog
        .targets
        .iter()
        .any(|target| target.loca_id.as_deref() == Some("823")));
    assert!(catalog
        .targets
        .iter()
        .any(|target| target.loca_id.as_deref() == Some("45031")));
    assert!(catalog
        .ships
        .iter()
        .any(|ship| ship.loca_id.as_deref() == Some("68")));
    assert!(catalog
        .officers
        .iter()
        .any(|officer| officer.loca_id.as_deref() == Some("54002")));

    let buff_id = catalog.buffs_by_id.keys().next().expect("buff IDs exist");
    assert!(!catalog.buff_effects(buff_id).is_empty());

    let forbidden_tech_id = catalog
        .forbidden_tech
        .keys()
        .next()
        .expect("forbidden tech IDs exist");
    let max_tier = catalog.forbidden_tech[forbidden_tech_id]
        .keys()
        .filter_map(|tier| tier.parse::<i64>().ok())
        .max()
        .expect("forbidden tech tiers exist");
    assert!(!catalog
        .forbidden_tech_effects(forbidden_tech_id, max_tier)
        .is_empty());
}

#[test]
fn embedded_catalog_includes_hostile_loot_officer_bonuses() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let rachel = catalog
        .officer_by_id("1409510538")
        .expect("S 31 Rachel Garrett is in the embedded officer catalog");

    assert_eq!(rachel.display_name, "Rachel Garrett");
    assert!(rachel.loot_bonus > 0.0);
}

#[test]
fn embedded_catalog_uses_english_server_ship_names_for_hostiles() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let xindi_aquatic = catalog
        .targets
        .iter()
        .find(|target| target.id == "target-hull-1764707521")
        .expect("level 40 Xindi-Aquatic hostile target exists");
    let enhanced_xindi_aquatic = catalog
        .targets
        .iter()
        .find(|target| target.id == "target-hull-512530373")
        .expect("level 40 enhanced Xindi-Aquatic hostile target exists");

    assert_eq!(xindi_aquatic.loca_id.as_deref(), Some("63050"));
    assert_eq!(xindi_aquatic.family_name, "Xindi-Aquatic Cruiser");
    assert_eq!(xindi_aquatic.display_name, "Xindi-Aquatic Cruiser 40");
    assert_eq!(
        enhanced_xindi_aquatic.family_name,
        "Xindi-Aquatic Enhanced Cruiser"
    );
    assert_eq!(
        enhanced_xindi_aquatic.display_name,
        "Xindi-Aquatic Enhanced Cruiser 40"
    );
}

#[test]
fn embedded_catalog_marks_nx01_as_xindi_hostile_counter() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let nx01 = catalog
        .ships
        .iter()
        .find(|ship| ship.display_name == "ENTERPRISE NX-01")
        .expect("NX-01 ship exists");
    let xindi_aquatic = catalog
        .targets
        .iter()
        .find(|target| target.id == "target-hull-1764707521")
        .expect("level 40 Xindi-Aquatic hostile target exists");
    let xindi_armada = catalog
        .targets
        .iter()
        .find(|target| target.family_name == "Xindi Final Weapon")
        .expect("Xindi armada target exists");

    assert_eq!(nx01.id, "2289346504");
    assert_eq!(xindi_aquatic.target_class, "hostile");
    assert_eq!(
        xindi_aquatic.specialty_ship_id.as_deref(),
        Some(nx01.id.as_str())
    );
    assert!(nx01
        .specialty_target_ids
        .iter()
        .any(|target_id| target_id == &xindi_aquatic.id));
    assert_eq!(xindi_armada.target_class, "armada");
    assert!(xindi_armada.specialty_ship_id.is_none());
}

#[test]
fn embedded_catalog_mirrors_specialty_counter_links() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");
    let ship_ids = catalog
        .ships
        .iter()
        .map(|ship| ship.id.as_str())
        .collect::<BTreeSet<_>>();
    let target_ids = catalog
        .targets
        .iter()
        .map(|target| target.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut target_side_links = 0;
    let mut ship_side_links = 0;

    for target in &catalog.targets {
        if let Some(ship_id) = target.specialty_ship_id.as_deref() {
            target_side_links += 1;
            assert!(
                ship_ids.contains(ship_id),
                "{ship_id} is not a generated ship"
            );
            let ship = catalog
                .ships
                .iter()
                .find(|ship| ship.id == ship_id)
                .expect("counter ship exists");
            assert!(
                ship.specialty_target_ids
                    .iter()
                    .any(|target_id| target_id == &target.id),
                "{} is not mirrored on {}",
                target.id,
                ship.id
            );
        }
    }

    for ship in &catalog.ships {
        for target_id in &ship.specialty_target_ids {
            ship_side_links += 1;
            assert!(
                target_ids.contains(target_id.as_str()),
                "{target_id} is not a generated target"
            );
            let target = catalog
                .targets
                .iter()
                .find(|target| target.id == *target_id)
                .expect("specialty target exists");
            assert!(
                target
                    .specialty_ship_ids
                    .iter()
                    .any(|ship_id| ship_id == &ship.id),
                "{} does not list {} as a counter ship",
                target.id,
                ship.id
            );
        }
    }

    assert!(target_side_links > 0);
    assert!(ship_side_links > 0);
}

#[test]
fn embedded_catalog_fills_multi_counter_target_fields() {
    let raw: serde_json::Value =
        serde_json::from_str(include_str!("../src/static_catalog/catalog.compact.json"))
            .expect("embedded catalog json parses");
    let targets = raw["targets"].as_array().expect("targets");
    let ships = raw["ships"].as_array().expect("ships");
    let target_by_id = targets
        .iter()
        .map(|target| (target["id"].as_str().expect("target id"), target))
        .collect::<BTreeMap<_, _>>();
    let mut checked_links = 0;

    for ship in ships {
        let Some(ship_id) = ship["id"].as_str() else {
            continue;
        };
        let Some(target_ids) = ship["specialty_target_ids"].as_array() else {
            continue;
        };
        for target_id in target_ids.iter().filter_map(|target_id| target_id.as_str()) {
            checked_links += 1;
            let target = target_by_id
                .get(target_id)
                .expect("ship-side specialty target exists");
            let specialty_ship_ids = target["specialty_ship_ids"]
                .as_array()
                .expect("target has full specialty ship id list")
                .iter()
                .map(|ship_id| ship_id.as_str().expect("specialty ship id"))
                .collect::<BTreeSet<_>>();
            assert!(
                specialty_ship_ids.contains(ship_id),
                "{target_id} does not include {ship_id} in specialty_ship_ids"
            );
            assert!(
                target["specialty_ship_id"]
                    .as_str()
                    .is_some_and(|ship_id| specialty_ship_ids.contains(ship_id)),
                "{target_id} does not expose a primary specialty_ship_id"
            );
        }
    }

    assert!(checked_links > 0);
}

#[test]
fn resolves_fixture_research_effect() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let effects = catalog.research_effects("42");

    assert_eq!(
        effects,
        vec![CatalogEffect {
            source_id: "42".to_string(),
            source_name: "loca:research-42".to_string(),
            modifier_code: "64".to_string(),
            modifier_label: "Modifier 64".to_string(),
            op: "BUFFOPERATION_ADD".to_string(),
            values: vec![10.0, 20.0],
            show_percentage: false,
        }]
    );
}

#[test]
fn resolves_fixture_module_effect() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let effects = catalog.module_effects("59");

    assert_eq!(effects[0].source_name, "loca:module-59");
    assert_eq!(effects[0].modifier_code, "135");
    assert_eq!(effects[0].values[1], 110.0);
}

#[test]
fn resolves_forbidden_tech_effects_through_unlocked_tier() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let tier_1 = catalog.forbidden_tech_effects("9001", 1);
    let tier_2 = catalog.forbidden_tech_effects("9001", 2);

    assert_eq!(tier_1.len(), 1);
    assert_eq!(tier_1[0].modifier_code, "201");
    assert_eq!(
        tier_2
            .iter()
            .map(|effect| effect.modifier_code.as_str())
            .collect::<Vec<_>>(),
        vec!["201", "202"]
    );
    assert!(catalog.forbidden_tech_effects("9001", 0).is_empty());
}

#[test]
fn attaches_portrait_paths_from_manifest() {
    let catalog = StaticCatalog::from_json(PORTRAIT_FIXTURE).expect("portrait catalog parses");

    assert_eq!(
        catalog.targets[0].portrait_path.as_deref(),
        Some("/assets/hostile/5063.png")
    );
    assert_eq!(
        catalog.targets[1].portrait_path.as_deref(),
        Some("/assets/ship/1029262994.png")
    );
    assert_eq!(
        catalog.ships[0].portrait_path.as_deref(),
        Some("/assets/ship/1029262994.png")
    );
    assert_eq!(
        catalog.officers[0].portrait_path.as_deref(),
        Some("/assets/crew/107451388.png")
    );
}

#[test]
fn groups_target_search_results_by_name_with_level_options() {
    let catalog = StaticCatalog::from_json(TARGET_FAMILY_FIXTURE).expect("target catalog parses");

    let matches = catalog.search_target_families("orion");

    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].display_name, "Orion Trader");
    assert_eq!(
        matches[0]
            .levels
            .iter()
            .map(|level| (level.level, level.target_id.as_str()))
            .collect::<Vec<_>>(),
        vec![(39, "orion-trader-39"), (40, "orion-trader-40")]
    );
    assert!(catalog.search_target_families("39").is_empty());
}

const FIXTURE: &str = r#"{
  "build_label": "test-fixture",
  "research": {
    "42": [{
      "source_id": "42",
      "source_name": "loca:research-42",
      "modifier_code": "64",
      "modifier_label": "Modifier 64",
      "op": "BUFFOPERATION_ADD",
      "values": [10.0, 20.0],
      "show_percentage": false
    }]
  },
  "modules": {
    "59": [{
      "source_id": "59",
      "source_name": "loca:module-59",
      "modifier_code": "135",
      "modifier_label": "Modifier 135",
      "op": "BUFFOPERATION_ADD",
      "values": [90.0, 110.0],
      "show_percentage": false
    }]
  },
  "forbidden_tech": {
    "9001": {
      "1": [{
        "source_id": "9001",
        "source_name": "loca:forbidden-tech-9001",
        "modifier_code": "201",
        "modifier_label": "Modifier 201",
        "op": "BUFFOPERATION_ADD",
        "values": [1.0, 2.0],
        "show_percentage": false
      }],
      "2": [{
        "source_id": "9001",
        "source_name": "loca:forbidden-tech-9001",
        "modifier_code": "202",
        "modifier_label": "Modifier 202",
        "op": "BUFFOPERATION_ADD",
        "values": [3.0, 4.0],
        "show_percentage": false
      }]
    }
  },
  "buffs_by_id": {}
}"#;

const PORTRAIT_FIXTURE: &str = r#"{
  "build_label": "portrait-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [{
    "id": "hostile-nausicaan-39",
    "display_name": "Nausicaan 39",
    "class": "hostile",
    "portrait_art_id": "5063"
  }, {
    "id": "hostile-orion-1",
    "display_name": "Orion 1",
    "class": "hostile",
    "portrait_art_id": "7"
  }],
  "ships": [{
    "id": "ship-test",
    "display_name": "Test Ship",
    "portrait_art_id": "7"
  }],
  "officers": [{
    "id": "officer-test",
    "display_name": "Test Officer",
    "portrait_art_id": "150"
  }]
}"#;

const TARGET_FAMILY_FIXTURE: &str = r#"{
  "build_label": "target-family-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [
    {
      "id": "orion-trader-40",
      "display_name": "Orion Trader 40",
      "family_id": "orion-trader",
      "family_name": "Orion Trader",
      "class": "hostile",
      "level": 40
    },
    {
      "id": "orion-trader-39",
      "display_name": "Orion Trader 39",
      "family_id": "orion-trader",
      "family_name": "Orion Trader",
      "class": "hostile",
      "level": 39
    }
  ]
}"#;
