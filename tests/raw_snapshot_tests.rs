use serde_json::json;
use stfc_crew_optimizer_rust::core::raw_snapshot::RawSnapshot;
use stfc_crew_optimizer_rust::core::sync_payload::parse_sync_body;

#[test]
fn merges_latest_rows_by_sync_type_and_key() {
    let mut snapshot = RawSnapshot::default();
    let first = parse_sync_body(br#"[{"type":"research","rid":42,"level":1}]"#).unwrap();
    let second = parse_sync_body(
        br#"[{"type":"research","rid":42,"level":2},{"type":"module","bid":59,"level":22}]"#,
    )
    .unwrap();

    snapshot.apply_batch(&first, None);
    snapshot.apply_batch(&second, None);

    assert_eq!(snapshot.rows("research").len(), 1);
    assert_eq!(snapshot.rows("research")[0]["level"], 2);
    assert_eq!(snapshot.rows("module")[0]["bid"], 59);
}

#[test]
fn removes_active_buffs_when_expired_buff_arrives() {
    let mut snapshot = RawSnapshot::default();
    let add =
        parse_sync_body(br#"[{"type":"buff","bid":123,"level":4,"expiry_time":null}]"#).unwrap();
    let expire = parse_sync_body(br#"[{"type":"expired_buff","bid":123}]"#).unwrap();

    snapshot.apply_batch(&add, None);
    snapshot.apply_batch(&expire, None);

    assert!(snapshot.rows("buff").is_empty());
}

#[test]
fn retains_unkeyed_expired_buff_rows_for_inspection() {
    let mut snapshot = RawSnapshot::default();
    let batch = parse_sync_body(br#"[{"type":"expired_buff","reason":"missing bid"}]"#).unwrap();

    snapshot.apply_batch(&batch, None);

    assert_eq!(snapshot.unknown_rows.len(), 1);
    assert_eq!(snapshot.unknown_rows[0]["reason"], "missing bid");
}

#[test]
fn keeps_unknown_rows_for_inspection() {
    let mut snapshot = RawSnapshot::default();
    let batch = parse_sync_body(br#"[{"type":"new_surface","id":99,"value":"kept"}]"#).unwrap();

    snapshot.apply_batch(&batch, None);

    assert_eq!(snapshot.unknown_rows.len(), 1);
    assert_eq!(snapshot.unknown_rows[0]["value"], "kept");
}

#[test]
fn uses_stable_keys_for_known_current_sync_shapes() {
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"research","rid":42})).as_deref(),
        Some("42")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"module","bid":59})).as_deref(),
        Some("59")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"ship","psid":100})).as_deref(),
        Some("100")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"officer","oid":7})).as_deref(),
        Some("7")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"ft","fid":8})).as_deref(),
        Some("8")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"trait","oid":7,"tid":9})).as_deref(),
        Some("7:9")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"inventory","item_type":1,"refid":55})).as_deref(),
        Some("1:55")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"slot","sid":66})).as_deref(),
        Some("66")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"buff","bid":123})).as_deref(),
        Some("123")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"battlelog","names":[],"journal":{"id":987}}))
            .as_deref(),
        Some("987")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"battlelog","names":[],"journal":{"id":"battle-987"}}))
            .as_deref(),
        Some("battle-987")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"active_mission","mid":789})).as_deref(),
        Some("789")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"job","uuid":"job-1"})).as_deref(),
        Some("job-1")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"completed_job","uuid":"job-1"})).as_deref(),
        Some("job-1")
    );
    assert_eq!(
        RawSnapshot::row_key(&json!({"type":"emerald_chain","level":12})).as_deref(),
        Some("current")
    );
}

