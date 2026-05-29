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

    assert_eq!(rachel.display_name, "S 31 Rachel Garrett");
    assert!(rachel.loot_bonus > 0.0);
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
