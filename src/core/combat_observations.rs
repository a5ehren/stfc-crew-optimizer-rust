use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Number, Value};

use crate::core::projection::CombatState;
use crate::core::raw_snapshot::RawSnapshot;

const START_ROUND: i64 = -96;
const END_ROUND: i64 = -97;
const START_ATTACK: i64 = -98;
const END_ATTACK: i64 = -99;
const ATTACK_CHARGE: i64 = -95;
const START_SUB_ROUND: i64 = -90;
const END_SUB_ROUND: i64 = -89;
const OFFICER_ABILITIES_FIRING: i64 = -93;
const END_OFFICER_ABILITIES_FIRING: i64 = -94;
const START_OFFICER_ABILITY: i64 = -91;
const END_OFFICER_ABILITY: i64 = -92;
const START_FORBIDDEN_TECH_ABILITIES: i64 = -84;
const END_FORBIDDEN_TECH_ABILITIES: i64 = -83;
const START_FORBIDDEN_TECH_ABILITY: i64 = -82;
const END_FORBIDDEN_TECH_ABILITY: i64 = -81;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatObservationExport {
    pub rows: Vec<CombatObservation>,
    pub gaps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatObservation {
    pub battle_id: String,
    pub battle_type: Option<i64>,
    pub attack_index: usize,
    pub battle_round: i64,
    pub sub_round: i64,
    pub attacker_side: String,
    pub defender_side: String,
    pub attacker_ship_id: String,
    pub defender_ship_id: String,
    pub attacker_log_ship_id: String,
    pub defender_log_ship_id: String,
    pub weapon_id: String,
    pub attacker: CombatObservationShip,
    pub defender: CombatObservationShip,
    pub attacker_state: CombatState,
    pub defender_state: CombatState,
    pub observed: ObservedAttack,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatObservationShip {
    pub ship_id: String,
    pub hull_id: String,
    pub component_ids: Vec<String>,
    pub tier: i64,
    pub level: i64,
    pub active_buffs: Vec<CombatObservationBuff>,
    pub captured_stats: BTreeMap<String, f64>,
    pub captured_fleet_stats: BTreeMap<String, f64>,
    #[serde(default)]
    pub resolved_stats: BTreeMap<String, f64>,
    #[serde(default)]
    pub resolved_modifiers: BTreeMap<String, f64>,
    #[serde(default)]
    pub resolved_modifier_rows: Vec<ResolvedModifierRow>,
    #[serde(default)]
    pub resolved_stat_source: Option<Value>,
    #[serde(default)]
    pub static_ship_bonus_effects: Option<Value>,
    #[serde(default)]
    pub captured_fleet_attributes: BTreeMap<String, f64>,
    pub captured_fleet_ratings: BTreeMap<String, f64>,
    #[serde(default)]
    pub status_effects: BTreeMap<String, f64>,
    pub fleet_faction_id: Option<String>,
    pub state: CombatState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedModifierRow {
    #[serde(deserialize_with = "deserialize_id_string")]
    pub buff_id: String,
    #[serde(
        default,
        rename = "modifierCode",
        deserialize_with = "deserialize_optional_id_string"
    )]
    pub modifier_code: Option<String>,
    #[serde(
        default,
        rename = "buffOperation",
        deserialize_with = "deserialize_optional_id_string"
    )]
    pub buff_operation: Option<String>,
    #[serde(
        default,
        rename = "targetCode",
        deserialize_with = "deserialize_optional_id_string"
    )]
    pub target_code: Option<String>,
    #[serde(
        default,
        rename = "triggerCode",
        deserialize_with = "deserialize_optional_id_string"
    )]
    pub trigger_code: Option<String>,
    #[serde(default)]
    pub selected_ranked_value: f64,
    #[serde(default)]
    pub selected_rank: Option<i64>,
    #[serde(default)]
    pub source_type: Option<String>,
    #[serde(default)]
    pub source_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CombatObservationBuff {
    pub buff_id: String,
    pub rank: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObservedAttack {
    #[serde(default)]
    pub accuracy_roll: f64,
    #[serde(default)]
    pub dodge_roll: f64,
    pub hit: bool,
    pub critical: bool,
    pub damage: CombatState,
    pub remaining: CombatState,
    pub observed_damage: i64,
    pub raw_damage: i64,
    pub mitigated_damage: i64,
    pub isolytic_damage: i64,
    pub mitigated_isolytic_damage: i64,
    pub mitigated_apex_barrier: i64,
    pub mitigated_critical_damage: i64,
    pub mitigated_isolytic_critical_damage: i64,
    pub effective_mitigation: f64,
    pub triggered_effects: Vec<String>,
    #[serde(default)]
    pub normal_mitigation: Option<ObservedNormalMitigation>,
    #[serde(default)]
    pub isolytic_damage_model: Option<ObservedIsolyticDamageModel>,
    #[serde(default)]
    pub forbidden_tech_activations: Vec<ForbiddenTechActivation>,
    #[serde(default)]
    pub officer_activations: Vec<OfficerActivation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObservedNormalMitigation {
    #[serde(default)]
    pub raw_damage: f64,
    #[serde(default)]
    pub effective_mitigation: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObservedIsolyticDamageModel {
    #[serde(default)]
    pub damage_multiplier: f64,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub multiplier_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForbiddenTechActivation {
    #[serde(default, deserialize_with = "deserialize_optional_id_string")]
    pub firing_ship_id: Option<String>,
    #[serde(default)]
    pub application_status: Option<String>,
    #[serde(deserialize_with = "deserialize_id_string")]
    pub forbidden_tech_id: String,
    #[serde(deserialize_with = "deserialize_id_string")]
    pub ability_buff_id: String,
    pub value: f64,
    #[serde(
        default,
        rename = "modifierCode",
        deserialize_with = "deserialize_optional_id_string"
    )]
    pub modifier_code: Option<String>,
    #[serde(default)]
    pub op: Option<String>,
    #[serde(
        default,
        rename = "targetCode",
        deserialize_with = "deserialize_optional_id_string"
    )]
    pub target_code: Option<String>,
    #[serde(
        default,
        rename = "triggerCode",
        deserialize_with = "deserialize_optional_id_string"
    )]
    pub trigger_code: Option<String>,
    #[serde(
        default,
        rename = "conditionCodes",
        deserialize_with = "deserialize_id_string_vec"
    )]
    pub condition_codes: Vec<String>,
    #[serde(default)]
    pub formula_effect: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OfficerActivation {
    #[serde(default, deserialize_with = "deserialize_optional_id_string")]
    pub firing_ship_id: Option<String>,
    #[serde(deserialize_with = "deserialize_id_string")]
    pub officer_id: String,
    #[serde(deserialize_with = "deserialize_id_string")]
    pub ability_buff_id: String,
    pub value: f64,
    #[serde(
        default,
        rename = "modifierCode",
        deserialize_with = "deserialize_optional_id_string"
    )]
    pub modifier_code: Option<String>,
    #[serde(default)]
    pub op: Option<String>,
    #[serde(
        default,
        rename = "targetCode",
        deserialize_with = "deserialize_optional_id_string"
    )]
    pub target_code: Option<String>,
    #[serde(
        default,
        rename = "triggerCode",
        deserialize_with = "deserialize_optional_id_string"
    )]
    pub trigger_code: Option<String>,
    #[serde(
        default,
        rename = "conditionCodes",
        deserialize_with = "deserialize_id_string_vec"
    )]
    pub condition_codes: Vec<String>,
    #[serde(default)]
    pub formula_effect: Option<Value>,
}