#[test]
fn replaces_repeated_job_uuid_rows_without_unknown_history() {
    let mut snapshot = RawSnapshot::default();
    let first =
        parse_sync_body(br#"[{"type":"job","uuid":"job-1","state":"running","progress":1}]"#)
            .unwrap();
    let second =
        parse_sync_body(br#"[{"type":"job","uuid":"job-1","state":"running","progress":2}]"#)
            .unwrap();

    snapshot.apply_batch(&first, None);
    snapshot.apply_batch(&second, None);

    assert_eq!(snapshot.rows("job").len(), 1);
    assert_eq!(snapshot.rows("job")[0]["progress"], 2);
    assert!(snapshot.unknown_rows.is_empty());
}

#[test]
fn replaces_repeated_battlelog_journal_rows_without_unknown_history() {
    let mut snapshot = RawSnapshot::default();
    let first = parse_sync_body(
        br#"[{"type":"battlelog","names":{"attacker":"A"},"journal":{"id":987,"outcome":"loss"}}]"#,
    )
    .unwrap();
    let second = parse_sync_body(
        br#"[{"type":"battlelog","names":{"attacker":"B"},"journal":{"id":987,"outcome":"win"}}]"#,
    )
    .unwrap();

    snapshot.apply_batch(&first, None);
    snapshot.apply_batch(&second, None);

    assert_eq!(snapshot.rows("battlelog").len(), 1);
    assert_eq!(snapshot.rows("battlelog")[0]["names"]["attacker"], "B");
    assert_eq!(snapshot.rows("battlelog")[0]["journal"]["outcome"], "win");
    assert!(snapshot.unknown_rows.is_empty());
}

#[test]
fn replaces_active_mission_set_with_latest_keyed_batch() {
    let mut snapshot = RawSnapshot::default();
    let first = parse_sync_body(
        br#"[
            {"type":"active_mission","mid":1,"status":"active"},
            {"type":"active_mission","mid":2,"status":"active"}
        ]"#,
    )
    .unwrap();
    let second =
        parse_sync_body(br#"[{"type":"active_mission","mid":1,"status":"still-active"}]"#).unwrap();

    snapshot.apply_batch(&first, None);
    snapshot.apply_batch(&second, None);

    assert_eq!(snapshot.rows("active_mission").len(), 1);
    assert_eq!(snapshot.rows("active_mission")[0]["mid"], 1);
    assert_eq!(snapshot.rows("active_mission")[0]["status"], "still-active");
    assert!(snapshot.unknown_rows.is_empty());
}

#[test]
fn malformed_active_mission_batch_does_not_erase_existing_set() {
    let mut snapshot = RawSnapshot::default();
    let first =
        parse_sync_body(br#"[{"type":"active_mission","mid":1,"status":"active"}]"#).unwrap();
    let malformed =
        parse_sync_body(br#"[{"type":"active_mission","status":"missing mission id"}]"#).unwrap();

    snapshot.apply_batch(&first, None);
    snapshot.apply_batch(&malformed, None);

    assert_eq!(snapshot.rows("active_mission").len(), 1);
    assert_eq!(snapshot.rows("active_mission")[0]["mid"], 1);
    assert_eq!(snapshot.unknown_rows.len(), 1);
    assert_eq!(snapshot.unknown_rows[0]["status"], "missing mission id");
}

#[test]
fn completed_mission_removes_matching_active_mission_without_unknown_history() {
    let mut snapshot = RawSnapshot::default();
    let active =
        parse_sync_body(br#"[{"type":"active_mission","mid":1,"status":"active"}]"#).unwrap();
    let completed =
        parse_sync_body(br#"[{"type":"mission","mid":1,"status":"complete"}]"#).unwrap();

    snapshot.apply_batch(&active, None);
    snapshot.apply_batch(&completed, None);

    assert!(snapshot.rows("active_mission").is_empty());
    assert_eq!(snapshot.rows("mission").len(), 1);
    assert_eq!(snapshot.rows("mission")[0]["mid"], 1);
    assert_eq!(snapshot.rows("mission")[0]["status"], "complete");
    assert!(snapshot.unknown_rows.is_empty());
}

#[test]
fn malformed_completed_mission_does_not_erase_active_missions() {
    let mut snapshot = RawSnapshot::default();
    let active =
        parse_sync_body(br#"[{"type":"active_mission","mid":1,"status":"active"}]"#).unwrap();
    let malformed =
        parse_sync_body(br#"[{"type":"mission","status":"missing mission id"}]"#).unwrap();

    snapshot.apply_batch(&active, None);
    snapshot.apply_batch(&malformed, None);

    assert_eq!(snapshot.rows("active_mission").len(), 1);
    assert_eq!(snapshot.rows("active_mission")[0]["mid"], 1);
    assert!(snapshot.rows("mission").is_empty());
    assert_eq!(snapshot.unknown_rows.len(), 1);
    assert_eq!(snapshot.unknown_rows[0]["status"], "missing mission id");
}

#[test]
fn completed_job_removes_active_job_without_tombstone_history() {
    let mut snapshot = RawSnapshot::default();
    let active =
        parse_sync_body(br#"[{"type":"job","uuid":"job-1","state":"running","progress":1}]"#)
            .unwrap();
    let completed = parse_sync_body(br#"[{"type":"completed_job","uuid":"job-1"}]"#).unwrap();

    snapshot.apply_batch(&active, None);
    snapshot.apply_batch(&completed, None);

    assert!(snapshot.rows("job").is_empty());
    assert!(snapshot.rows("completed_job").is_empty());
    assert!(snapshot.unknown_rows.is_empty());
}

#[test]
fn replaces_repeated_emerald_chain_rows_as_singleton() {
    let mut snapshot = RawSnapshot::default();
    let first = parse_sync_body(br#"[{"type":"emerald_chain","level":11}]"#).unwrap();
    let second = parse_sync_body(br#"[{"type":"emerald_chain","level":12}]"#).unwrap();

    snapshot.apply_batch(&first, None);
    snapshot.apply_batch(&second, None);

    assert_eq!(snapshot.rows("emerald_chain").len(), 1);
    assert_eq!(snapshot.rows("emerald_chain")[0]["level"], 12);
    assert!(snapshot.unknown_rows.is_empty());
}
