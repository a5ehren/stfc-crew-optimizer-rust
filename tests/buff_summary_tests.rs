use serde_json::json;
use stfc_crew_optimizer_rust::core::buff_summary::{build_buff_summary, SourceCategory};
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::static_catalog::StaticCatalog;

#[test]
fn summarizes_known_research_and_module_effects() {
    let catalog = StaticCatalog::from_json(FIXTURE).unwrap();
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("research".to_string())
        .or_default()
        .insert(
            "42".to_string(),
            json!({"type":"research","rid":42,"level":2}),
        );
    snapshot
        .by_type
        .entry("module".to_string())
        .or_default()
        .insert(
            "59".to_string(),
            json!({"type":"module","bid":59,"level":2}),
        );

    let summary = build_buff_summary(&snapshot, &catalog);

    assert_eq!(summary.groups.len(), 2);
    assert_eq!(summary.groups[0].modifier_code, "135");
    assert_eq!(summary.groups[0].known_total, 110.0);
    assert_eq!(
        summary.groups[0].sources[0].category,
        SourceCategory::Building
    );
    assert_eq!(summary.groups[1].modifier_code, "64");
    assert_eq!(summary.groups[1].known_total, 20.0);
}

#[test]
fn shows_unresolved_rows_in_drilldown() {
    let catalog = StaticCatalog::from_json(FIXTURE).unwrap();
    let mut snapshot = RawSnapshot::default();
    snapshot
        .by_type
        .entry("research".to_string())
        .or_default()
        .insert(
            "99".to_string(),
            json!({"type":"research","rid":99,"level":1}),
        );

    let summary = build_buff_summary(&snapshot, &catalog);

    assert_eq!(summary.unresolved_sources, 1);
    assert_eq!(
        summary.groups[0].sources[0].unresolved_reason.as_deref(),
        Some("catalog miss")
    );
}

const FIXTURE: &str = r#"{
  "build_label": "summary-fixture",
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