fn deserialize_id_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    value_to_id_string(value)
        .ok_or_else(|| serde::de::Error::custom("expected string or number identifier"))
}

fn deserialize_optional_id_string<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(value.and_then(value_to_id_string))
}

fn deserialize_id_string_vec<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let Some(value) = Option::<Value>::deserialize(deserializer)? else {
        return Ok(Vec::new());
    };
    match value {
        Value::Array(values) => Ok(values
            .into_iter()
            .filter_map(value_to_id_string)
            .collect::<Vec<_>>()),
        Value::Null => Ok(Vec::new()),
        other => value_to_id_string(other)
            .map(|value| vec![value])
            .ok_or_else(|| serde::de::Error::custom("expected identifier array")),
    }
}

fn value_to_id_string(value: Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(value) => Some(if value { "1" } else { "0" }.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleStateSummary {
    pub battle_id: String,
    pub battle_type: Option<i64>,
    pub attack_count: usize,
    pub initial_state: BTreeMap<String, CombatState>,
    pub observed_final_state: BTreeMap<String, CombatState>,
}

#[derive(Debug, Clone, PartialEq)]
struct ParsedAttack {
    battle_round: i64,
    sub_round: i64,
    attacker_ship_id: String,
    target_ship_id: String,
    weapon_id: String,
    accuracy_roll: f64,
    dodge_roll: f64,
    hit: bool,
    critical: bool,
    hull_damage: i64,
    remaining_hull: i64,
    shield_damage: i64,
    remaining_shield: i64,
    mitigated_damage: i64,
    isolytic_damage: i64,
    mitigated_isolytic_damage: i64,
    mitigated_apex_barrier: i64,
    mitigated_critical_damage: i64,
    mitigated_isolytic_critical_damage: i64,
    triggered_effects: Vec<String>,
    forbidden_tech_activations: Vec<ForbiddenTechActivation>,
    officer_activations: Vec<OfficerActivation>,
}

#[derive(Debug, Clone, PartialEq)]
struct CombatFleetData<'a> {
    player: &'a Value,
    hostile: &'a Value,
}

#[derive(Debug, Clone, PartialEq)]
struct Participants {
    attacker_side: String,
    defender_side: String,
    attacker_ship_id: String,
    defender_ship_id: String,
    attacker_log_ship_id: String,
    defender_log_ship_id: String,
}

pub fn extract_combat_observations(snapshot: &RawSnapshot) -> CombatObservationExport {
    let mut rows = Vec::new();
    let mut gaps = Vec::new();

    for row in snapshot.rows("battlelog") {
        match observations_for_battlelog_row(row) {
            Ok(mut observations) => rows.append(&mut observations),
            Err(error) => gaps.push(error),
        }
    }

    rows.sort_by(|left, right| {
        (
            &left.battle_id,
            left.battle_round,
            left.sub_round,
            left.attack_index,
        )
            .cmp(&(
                &right.battle_id,
                right.battle_round,
                right.sub_round,
                right.attack_index,
            ))
    });

    CombatObservationExport { rows, gaps }
}

pub fn apply_python_observation_overlays(
    rows: &mut [CombatObservation],
    jsonl: &str,
) -> Result<usize, String> {
    let mut by_key = BTreeMap::<(String, usize), usize>::new();
    for (index, row) in rows.iter().enumerate() {
        by_key.insert((row.battle_id.clone(), row.attack_index), index);
    }

    let mut applied = 0;
    for (line_index, line) in jsonl.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let overlay: PythonObservationOverlay = serde_json::from_str(line)
            .map_err(|error| format!("overlay line {}: {error}", line_index + 1))?;
        let Some(row_index) = by_key
            .get(&(overlay.battle_id, overlay.attack_index))
            .copied()
        else {
            continue;
        };
        apply_ship_overlay(&mut rows[row_index].attacker, overlay.attacker);
        apply_ship_overlay(&mut rows[row_index].defender, overlay.defender);
        if let Some(observed) = overlay.observed {
            if observed.normal_mitigation.is_some() {
                rows[row_index].observed.normal_mitigation = observed.normal_mitigation;
            }
            if observed.isolytic_damage_model.is_some() {
                rows[row_index].observed.isolytic_damage_model = observed.isolytic_damage_model;
            }
            rows[row_index].observed.forbidden_tech_activations =
                observed.forbidden_tech_activations.unwrap_or_default();
            rows[row_index].observed.officer_activations =
                observed.officer_activations.unwrap_or_default();
        }
        applied += 1;
    }

    Ok(applied)
}

