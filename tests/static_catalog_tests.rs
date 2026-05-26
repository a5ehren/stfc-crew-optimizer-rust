use stfc_crew_optimizer_rust::core::static_catalog::{CatalogEffect, StaticCatalog};

#[test]
fn loads_embedded_catalog() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    assert!(!catalog.build_label.is_empty());
    assert!(!catalog.research.is_empty());
    assert!(!catalog.modules.is_empty());
    assert!(!catalog.forbidden_tech.is_empty());
    assert!(!catalog.buffs_by_id.is_empty());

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
