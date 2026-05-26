use stfc_crew_optimizer_rust::core::sync_payload::{parse_sync_body, ParsedRowKind};

#[test]
fn parses_known_rows_without_requiring_headers() {
    let body = br#"[
        {"type":"research","rid":42,"level":7},
        {"type":"module","bid":59,"level":22},
        {"type":"ship","psid":100,"hull_id":200,"tier":3,"level":15,"level_percentage":0.5,"components":[1,2]},
        {"type":"buff","bid":123,"level":4,"expiry_time":null},
        {"type":"expired_buff","bid":456},
        {"type":"active_mission","mid":789},
        {"type":"completed_job","uuid":"job-1"}
    ]"#;

    let parsed = parse_sync_body(body).expect("valid sync array");

    assert_eq!(parsed.rows.len(), 7);
    assert_eq!(parsed.rows[0].kind, ParsedRowKind::Known);
    assert_eq!(parsed.rows[1].row_type.as_deref(), Some("module"));
    assert_eq!(parsed.rows[4].row_type.as_deref(), Some("expired_buff"));
    assert_eq!(parsed.rows[5].kind, ParsedRowKind::Known);
    assert_eq!(parsed.rows[5].row_type.as_deref(), Some("active_mission"));
    assert_eq!(parsed.rows[6].kind, ParsedRowKind::Known);
    assert_eq!(parsed.rows[6].row_type.as_deref(), Some("completed_job"));
}

#[test]
fn retains_unknown_rows() {
    let body = br#"[{"type":"new_surface","id":99,"value":"kept"}]"#;

    let parsed = parse_sync_body(body).expect("valid sync array");

    assert_eq!(parsed.rows.len(), 1);
    assert_eq!(parsed.rows[0].kind, ParsedRowKind::Unknown);
    assert_eq!(parsed.rows[0].raw["value"], "kept");
}

#[test]
fn rejects_malformed_json() {
    let err = parse_sync_body(br#"[{"type":"research"}"#).expect_err("malformed json fails");

    assert!(err.to_string().contains("invalid JSON"));
}

#[test]
fn rejects_non_array_json() {
    let err = parse_sync_body(br#"{"type":"research"}"#).expect_err("object body fails");

    assert!(err.to_string().contains("expected sync array"));
}