#[derive(Debug, Deserialize)]
struct PythonObservationOverlay {
    battle_id: String,
    attack_index: usize,
    #[serde(default)]
    attacker: Option<PythonShipOverlay>,
    #[serde(default)]
    defender: Option<PythonShipOverlay>,
    #[serde(default)]
    observed: Option<PythonObservedOverlay>,
}

#[derive(Debug, Deserialize)]
struct PythonShipOverlay {
    #[serde(default, deserialize_with = "deserialize_optional_id_string")]
    ship_id: Option<String>,
    #[serde(default)]
    resolved_stats: Option<BTreeMap<String, f64>>,
    #[serde(default)]
    resolved_modifiers: Option<BTreeMap<String, f64>>,
    #[serde(default)]
    resolved_modifier_rows: Option<Vec<ResolvedModifierRow>>,
    #[serde(default)]
    resolved_stat_source: Option<Value>,
    #[serde(default)]
    static_ship_bonus_effects: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct PythonObservedOverlay {
    #[serde(default)]
    normal_mitigation: Option<ObservedNormalMitigation>,
    #[serde(default)]
    isolytic_damage_model: Option<ObservedIsolyticDamageModel>,
    #[serde(default)]
    forbidden_tech_activations: Option<Vec<ForbiddenTechActivation>>,
    #[serde(default)]
    officer_activations: Option<Vec<OfficerActivation>>,
}

fn apply_ship_overlay(ship: &mut CombatObservationShip, overlay: Option<PythonShipOverlay>) {
    let Some(overlay) = overlay else {
        return;
    };
    if let Some(ship_id) = overlay.ship_id {
        ship.ship_id = ship_id;
    }
    if let Some(resolved_stats) = overlay.resolved_stats {
        ship.resolved_stats = resolved_stats;
    }
    if let Some(resolved_modifiers) = overlay.resolved_modifiers {
        ship.resolved_modifiers = resolved_modifiers;
    }
    if let Some(resolved_modifier_rows) = overlay.resolved_modifier_rows {
        ship.resolved_modifier_rows = resolved_modifier_rows;
    }
    if overlay.resolved_stat_source.is_some() {
        ship.resolved_stat_source = overlay.resolved_stat_source;
    }
    if overlay.static_ship_bonus_effects.is_some() {
        ship.static_ship_bonus_effects = overlay.static_ship_bonus_effects;
    }
}

pub fn summarize_battle_states(rows: &[CombatObservation]) -> Vec<BattleStateSummary> {
    let mut grouped: BTreeMap<String, Vec<&CombatObservation>> = BTreeMap::new();
    for row in rows {
        grouped.entry(row.battle_id.clone()).or_default().push(row);
    }

    grouped
        .into_iter()
        .map(|(battle_id, mut battle_rows)| {
            battle_rows.sort_by_key(|row| (row.battle_round, row.sub_round, row.attack_index));
            let mut initial_state = BTreeMap::new();
            for row in &battle_rows {
                initial_state
                    .entry(row.attacker_side.clone())
                    .or_insert(row.attacker_state);
                initial_state
                    .entry(row.defender_side.clone())
                    .or_insert(row.defender_state);
            }

            let mut observed_defenders = BTreeSet::new();
            for row in &battle_rows {
                if observed_defenders.insert(row.defender_side.clone()) {
                    initial_state.insert(row.defender_side.clone(), observed_pre_shot_state(row));
                }
            }

            let mut observed_final_state = initial_state.clone();
            for row in &battle_rows {
                observed_final_state.insert(row.defender_side.clone(), row.observed.remaining);
            }

            BattleStateSummary {
                battle_id,
                battle_type: battle_rows.first().and_then(|row| row.battle_type),
                attack_count: battle_rows.len(),
                initial_state,
                observed_final_state,
            }
        })
        .collect()
}

fn observations_for_battlelog_row(row: &Value) -> Result<Vec<CombatObservation>, String> {
    let journal = row
        .get("journal")
        .ok_or_else(|| "battlelog row missing journal".to_string())?;
    let battle_id = journal
        .get("id")
        .and_then(id_key)
        .or_else(|| row.get("bid").and_then(id_key))
        .unwrap_or_else(|| "unknown".to_string());
    let battle_type = journal.get("battle_type").and_then(integer_value);
    let log = journal
        .get("battle_log")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("battle {battle_id} missing array battle_log"))?;
    let fleets = combat_fleet_data(journal)
        .ok_or_else(|| format!("battle {battle_id} missing combat fleet data"))?;
    let attacks = iter_attacks(log).map_err(|error| format!("battle {battle_id}: {error}"))?;

