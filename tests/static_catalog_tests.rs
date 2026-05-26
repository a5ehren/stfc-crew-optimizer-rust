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
    assert!(!catalog.forbidden_tech_effects(forbidden_tech_id).is_empty());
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
  "forbidden_tech": {},
  "buffs_by_id": {}
}"#;