    let mut rows = Vec::new();
    for (index, attack) in attacks.into_iter().enumerate() {
        let participants = resolve_attack_participants(&attack, &fleets)
            .map_err(|error| format!("battle {battle_id}: {error}"))?;
        let attacker_fleet = if participants.attacker_side == "player" {
            fleets.player
        } else {
            fleets.hostile
        };
        let defender_fleet = if participants.defender_side == "player" {
            fleets.player
        } else {
            fleets.hostile
        };
        let observed_damage = attack.shield_damage.saturating_add(attack.hull_damage);
        let raw_damage = observed_damage.saturating_add(attack.mitigated_damage);
        let effective_mitigation = if raw_damage == 0 {
            0.0
        } else {
            attack.mitigated_damage as f64 / raw_damage as f64
        };

        let attacker = ship_profile(attacker_fleet, &participants.attacker_ship_id);
        let defender = ship_profile(defender_fleet, &participants.defender_ship_id);
        rows.push(CombatObservation {
            battle_id: battle_id.clone(),
            battle_type,
            attack_index: index + 1,
            battle_round: attack.battle_round,
            sub_round: attack.sub_round,
            attacker_side: participants.attacker_side,
            defender_side: participants.defender_side,
            attacker_ship_id: participants.attacker_ship_id.clone(),
            defender_ship_id: participants.defender_ship_id.clone(),
            attacker_log_ship_id: participants.attacker_log_ship_id,
            defender_log_ship_id: participants.defender_log_ship_id,
            weapon_id: attack.weapon_id,
            attacker_state: attacker.state,
            defender_state: defender.state,
            attacker,
            defender,
            observed: ObservedAttack {
                accuracy_roll: attack.accuracy_roll,
                dodge_roll: attack.dodge_roll,
                hit: attack.hit,
                critical: attack.critical,
                damage: CombatState {
                    shield: attack.shield_damage,
                    hull: attack.hull_damage,
                },
                remaining: CombatState {
                    shield: attack.remaining_shield,
                    hull: attack.remaining_hull,
                },
                observed_damage,
                raw_damage,
                mitigated_damage: attack.mitigated_damage,
                isolytic_damage: attack.isolytic_damage,
                mitigated_isolytic_damage: attack.mitigated_isolytic_damage,
                mitigated_apex_barrier: attack.mitigated_apex_barrier,
                mitigated_critical_damage: attack.mitigated_critical_damage,
                mitigated_isolytic_critical_damage: attack.mitigated_isolytic_critical_damage,
                effective_mitigation,
                triggered_effects: attack.triggered_effects,
                normal_mitigation: None,
                isolytic_damage_model: None,
                forbidden_tech_activations: attack.forbidden_tech_activations,
                officer_activations: attack.officer_activations,
            },
        });
    }

    Ok(rows)
}

fn iter_attacks(log: &[Value]) -> Result<Vec<ParsedAttack>, String> {
    let mut attacks = Vec::new();
    let mut battle_round = 0;
    let mut sub_round = 0;
    let mut active_forbidden_tech_activations =
        BTreeMap::<(Option<String>, String, String), ForbiddenTechActivation>::new();
    let mut i = 0;

    while i < log.len() {
        match marker_value(&log[i]) {
            Some(START_ROUND) => {
                battle_round += 1;
                sub_round = 0;
                i += 1;
            }
            Some(END_ROUND) | Some(END_SUB_ROUND) => {
                i += 1;
            }
            Some(START_SUB_ROUND) => {
                sub_round += 1;
                i += 1;
            }
            Some(START_FORBIDDEN_TECH_ABILITIES) => {
                let end_index = find_marker(log, END_FORBIDDEN_TECH_ABILITIES, i + 1)?;
                for activation in parse_forbidden_tech_activations(&log[i + 1..end_index]) {
                    active_forbidden_tech_activations.insert(
                        (
                            activation.firing_ship_id.clone(),
                            activation.forbidden_tech_id.clone(),
                            activation.ability_buff_id.clone(),
                        ),
                        activation,
                    );
                }
                i = end_index + 1;
            }
            Some(START_ATTACK) => {
                if i == 0 {
                    return Err("battle_log attack marker is missing attacker ship id".to_string());
                }
                let end_index = find_marker(log, END_ATTACK, i + 1)?;
                let values = &log[i + 1..end_index];
                if is_charge_attack(values) {
                    i = end_index + 1;
                    continue;
                }
                if values.len() < 16 {
                    return Err(format!(
                        "battle_log attack entry has {} fields, expected at least 16",
                        values.len()
                    ));
                }

                let shield_damage = rounded_i64(&values[8]);
                let hull_damage = rounded_i64(&values[6]);
                let mitigated_damage = rounded_i64(&values[10]).max(0);
                let mut triggered_effects = Vec::new();
                if bool_value(&values[5]) {
                    triggered_effects.push("critical".to_string());
                }
                let officer_activations = parse_officer_activations(&values[16..]);
                if !officer_activations.is_empty() {
                    triggered_effects.push("officer".to_string());
                }
                if rounded_i64(&values[11]) > 0 {
                    triggered_effects.push("isolytic".to_string());
                }
                let forbidden_tech_activations = active_forbidden_tech_activations
                    .values()
                    .cloned()
                    .collect::<Vec<_>>();
                if !forbidden_tech_activations.is_empty() {
                    triggered_effects.push("forbidden_tech".to_string());
                }

                attacks.push(ParsedAttack {
                    battle_round,
                    sub_round,
                    attacker_ship_id: id_key(&log[i - 1]).unwrap_or_else(|| "unknown".to_string()),
                    target_ship_id: id_key(&values[1]).unwrap_or_else(|| "unknown".to_string()),
                    weapon_id: id_key(&values[0]).unwrap_or_else(|| "unknown".to_string()),
                    accuracy_roll: number_value(&values[2]).unwrap_or(0.0),
                    dodge_roll: number_value(&values[3]).unwrap_or(0.0),
                    hit: bool_value(&values[4]),
                    critical: bool_value(&values[5]),
                    hull_damage,
                    remaining_hull: rounded_i64(&values[7]),
                    shield_damage,
                    remaining_shield: rounded_i64(&values[9]),
                    mitigated_damage,
                    isolytic_damage: rounded_i64(&values[11]),
                    mitigated_isolytic_damage: rounded_i64(&values[12]),
                    mitigated_apex_barrier: rounded_i64(&values[13]),
                    mitigated_critical_damage: rounded_i64(&values[14]),
                    mitigated_isolytic_critical_damage: rounded_i64(&values[15]),
                    triggered_effects,
                    forbidden_tech_activations,
                    officer_activations,
                });
                i = end_index + 1;
            }
            _ => {
                i += 1;
            }
        }
    }

    Ok(attacks)
}

fn parse_officer_activations(values: &[Value]) -> Vec<OfficerActivation> {
    let mut activations = Vec::new();
    let mut i = 0;
    while i < values.len() {
        if marker_value(&values[i]) != Some(OFFICER_ABILITIES_FIRING) {
            i += 1;
            continue;
        }

        let end_index = values
            .iter()
            .enumerate()
            .skip(i + 1)
            .find_map(|(index, value)| {
                (marker_value(value) == Some(END_OFFICER_ABILITIES_FIRING)).then_some(index)
            })
            .unwrap_or(values.len());
        let payload = &values[i + 1..end_index];
        let firing_ship_id = payload.first().and_then(id_key);
        let mut j = 1;
        while j < payload.len() {
            if marker_value(&payload[j]) != Some(START_OFFICER_ABILITY) {
                j += 1;
                continue;
            }
            let ability_end = payload
                .iter()
                .enumerate()
                .skip(j + 1)
                .find_map(|(index, value)| {
                    (marker_value(value) == Some(END_OFFICER_ABILITY)).then_some(index)
                })
                .unwrap_or(payload.len());
            let ability = &payload[j + 1..ability_end];
            if ability.len() >= 3 {
                if let (Some(officer_id), Some(ability_buff_id)) =
                    (id_key(&ability[0]), id_key(&ability[1]))
                {
                    activations.push(OfficerActivation {
                        firing_ship_id: firing_ship_id.clone(),
                        officer_id,
                        ability_buff_id,
                        value: number_value(&ability[2]).unwrap_or(0.0),
                        modifier_code: None,
                        op: None,
                        target_code: None,
                        trigger_code: None,
                        condition_codes: Vec::new(),
                        formula_effect: None,
                    });
                }
            }
            j = ability_end + 1;
        }
        i = end_index + 1;
    }
    activations
}

fn parse_forbidden_tech_activations(values: &[Value]) -> Vec<ForbiddenTechActivation> {
    let mut activations = Vec::new();
    let mut firing_ship_id = None;
    let mut i = 0;
    while i < values.len() {
        if marker_value(&values[i]) == Some(START_FORBIDDEN_TECH_ABILITY) {
            let end_index = values
                .iter()
                .enumerate()
                .skip(i + 1)
                .find_map(|(index, value)| {
                    (marker_value(value) == Some(END_FORBIDDEN_TECH_ABILITY)).then_some(index)
                })
                .unwrap_or(values.len());
            let payload = &values[i + 1..end_index];
            if payload.len() >= 3 {
                if let (Some(forbidden_tech_id), Some(ability_buff_id)) =
                    (id_key(&payload[0]), id_key(&payload[1]))
                {
                    activations.push(ForbiddenTechActivation {
                        firing_ship_id: firing_ship_id.clone(),
                        application_status: None,
                        forbidden_tech_id,
                        ability_buff_id,
                        value: number_value(&payload[2]).unwrap_or(0.0),
                        modifier_code: None,
                        op: None,
                        target_code: None,
                        trigger_code: None,
                        condition_codes: Vec::new(),
                        formula_effect: None,
                    });
                }
            }
            i = end_index + 1;
            continue;
        }
        if !matches!(
            marker_value(&values[i]),
            Some(END_FORBIDDEN_TECH_ABILITY | END_FORBIDDEN_TECH_ABILITIES)
        ) {
            firing_ship_id = id_key(&values[i]);
        }
        i += 1;
    }
    activations
}

fn combat_fleet_data(journal: &Value) -> Option<CombatFleetData<'_>> {
    let initiator = journal.get("initiator_fleet_data")?;
    let target = journal.get("target_fleet_data")?;
    let initiator_active_buffs = active_buff_count(initiator);
    let target_active_buffs = active_buff_count(target);
    if target_active_buffs > 0 && initiator_active_buffs == 0 {
        return Some(CombatFleetData {
            player: target,
            hostile: initiator,
        });
    }
    if initiator_active_buffs > 0 && target_active_buffs == 0 {
        return Some(CombatFleetData {
            player: initiator,
            hostile: target,
        });
    }

    let initiator_is_player = looks_like_player_fleet_data(initiator);
    let target_is_player = looks_like_player_fleet_data(target);
    if target_is_player && !initiator_is_player {
        Some(CombatFleetData {
            player: target,
            hostile: initiator,
        })
    } else {
        Some(CombatFleetData {
            player: initiator,
            hostile: target,
        })
    }
}

fn resolve_attack_participants(
    attack: &ParsedAttack,
    fleets: &CombatFleetData<'_>,
) -> Result<Participants, String> {
    let player_ids = ship_ids_for_fleet_data(fleets.player);
    let hostile_ids = ship_ids_for_fleet_data(fleets.hostile);
    let mut attacker_side =
        known_side_for_ship(&attack.attacker_ship_id, &player_ids, &hostile_ids);
    let mut defender_side = known_side_for_ship(&attack.target_ship_id, &player_ids, &hostile_ids);

    if attacker_side.is_none()
        && defender_side.is_some()
        && is_synthetic_ship_id(&attack.attacker_ship_id)
    {
        attacker_side = defender_side.as_deref().map(opposite_side);
    }
    if defender_side.is_none()
        && attacker_side.is_some()
        && is_synthetic_ship_id(&attack.target_ship_id)
    {
        defender_side = attacker_side.as_deref().map(opposite_side);
    }

    let attacker_side = attacker_side.ok_or_else(|| {
        format!(
            "battle_log attack references unknown attacker ship id {}",
            attack.attacker_ship_id
        )
    })?;
    let defender_side = defender_side.ok_or_else(|| {
        format!(
            "battle_log attack references unknown target ship id {}",
            attack.target_ship_id
        )
    })?;
    let attacker_fleet = if attacker_side == "player" {
        fleets.player
    } else {
        fleets.hostile
    };
    let defender_fleet = if defender_side == "player" {
        fleets.player
    } else {
        fleets.hostile
    };

    Ok(Participants {
        attacker_side,
        defender_side,
        attacker_ship_id: canonical_ship_id_for_side(&attack.attacker_ship_id, attacker_fleet),
        defender_ship_id: canonical_ship_id_for_side(&attack.target_ship_id, defender_fleet),
        attacker_log_ship_id: attack.attacker_ship_id.clone(),
        defender_log_ship_id: attack.target_ship_id.clone(),
    })
}

fn observed_pre_shot_state(row: &CombatObservation) -> CombatState {
    CombatState {
        shield: row
            .observed
            .damage
            .shield
            .saturating_add(row.observed.remaining.shield),
        hull: row
            .observed
            .damage
            .hull
            .saturating_add(row.observed.remaining.hull),
    }
}

fn ship_profile(fleet_data: &Value, ship_id: &str) -> CombatObservationShip {
    CombatObservationShip {
        ship_id: ship_id.to_string(),
        hull_id: hull_id_for_ship(fleet_data, ship_id).unwrap_or_default(),
        component_ids: component_ids_for_ship(fleet_data, ship_id),
        tier: ship_indexed_integer(fleet_data, "ship_tiers", ship_id).unwrap_or(1),
        level: ship_indexed_integer(fleet_data, "ship_levels", ship_id).unwrap_or(1),
        active_buffs: active_buffs_for_ship(fleet_data, ship_id),
        captured_stats: captured_stats_for_ship(fleet_data, ship_id),
        captured_fleet_stats: captured_fleet_stats_for_ship(fleet_data, ship_id),
        resolved_stats: BTreeMap::new(),
        resolved_modifiers: BTreeMap::new(),
        resolved_modifier_rows: Vec::new(),
        resolved_stat_source: None,
        static_ship_bonus_effects: None,
        captured_fleet_attributes: captured_fleet_attributes_for_ship(fleet_data, ship_id),
        captured_fleet_ratings: captured_fleet_ratings_for_ship(fleet_data, ship_id),
        status_effects: status_effects_for_ship(fleet_data, ship_id),
        fleet_faction_id: fleet_faction_id(fleet_data),
        state: ship_state(fleet_data, ship_id),
    }
}

fn ship_state(fleet_data: &Value, ship_id: &str) -> CombatState {
    CombatState {
        shield: ship_stat(fleet_data, ship_id, "60")
            .or_else(|| ship_object_stat(fleet_data, "ship_shield_hps", ship_id))
            .or_else(|| top_level_indexed_stat(fleet_data, "initial_ship_shps", ship_id))
            .or_else(|| top_level_indexed_stat(fleet_data, "max_ship_shps", ship_id))
            .unwrap_or(0),
        hull: ship_stat(fleet_data, ship_id, "61")
            .or_else(|| ship_object_stat(fleet_data, "ship_hps", ship_id))
            .or_else(|| top_level_indexed_stat(fleet_data, "initial_ship_hps", ship_id))
            .or_else(|| top_level_indexed_stat(fleet_data, "max_ship_hps", ship_id))
            .unwrap_or(0),
    }
}

fn hull_id_for_ship(fleet_data: &Value, ship_id: &str) -> Option<String> {
    for deployed in deployed_fleets(fleet_data) {
        if let Some(hull_id) = aligned_id(deployed, "ship_ids", "hull_ids", ship_id) {
            return Some(hull_id);
        }
    }
    aligned_id(fleet_data, "ship_ids", "hull_ids", ship_id)
        .or_else(|| first_id_from_deployed(fleet_data, "hull_ids"))
        .or_else(|| {
            fleet_data
                .get("hull_ids")
                .and_then(Value::as_array)
                .and_then(|values| values.first())
                .and_then(id_key)
        })
}

fn component_ids_for_ship(fleet_data: &Value, ship_id: &str) -> Vec<String> {
    for deployed in deployed_fleets(fleet_data) {
        if let Some(values) = deployed
            .get("ship_components")
            .and_then(|components| components.get(ship_id))
            .and_then(Value::as_array)
        {
            return values.iter().filter_map(id_key).collect();
        }
    }
    Vec::new()
}

fn ship_indexed_integer(fleet_data: &Value, field: &str, ship_id: &str) -> Option<i64> {
    for deployed in deployed_fleets(fleet_data) {
        if let Some(value) = deployed.get(field).and_then(|values| values.get(ship_id)) {
            return integer_value(value);
        }
    }
    None
}

fn aligned_id(data: &Value, id_field: &str, value_field: &str, ship_id: &str) -> Option<String> {
    let ids = data.get(id_field)?.as_array()?;
    let index = ids
        .iter()
        .position(|value| id_key(value).as_deref() == Some(ship_id))?;
    data.get(value_field)?
        .as_array()?
        .get(index)
        .and_then(id_key)
}

fn first_id_from_deployed(fleet_data: &Value, field: &str) -> Option<String> {
    for deployed in deployed_fleets(fleet_data) {
        if let Some(id) = deployed
            .get(field)
            .and_then(Value::as_array)
            .and_then(|values| values.first())
            .and_then(id_key)
        {
            return Some(id);
        }
    }
    None
}

fn ship_stat(fleet_data: &Value, ship_id: &str, stat_code: &str) -> Option<i64> {
    for deployed in deployed_fleets(fleet_data) {
        if let Some(stat) = deployed
            .get("ship_stats")
            .and_then(|stats| stats.get(ship_id))
            .and_then(|ship_stats| ship_stats.get(stat_code))
        {
            return Some(rounded_i64(stat));
        }
    }
    None
}

fn captured_stats_for_ship(fleet_data: &Value, ship_id: &str) -> BTreeMap<String, f64> {
    for deployed in deployed_fleets(fleet_data) {
        if let Some(stats) = deployed
            .get("ship_stats")
            .and_then(|stats| stats.get(ship_id))
            .and_then(Value::as_object)
        {
            return stats
                .iter()
                .filter_map(|(key, value)| number_value(value).map(|value| (key.clone(), value)))
                .collect();
        }
    }
    BTreeMap::new()
}

fn captured_fleet_stats_for_ship(fleet_data: &Value, ship_id: &str) -> BTreeMap<String, f64> {
    let Some(deployed) = deployed_fleet_for_ship(fleet_data, ship_id) else {
        return BTreeMap::new();
    };
    deployed
        .get("stats")
        .and_then(Value::as_object)
        .map(|stats| {
            stats
                .iter()
                .filter_map(|(key, value)| number_value(value).map(|value| (key.clone(), value)))
                .collect()
        })
        .unwrap_or_default()
}

fn captured_fleet_attributes_for_ship(fleet_data: &Value, ship_id: &str) -> BTreeMap<String, f64> {
    let Some(deployed) = deployed_fleet_for_ship(fleet_data, ship_id) else {
        return BTreeMap::new();
    };
    deployed
        .get("attributes")
        .and_then(Value::as_object)
        .map(|attributes| {
            attributes
                .iter()
                .filter_map(|(key, value)| number_value(value).map(|value| (key.clone(), value)))
                .collect()
        })
        .unwrap_or_default()
}

fn captured_fleet_ratings_for_ship(fleet_data: &Value, ship_id: &str) -> BTreeMap<String, f64> {
    let deployed = deployed_fleet_for_ship(fleet_data, ship_id);
    [
        "fleet_grade",
        "offense_rating",
        "defense_rating",
        "health_rating",
        "deflector_rating",
        "sensor_rating",
        "officer_rating",
        "forbidden_tech_rating",
    ]
    .into_iter()
    .filter_map(|field| {
        deployed
            .and_then(|deployed| deployed.get(field))
            .or_else(|| fleet_data.get(field))
            .and_then(number_value)
            .map(|value| (field.to_string(), value))
    })
    .collect()
}

fn status_effects_for_ship(fleet_data: &Value, ship_id: &str) -> BTreeMap<String, f64> {
    let Some(deployed) = deployed_fleet_for_ship(fleet_data, ship_id) else {
        return BTreeMap::new();
    };
    deployed
        .get("status_effects")
        .and_then(Value::as_object)
        .map(|status_effects| {
            status_effects
                .iter()
                .filter_map(|(key, value)| number_value(value).map(|value| (key.clone(), value)))
                .collect()
        })
        .unwrap_or_default()
}

fn fleet_faction_id(fleet_data: &Value) -> Option<String> {
    fleet_data
        .get("faction_id")
        .and_then(id_key)
        .or_else(|| fleet_data.get("factionId").and_then(id_key))
}

fn active_buffs_for_ship(fleet_data: &Value, ship_id: &str) -> Vec<CombatObservationBuff> {
    let Some(deployed) = deployed_fleet_for_ship(fleet_data, ship_id) else {
        return Vec::new();
    };
    deployed
        .get("active_buffs")
        .and_then(Value::as_array)
        .map(|buffs| {
            buffs
                .iter()
                .filter_map(|buff| {
                    let buff_id = buff
                        .get("buff_id")
                        .or_else(|| buff.get("buffId"))
                        .and_then(id_key)?;
                    let rank = buff
                        .get("ranks")
                        .and_then(Value::as_array)
                        .and_then(|ranks| ranks.first())
                        .and_then(integer_value)
                        .or_else(|| buff.get("rank").and_then(integer_value))
                        .unwrap_or(1);
                    Some(CombatObservationBuff { buff_id, rank })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn deployed_fleet_for_ship<'a>(fleet_data: &'a Value, ship_id: &str) -> Option<&'a Value> {
    let deployed = deployed_fleets(fleet_data);
    for candidate in &deployed {
        if candidate
            .get("ship_ids")
            .and_then(Value::as_array)
            .is_some_and(|ids| ids.iter().any(|id| id_key(id).as_deref() == Some(ship_id)))
        {
            return Some(candidate);
        }
    }
    if ship_ids_for_fleet_data(fleet_data).contains(ship_id) && deployed.len() == 1 {
        deployed.first().copied()
    } else {
        None
    }
}

fn ship_object_stat(fleet_data: &Value, field: &str, ship_id: &str) -> Option<i64> {
    for deployed in deployed_fleets(fleet_data) {
        if let Some(stat) = deployed.get(field).and_then(|values| values.get(ship_id)) {
            return Some(rounded_i64(stat));
        }
    }
    None
}

fn top_level_indexed_stat(fleet_data: &Value, field: &str, ship_id: &str) -> Option<i64> {
    let ids = fleet_data.get("ship_ids")?.as_array()?;
    let index = ids
        .iter()
        .position(|value| id_key(value).as_deref() == Some(ship_id))?;
    let values = fleet_data.get(field)?.as_array()?;
    values.get(index).map(rounded_i64)
}

fn known_side_for_ship(
    ship_id: &str,
    player_ids: &BTreeSet<String>,
    hostile_ids: &BTreeSet<String>,
) -> Option<String> {
    if player_ids.contains(ship_id) {
        Some("player".to_string())
    } else if hostile_ids.contains(ship_id) {
        Some("hostile".to_string())
    } else {
        None
    }
}

fn opposite_side(side: &str) -> String {
    if side == "player" {
        "hostile".to_string()
    } else {
        "player".to_string()
    }
}

fn is_synthetic_ship_id(ship_id: &str) -> bool {
    ship_id.starts_with('-')
}

fn canonical_ship_id_for_side(ship_id: &str, fleet_data: &Value) -> String {
    let side_ids = ordered_ship_ids_for_fleet_data(fleet_data);
    if side_ids.iter().any(|id| id == ship_id) {
        return ship_id.to_string();
    }
    if is_synthetic_ship_id(ship_id) && side_ids.len() == 1 {
        return side_ids[0].clone();
    }
    ship_id.to_string()
}

fn ship_ids_for_fleet_data(fleet_data: &Value) -> BTreeSet<String> {
    ordered_ship_ids_for_fleet_data(fleet_data)
        .into_iter()
        .collect()
}

fn ordered_ship_ids_for_fleet_data(fleet_data: &Value) -> Vec<String> {
    let mut ordered_ids = Vec::new();
    let mut seen = BTreeSet::new();
    if let Some(ids) = fleet_data.get("ship_ids").and_then(Value::as_array) {
        for id in ids {
            push_seen_id(&mut ordered_ids, &mut seen, id);
        }
    }
    for deployed in deployed_fleets(fleet_data) {
        if let Some(ids) = deployed.get("ship_ids").and_then(Value::as_array) {
            for id in ids {
                push_seen_id(&mut ordered_ids, &mut seen, id);
            }
        }
    }
    ordered_ids
}

fn push_seen_id(ordered_ids: &mut Vec<String>, seen: &mut BTreeSet<String>, value: &Value) {
    if let Some(id) = id_key(value) {
        if seen.insert(id.clone()) {
            ordered_ids.push(id);
        }
    }
}

fn looks_like_player_fleet_data(fleet_data: &Value) -> bool {
    if ordered_ship_ids_for_fleet_data(fleet_data)
        .iter()
        .any(|ship_id| ship_id != "0")
    {
        return true;
    }
    active_buff_count(fleet_data) > 0
}

fn active_buff_count(fleet_data: &Value) -> usize {
    deployed_fleets(fleet_data)
        .iter()
        .map(|deployed| {
            deployed
                .get("active_buffs")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0)
        })
        .sum()
}

fn deployed_fleets(fleet_data: &Value) -> Vec<&Value> {
    let mut deployed = Vec::new();
    if let Some(primary) = fleet_data
        .get("deployed_fleet")
        .filter(|value| value.is_object())
    {
        deployed.push(primary);
    }
    if let Some(fleets) = fleet_data.get("deployed_fleets").and_then(Value::as_object) {
        for fleet in fleets.values().filter(|value| value.is_object()) {
            if !deployed
                .iter()
                .any(|existing| std::ptr::eq(*existing, fleet))
            {
                deployed.push(fleet);
            }
        }
    }
    deployed
}

fn find_marker(log: &[Value], marker: i64, start_index: usize) -> Result<usize, String> {
    log.iter()
        .enumerate()
        .skip(start_index)
        .find_map(|(index, value)| (marker_value(value) == Some(marker)).then_some(index))
        .ok_or_else(|| format!("battle_log marker {marker} has no matching terminator"))
}

fn is_charge_attack(values: &[Value]) -> bool {
    values.len() >= 2 && marker_value(&values[1]) == Some(ATTACK_CHARGE)
}

fn marker_value(value: &Value) -> Option<i64> {
    integer_value(value)
}

fn integer_value(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number_to_i64(number),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn rounded_i64(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_u64().and_then(|value| i64::try_from(value).ok()))
            .unwrap_or_else(|| round_half_even(number.as_f64().unwrap_or(0.0))),
        Value::Bool(value) => i64::from(*value),
        Value::String(text) => text.parse::<f64>().map(round_half_even).unwrap_or(0),
        _ => 0,
    }
}

fn bool_value(value: &Value) -> bool {
    match value {
        Value::Bool(value) => *value,
        Value::Number(_) | Value::String(_) => rounded_i64(value) != 0,
        _ => false,
    }
}

fn number_value(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::Bool(value) => Some(f64::from(u8::from(*value))),
        Value::String(text) => text.parse().ok(),
        _ => None,
    }
}

fn id_key(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => number_id_key(number),
        Value::String(text) => Some(text.clone()),
        Value::Bool(value) => Some(i64::from(*value).to_string()),
        _ => None,
    }
}

fn number_id_key(number: &Number) -> Option<String> {
    if let Some(value) = number.as_i64() {
        return Some(value.to_string());
    }
    if let Some(value) = number.as_u64() {
        return Some(value.to_string());
    }
    let value = number.as_f64()?;
    if value.is_finite() && value.fract().abs() < 1e-9 {
        Some(format!("{:.0}", value))
    } else {
        Some(value.to_string())
    }
}

fn number_to_i64(number: &Number) -> Option<i64> {
    number
        .as_i64()
        .or_else(|| number.as_u64().and_then(|value| i64::try_from(value).ok()))
        .or_else(|| number.as_f64().map(round_half_even))
}

fn round_half_even(value: f64) -> i64 {
    if !value.is_finite() {
        return 0;
    }
    let floor = value.floor();
    let ceil = value.ceil();
    if (value - floor - 0.5).abs() < 1e-9 {
        let floor_i64 = floor as i64;
        if floor_i64 % 2 == 0 {
            floor_i64
        } else {
            ceil as i64
        }
    } else {
        value.round() as i64
    }
}
