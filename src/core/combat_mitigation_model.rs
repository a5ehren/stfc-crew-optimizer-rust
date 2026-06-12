use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::core::combat_model::{combat_triangle_mitigation, mitigation_component};
use crate::core::combat_modifiers::ModifierTotals;
use crate::core::combat_observations::{CombatObservation, CombatObservationShip};
use crate::core::combat_static_catalog::{CombatStaticShip, CombatStaticWeapon, HullType};
use crate::core::projection::{ProjectionBattleClass, ProjectionContext, ProjectionSide};

const EMBEDDED_SYNCED_LINEAR_MODEL: &str =
    include_str!("../static_catalog/mitigation.synced-linear.json");
const STARBASE_OFFICER_STAT_ALL_RATING_BUFF_ID: &str = "660954013";
const OFFICER_STAT_ALL_MODIFIER_CODE: &str = "59";
const STARBASE_OFFICER_STAT_ALL_RATING_FALLBACK_MULTIPLIER: f64 = 5.0;

const CORE_STAT_THRESHOLDS: &[(f64, f64)] = &[
    (20.0, 0.1),
    (40.0, 0.2),
    (65.0, 0.3),
    (90.0, 0.4),
    (120.0, 0.5),
    (160.0, 0.6),
    (220.0, 0.7),
    (300.0, 0.8),
    (400.0, 0.9),
    (600.0, 1.0),
];

#[derive(Debug, Clone, Deserialize)]
struct SyncedLinearModel {
    #[serde(default)]
    attacker_hull_labels: BTreeSet<String>,
    #[serde(default)]
    defender_hull_labels: BTreeSet<String>,
    #[serde(default)]
    coefficients: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Copy)]
struct TriangleStats {
    accuracy: f64,
    armor_piercing: f64,
    shield_piercing: f64,
    dodge: f64,
    armor_plating: f64,
    shield_absorption: f64,
}

#[derive(Debug, Clone, Copy)]
struct TriangleFeatures {
    prediction: f64,
    armor_component: f64,
    shield_component: f64,
    dodge_component: f64,
    armor_stat_ratio: f64,
    shield_stat_ratio: f64,
    dodge_stat_ratio: f64,
}

pub fn predict_synced_standard_mitigation(
    row: &CombatObservation,
    static_attacker: &CombatStaticShip,
    static_defender: &CombatStaticShip,
    weapon: &CombatStaticWeapon,
    attacker_modifiers: ModifierTotals,
    defender_modifiers: ModifierTotals,
    player_profile_modifiers: ModifierTotals,
    context: ProjectionContext,
) -> Option<f64> {
    if context.battle_class == ProjectionBattleClass::WaveDefense
        && context.attacker_side == ProjectionSide::Hostile
        && context.defender_side == ProjectionSide::Player
    {
        return None;
    }
    if static_attacker.hull.id.parse::<u64>().is_err()
        || static_defender.hull.id.parse::<u64>().is_err()
    {
        return None;
    }

    let model = synced_linear_model()?;
    let features = synced_linear_features(
        row,
        static_attacker,
        static_defender,
        weapon,
        attacker_modifiers,
        defender_modifiers,
        player_profile_modifiers,
        context,
    );
    let value = features.iter().fold(0.0, |total, (name, feature)| {
        total + model.coefficients.get(name).copied().unwrap_or(0.0) * feature
    });
    Some(value.clamp(0.0, 0.95))
}

pub fn predict_static_player_max_mitigation(
    row: &CombatObservation,
    static_attacker: &CombatStaticShip,
    static_defender: &CombatStaticShip,
    weapon: &CombatStaticWeapon,
    attacker_modifiers: ModifierTotals,
    defender_modifiers: ModifierTotals,
    player_profile_modifiers: ModifierTotals,
    _context: ProjectionContext,
) -> f64 {
    static_player_max_buff_triangle_features(
        row,
        static_attacker,
        static_defender,
        weapon,
        attacker_modifiers,
        defender_modifiers,
        player_profile_modifiers,
    )
    .prediction
}

fn synced_linear_model() -> Option<&'static SyncedLinearModel> {
    static MODEL: OnceLock<Option<SyncedLinearModel>> = OnceLock::new();
    MODEL
        .get_or_init(|| serde_json::from_str(EMBEDDED_SYNCED_LINEAR_MODEL).ok())
        .as_ref()
}

fn synced_linear_features(
    row: &CombatObservation,
    static_attacker: &CombatStaticShip,
    static_defender: &CombatStaticShip,
    weapon: &CombatStaticWeapon,
    attacker_modifiers: ModifierTotals,
    defender_modifiers: ModifierTotals,
    player_profile_modifiers: ModifierTotals,
    context: ProjectionContext,
) -> BTreeMap<String, f64> {
    let model = synced_linear_model();
    let triangle = static_player_max_buff_triangle_features(
        row,
        static_attacker,
        static_defender,
        weapon,
        attacker_modifiers,
        defender_modifiers,
        player_profile_modifiers,
    );
    let mut features = BTreeMap::new();
    features.insert("intercept".to_string(), 1.0);
    features.insert("base_prediction".to_string(), triangle.prediction);
    features.insert(
        "base_prediction_squared".to_string(),
        triangle.prediction * triangle.prediction,
    );
    features.insert(
        "shield_active_before_shot".to_string(),
        flag(row.observed.damage.shield + row.observed.remaining.shield > 0),
    );
    add_indicator(
        &mut features,
        "battle_class",
        battle_class_label(context.battle_class),
    );
    add_indicator(
        &mut features,
        "battle_type",
        row.battle_type
            .map(|battle_type| battle_type.to_string())
            .unwrap_or_else(|| "unknown".to_string()),
    );
    add_indicator(&mut features, "attacker_side", row.attacker_side.as_str());
    add_indicator(&mut features, "defender_side", row.defender_side.as_str());
    add_indicator(
        &mut features,
        "attacker_hull_type",
        hull_type_label(static_attacker.hull.hull_type),
    );
    add_indicator(
        &mut features,
        "defender_hull_type",
        hull_type_label(static_defender.hull.hull_type),
    );
    add_indicator(
        &mut features,
        "attacker_hull",
        supported_hull_label(
            &hull_label(static_attacker),
            model.map(|model| &model.attacker_hull_labels),
        ),
    );
    add_indicator(
        &mut features,
        "defender_hull",
        supported_hull_label(
            &hull_label(static_defender),
            model.map(|model| &model.defender_hull_labels),
        ),
    );

    let attacker_shot_count_modifier = attacker_modifiers.shot_count;
    let defender_shot_count_modifier = defender_modifiers.shot_count;
    features.insert("weapon_shots".to_string(), weapon.shots);
    features.insert(
        "weapon_shots_log".to_string(),
        weapon.shots.max(0.0).ln_1p(),
    );
    features.insert(
        "chain_shot_battle_type".to_string(),
        flag(matches!(row.battle_type, Some(15 | 16))),
    );
    features.insert(
        "attacker_shot_count_modifier".to_string(),
        attacker_shot_count_modifier,
    );
    features.insert(
        "defender_shot_count_modifier".to_string(),
        defender_shot_count_modifier,
    );
    features.insert(
        "shot_count_modifier_present".to_string(),
        flag(attacker_shot_count_modifier != 0.0 || defender_shot_count_modifier != 0.0),
    );
    if attacker_shot_count_modifier != 0.0 {
        add_indicator(
            &mut features,
            "attacker_shot_count_modifier_value",
            report_number(attacker_shot_count_modifier),
        );
    }
    if defender_shot_count_modifier != 0.0 {
        add_indicator(
            &mut features,
            "defender_shot_count_modifier_value",
            report_number(defender_shot_count_modifier),
        );
    }

    features.insert("armor_component".to_string(), triangle.armor_component);
    features.insert("shield_component".to_string(), triangle.shield_component);
    features.insert("dodge_component".to_string(), triangle.dodge_component);
    features.insert("armor_stat_ratio".to_string(), triangle.armor_stat_ratio);
    features.insert("shield_stat_ratio".to_string(), triangle.shield_stat_ratio);
    features.insert("dodge_stat_ratio".to_string(), triangle.dodge_stat_ratio);
    features
}

fn static_player_max_buff_triangle_features(
    row: &CombatObservation,
    static_attacker: &CombatStaticShip,
    static_defender: &CombatStaticShip,
    weapon: &CombatStaticWeapon,
    attacker_modifiers: ModifierTotals,
    defender_modifiers: ModifierTotals,
    player_profile_modifiers: ModifierTotals,
) -> TriangleFeatures {
    let mut stats = TriangleStats {
        accuracy: weapon_max_accuracy(static_attacker),
        armor_piercing: weapon_max_penetration(static_attacker),
        shield_piercing: weapon_max_modulation(static_attacker),
        dodge: static_defender.base.dodge,
        armor_plating: static_defender.base.armor_plating,
        shield_absorption: static_defender.base.shield_absorption,
    };

    if row.defender_side == "player" && uses_player_defender_client_lookup(&static_defender.hull.id)
    {
        if let Some(lookup) = static_defender.client_ship_lookup_base {
            stats.dodge = lookup.dodge;
            stats.armor_plating = lookup.armor_plating;
            stats.shield_absorption = lookup.shield_absorption;
        }
    }

    if row.attacker_side == "player" {
        apply_player_attacker_triangle_modifiers(&mut stats, &row.attacker, attacker_modifiers);
    }
    if row.defender_side == "player" {
        apply_player_defender_triangle_modifiers(
            &mut stats,
            &row.defender,
            combine_player_triangle_modifiers(defender_modifiers, player_profile_modifiers),
        );
    }
    if row.attacker_side == "hostile" {
        stats.accuracy = weapon.accuracy;
        stats.armor_piercing = weapon.penetration;
        stats.shield_piercing = weapon.modulation;
    }

    let prediction = combat_triangle_mitigation(
        stats.armor_plating,
        stats.shield_absorption,
        stats.dodge,
        stats.armor_piercing,
        stats.shield_piercing,
        stats.accuracy,
        python_formula_hull_type(static_defender.hull.hull_type),
    );
    TriangleFeatures {
        prediction,
        armor_component: mitigation_component(stats.armor_plating, stats.armor_piercing),
        shield_component: mitigation_component(stats.shield_absorption, stats.shield_piercing),
        dodge_component: mitigation_component(stats.dodge, stats.accuracy),
        armor_stat_ratio: stat_ratio(stats.armor_plating, stats.armor_piercing),
        shield_stat_ratio: stat_ratio(stats.shield_absorption, stats.shield_piercing),
        dodge_stat_ratio: stat_ratio(stats.dodge, stats.accuracy),
    }
}

fn uses_player_defender_client_lookup(hull_id: &str) -> bool {
    matches!(hull_id, "2016654425" | "3803001941")
}

fn combine_player_triangle_modifiers(
    battle_modifiers: ModifierTotals,
    profile_modifiers: ModifierTotals,
) -> ModifierTotals {
    ModifierTotals {
        accuracy: battle_modifiers.accuracy + profile_modifiers.accuracy,
        armor_piercing: battle_modifiers.armor_piercing + profile_modifiers.armor_piercing,
        shield_piercing: battle_modifiers.shield_piercing + profile_modifiers.shield_piercing,
        all_piercing: battle_modifiers.all_piercing + profile_modifiers.all_piercing,
        dodge: battle_modifiers.dodge + profile_modifiers.dodge,
        armor: battle_modifiers.armor + profile_modifiers.armor,
        shield: battle_modifiers.shield + profile_modifiers.shield,
        all_defense: battle_modifiers.all_defense + profile_modifiers.all_defense,
        ..battle_modifiers
    }
}

fn apply_player_attacker_triangle_modifiers(
    stats: &mut TriangleStats,
    ship: &CombatObservationShip,
    modifiers: ModifierTotals,
) {
    let attack_core = core_stat_threshold_bonus(
        captured_fleet_stat(ship, "56")
            + captured_fleet_stat(ship, "59")
            + modifiers.officer_attack
            + modifiers.officer_all,
    );
    stats.accuracy *= 1.0 + modifiers.accuracy + modifiers.all_piercing + attack_core;
    stats.armor_piercing *= 1.0 + modifiers.armor_piercing + modifiers.all_piercing + attack_core;
    stats.shield_piercing *= 1.0 + modifiers.shield_piercing + modifiers.all_piercing + attack_core;

    let offense_rating = captured_fleet_rating(ship, "offense_rating");
    if offense_rating != 0.0 && captured_fleet_stat(ship, "59") != 0.0 {
        stats.shield_piercing += offense_rating * officer_stat_all_rating_multiplier(ship);
    }
}

fn apply_player_defender_triangle_modifiers(
    stats: &mut TriangleStats,
    ship: &CombatObservationShip,
    modifiers: ModifierTotals,
) {
    let defense_core = core_stat_threshold_bonus(
        captured_fleet_stat(ship, "57")
            + captured_fleet_stat(ship, "59")
            + modifiers.officer_defense
            + modifiers.officer_all,
    );
    stats.dodge *= 1.0 + modifiers.dodge + modifiers.all_defense + defense_core;
    stats.armor_plating *= 1.0 + modifiers.armor + modifiers.all_defense + defense_core;
    stats.shield_absorption *= 1.0 + modifiers.shield + modifiers.all_defense + defense_core;

    let defense_rating = captured_fleet_rating(ship, "defense_rating");
    if defense_rating != 0.0 && captured_fleet_stat(ship, "59") != 0.0 {
        let additive = defense_rating * officer_stat_all_rating_multiplier(ship);
        stats.armor_plating += additive;
        stats.shield_absorption += additive;
    }
}

fn officer_stat_all_rating_multiplier(ship: &CombatObservationShip) -> f64 {
    ship.resolved_modifier_rows
        .iter()
        .find_map(|row| {
            if row.buff_id != STARBASE_OFFICER_STAT_ALL_RATING_BUFF_ID
                || row.modifier_code.as_deref() != Some(OFFICER_STAT_ALL_MODIFIER_CODE)
                || row.source_type.as_deref() != Some("starbase")
                || row.selected_ranked_value <= 0.0
            {
                return None;
            }
            if !optional_field_matches(row.buff_operation.as_deref(), "BUFFOPERATION_MULTIPLYADD")
                || !optional_field_matches(row.target_code.as_deref(), "5")
                || !optional_field_matches(row.trigger_code.as_deref(), "24")
            {
                return None;
            }
            Some(row.selected_ranked_value)
        })
        .unwrap_or(STARBASE_OFFICER_STAT_ALL_RATING_FALLBACK_MULTIPLIER)
}

fn optional_field_matches(value: Option<&str>, expected: &str) -> bool {
    value.is_none_or(|value| value == expected)
}

fn weapon_max_accuracy(ship: &CombatStaticShip) -> f64 {
    weapon_average(ship, |weapon| weapon.accuracy)
}

fn weapon_max_penetration(ship: &CombatStaticShip) -> f64 {
    weapon_average(ship, |weapon| weapon.penetration)
}

fn weapon_max_modulation(ship: &CombatStaticShip) -> f64 {
    weapon_average(ship, |weapon| weapon.modulation)
}

fn weapon_average(ship: &CombatStaticShip, value: impl Fn(&CombatStaticWeapon) -> f64) -> f64 {
    if ship.weapons.is_empty() {
        return 0.0;
    }
    ship.weapons.iter().map(value).sum::<f64>() / ship.weapons.len() as f64
}

fn core_stat_threshold_bonus(total: f64) -> f64 {
    CORE_STAT_THRESHOLDS
        .iter()
        .rev()
        .find_map(|(threshold, bonus)| (total >= *threshold).then_some(*bonus))
        .unwrap_or(0.0)
}

fn captured_fleet_stat(ship: &CombatObservationShip, code: &str) -> f64 {
    ship.captured_fleet_stats.get(code).copied().unwrap_or(0.0)
}

fn captured_fleet_rating(ship: &CombatObservationShip, code: &str) -> f64 {
    ship.captured_fleet_ratings
        .get(code)
        .copied()
        .unwrap_or(0.0)
}

fn battle_class_label(battle_class: ProjectionBattleClass) -> &'static str {
    match battle_class {
        ProjectionBattleClass::StandardHostile => "standard_hostile",
        ProjectionBattleClass::WaveDefense => "wave_defense",
        ProjectionBattleClass::Armada => "armada",
        ProjectionBattleClass::Other => "other",
    }
}

fn hull_type_label(hull_type: HullType) -> &'static str {
    match python_formula_hull_type(hull_type) {
        HullType::Armada => "HULLTYPE_ARMADATARGET",
        HullType::Battleship => "HULLTYPE_BATTLESHIP",
        HullType::Destroyer => "HULLTYPE_DESTROYER",
        HullType::Explorer => "HULLTYPE_EXPLORER",
        HullType::Interceptor => "HULLTYPE_INTERCEPTOR",
        HullType::Survey => "HULLTYPE_SURVEY",
        HullType::Station => "HULLTYPE_STATION",
        HullType::Unknown => "unknown",
    }
}

fn battle_type_label_for_projection(context: ProjectionContext) -> &'static str {
    // Only apply the battle_type indicator when the player is attacking (outgoing direction).
    // The model learned battle_type from individual attack rows; its coefficient averages over
    // both attack directions. For the incoming direction (hostile attacking player), applying
    // battle_type=15 (-0.284) would incorrectly reduce player defense, while the game actually
    // grants near-100% player protection in type-15 event battles.
    if context.attacker_side != ProjectionSide::Player {
        return "unknown";
    }
    // Use the raw battle_type when available (e.g. from the replay path).
    // Fall back to a battle_class-derived default to avoid the train/serve "unknown" skew.
    match context.battle_type {
        Some(2) => "2",
        Some(3) => "3",
        Some(5) => "5",
        Some(6) => "6",
        Some(8) => "8",
        Some(13) => "13",
        Some(15) => "15",
        // When battle_type is not set, derive from battle_class so the model's class-level
        // indicators still apply rather than defaulting to zero-contribution "unknown".
        None => match context.battle_class {
            ProjectionBattleClass::StandardHostile => "2",
            ProjectionBattleClass::WaveDefense => "5",
            ProjectionBattleClass::Armada => "8",
            ProjectionBattleClass::Other => "unknown",
        },
        _ => "unknown",
    }
}

fn python_formula_hull_type(hull_type: HullType) -> HullType {
    // The Python static rows used to train the synced-linear model keep current
    // Interceptor hulls as unknown; Rust infers them from names for catalog
    // resolution. Use the Python label here so the learned coefficients line up.
    if hull_type == HullType::Interceptor {
        HullType::Unknown
    } else {
        hull_type
    }
}

fn hull_label(ship: &CombatStaticShip) -> String {
    format!("{}:{}", ship.hull.id, ship.hull.name)
}

fn supported_hull_label<'a>(label: &'a str, supported: Option<&BTreeSet<String>>) -> &'a str {
    if supported.is_some_and(|supported| supported.contains(label)) {
        label
    } else {
        "rare"
    }
}

fn add_indicator(features: &mut BTreeMap<String, f64>, prefix: &str, value: impl AsRef<str>) {
    features.insert(format!("{prefix}={}", value.as_ref()), 1.0);
}

fn flag(value: bool) -> f64 {
    if value {
        1.0
    } else {
        0.0
    }
}

fn stat_ratio(defense: f64, piercing: f64) -> f64 {
    let denominator = defense + piercing;
    if denominator == 0.0 {
        0.0
    } else {
        defense / denominator
    }
}

fn report_number(value: f64) -> String {
    if (value.fract()).abs() < 1e-9 {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

// --- New functions for projection context without CombatObservation ---

pub fn predict_synced_standard_mitigation_for_projection(
    static_attacker: &CombatStaticShip,
    static_defender: &CombatStaticShip,
    weapon: &CombatStaticWeapon,
    attacker_modifiers: ModifierTotals,
    defender_modifiers: ModifierTotals,
    context: ProjectionContext,
) -> Option<f64> {
    if context.battle_class == ProjectionBattleClass::WaveDefense
        && context.attacker_side == ProjectionSide::Hostile
        && context.defender_side == ProjectionSide::Player
    {
        return None;
    }
    if static_attacker.hull.id.parse::<u64>().is_err()
        || static_defender.hull.id.parse::<u64>().is_err()
    {
        return None;
    }

    let model = synced_linear_model()?;
    let features = synced_linear_features_for_projection(
        static_attacker,
        static_defender,
        weapon,
        attacker_modifiers,
        defender_modifiers,
        context,
    );
    let value = features.iter().fold(0.0, |total, (name, feature)| {
        total + model.coefficients.get(name).copied().unwrap_or(0.0) * feature
    });
    Some(value.clamp(0.0, 0.95))
}

fn synced_linear_features_for_projection(
    static_attacker: &CombatStaticShip,
    static_defender: &CombatStaticShip,
    weapon: &CombatStaticWeapon,
    attacker_modifiers: ModifierTotals,
    defender_modifiers: ModifierTotals,
    context: ProjectionContext,
) -> BTreeMap<String, f64> {
    let model = synced_linear_model();
    let triangle = static_player_max_buff_triangle_features_for_projection(
        static_attacker,
        static_defender,
        weapon,
        attacker_modifiers,
        defender_modifiers,
        context,
    );
    let mut features = BTreeMap::new();
    features.insert("intercept".to_string(), 1.0);
    features.insert("base_prediction".to_string(), triangle.prediction);
    features.insert(
        "base_prediction_squared".to_string(),
        triangle.prediction * triangle.prediction,
    );
    // shield_active_before_shot: assume true for projection (conservative)
    features.insert("shield_active_before_shot".to_string(), 1.0);
    add_indicator(
        &mut features,
        "battle_class",
        battle_class_label(context.battle_class),
    );
    add_indicator(
        &mut features,
        "battle_type",
        battle_type_label_for_projection(context),
    );
    add_indicator(
        &mut features,
        "attacker_side",
        context.attacker_side.as_str(),
    );
    add_indicator(
        &mut features,
        "defender_side",
        context.defender_side.as_str(),
    );
    add_indicator(
        &mut features,
        "attacker_hull_type",
        hull_type_label(static_attacker.hull.hull_type),
    );
    add_indicator(
        &mut features,
        "defender_hull_type",
        hull_type_label(static_defender.hull.hull_type),
    );
    add_indicator(
        &mut features,
        "attacker_hull",
        supported_hull_label(
            &hull_label(static_attacker),
            model.map(|model| &model.attacker_hull_labels),
        ),
    );
    add_indicator(
        &mut features,
        "defender_hull",
        supported_hull_label(
            &hull_label(static_defender),
            model.map(|model| &model.defender_hull_labels),
        ),
    );

    let attacker_shot_count_modifier = attacker_modifiers.shot_count;
    let defender_shot_count_modifier = defender_modifiers.shot_count;
    features.insert("weapon_shots".to_string(), weapon.shots);
    features.insert(
        "weapon_shots_log".to_string(),
        weapon.shots.max(0.0).ln_1p(),
    );
    features.insert("chain_shot_battle_type".to_string(), 0.0);
    features.insert(
        "attacker_shot_count_modifier".to_string(),
        attacker_shot_count_modifier,
    );
    features.insert(
        "defender_shot_count_modifier".to_string(),
        defender_shot_count_modifier,
    );
    features.insert(
        "shot_count_modifier_present".to_string(),
        if attacker_shot_count_modifier != 0.0 || defender_shot_count_modifier != 0.0 {
            1.0
        } else {
            0.0
        },
    );
    if attacker_shot_count_modifier != 0.0 {
        add_indicator(
            &mut features,
            "attacker_shot_count_modifier_value",
            report_number(attacker_shot_count_modifier),
        );
    }
    if defender_shot_count_modifier != 0.0 {
        add_indicator(
            &mut features,
            "defender_shot_count_modifier_value",
            report_number(defender_shot_count_modifier),
        );
    }

    features.insert("armor_component".to_string(), triangle.armor_component);
    features.insert("shield_component".to_string(), triangle.shield_component);
    features.insert("dodge_component".to_string(), triangle.dodge_component);
    features.insert("armor_stat_ratio".to_string(), triangle.armor_stat_ratio);
    features.insert("shield_stat_ratio".to_string(), triangle.shield_stat_ratio);
    features.insert("dodge_stat_ratio".to_string(), triangle.dodge_stat_ratio);
    features
}

fn static_player_max_buff_triangle_features_for_projection(
    static_attacker: &CombatStaticShip,
    static_defender: &CombatStaticShip,
    weapon: &CombatStaticWeapon,
    attacker_modifiers: ModifierTotals,
    defender_modifiers: ModifierTotals,
    context: ProjectionContext,
) -> TriangleFeatures {
    let mut stats = TriangleStats {
        accuracy: weapon_max_accuracy(static_attacker),
        armor_piercing: weapon_max_penetration(static_attacker),
        shield_piercing: weapon_max_modulation(static_attacker),
        dodge: static_defender.base.dodge,
        armor_plating: static_defender.base.armor_plating,
        shield_absorption: static_defender.base.shield_absorption,
    };

    // Use client_ship_stat_lookup defense stats for hostile defenders when available.
    // Component-based stats accumulate raw catalog values that can be anomalously large
    // (e.g. Mirror Universe L55 Destroyer catalog dodge = 3.54M, client lookup = 76K),
    // driving the triangle base_prediction toward 1.0 and making the model output
    // systematically wrong. The client lookup gives level-calibrated stats that better
    // represent actual in-game combat behavior.
    if context.defender_side == ProjectionSide::Hostile {
        if let Some(lookup) = static_defender.client_ship_lookup_base {
            if lookup.dodge > 0.0 {
                stats.dodge = lookup.dodge;
            }
            if lookup.armor_plating > 0.0 {
                stats.armor_plating = lookup.armor_plating;
            }
            if lookup.shield_absorption > 0.0 {
                stats.shield_absorption = lookup.shield_absorption;
            }
        }
    }

    // Check for client lookup hulls (Franklin 2.0, Vidar 2)
    if context.defender_side == ProjectionSide::Player
        && uses_player_defender_client_lookup(&static_defender.hull.id)
    {
        if let Some(lookup) = static_defender.client_ship_lookup_base {
            stats.dodge = lookup.dodge;
            stats.armor_plating = lookup.armor_plating;
            stats.shield_absorption = lookup.shield_absorption;
        }
    }

    if context.attacker_side == ProjectionSide::Player {
        apply_player_attacker_triangle_modifiers_for_projection(
            &mut stats,
            static_attacker,
            attacker_modifiers,
        );
    }
    if context.defender_side == ProjectionSide::Player {
        apply_player_defender_triangle_modifiers_for_projection(
            &mut stats,
            static_defender,
            defender_modifiers,
        );
    }
    if context.attacker_side == ProjectionSide::Hostile {
        stats.accuracy = weapon.accuracy;
        stats.armor_piercing = weapon.penetration;
        stats.shield_piercing = weapon.modulation;
    }

    let prediction = combat_triangle_mitigation(
        stats.armor_plating,
        stats.shield_absorption,
        stats.dodge,
        stats.armor_piercing,
        stats.shield_piercing,
        stats.accuracy,
        python_formula_hull_type(static_defender.hull.hull_type),
    );
    TriangleFeatures {
        prediction,
        armor_component: mitigation_component(stats.armor_plating, stats.armor_piercing),
        shield_component: mitigation_component(stats.shield_absorption, stats.shield_piercing),
        dodge_component: mitigation_component(stats.dodge, stats.accuracy),
        armor_stat_ratio: stat_ratio(stats.armor_plating, stats.armor_piercing),
        shield_stat_ratio: stat_ratio(stats.shield_absorption, stats.shield_piercing),
        dodge_stat_ratio: stat_ratio(stats.dodge, stats.accuracy),
    }
}

fn apply_player_attacker_triangle_modifiers_for_projection(
    stats: &mut TriangleStats,
    static_attacker: &CombatStaticShip,
    attacker_modifiers: ModifierTotals,
) {
    let attack_core = core_stat_threshold_bonus(
        attacker_modifiers.officer_attack + attacker_modifiers.officer_all,
    );
    stats.accuracy *=
        1.0 + attacker_modifiers.accuracy + attacker_modifiers.all_piercing + attack_core;
    stats.armor_piercing *=
        1.0 + attacker_modifiers.armor_piercing + attacker_modifiers.all_piercing + attack_core;
    stats.shield_piercing *=
        1.0 + attacker_modifiers.shield_piercing + attacker_modifiers.all_piercing + attack_core;

    // The training path boosts shield_piercing by offense_rating × starbase_multiplier. We don't
    // have the captured offense_rating in a synced-input projection, so we estimate it from weapon
    // stats via a power-law fit calibrated against 239 observed battles:
    //   offense_rating ≈ total_weapon_damage^0.8169 × 50.08
    // The resulting boost (~10.5M at median) dominates base piercing (~19K) by ~566×, driving the
    // shield mitigation component toward its floor — matching real observed outgoing mitigation.
    let estimated_offense_rating = estimate_offense_rating_from_weapons(static_attacker);
    stats.shield_piercing +=
        estimated_offense_rating * STARBASE_OFFICER_STAT_ALL_RATING_FALLBACK_MULTIPLIER;
}

fn estimate_offense_rating_from_weapons(ship: &CombatStaticShip) -> f64 {
    let total_dmg: f64 = ship
        .weapons
        .iter()
        .map(|w| (w.minimum_damage + w.maximum_damage) / 2.0 * w.shots.max(1.0))
        .sum();
    if total_dmg <= 0.0 {
        return 0.0;
    }
    // Fit: log(offense_rating) = 0.8169 * log(total_weapon_dmg) + 3.9136
    // Equivalent: offense_rating ≈ total_dmg^0.8169 * exp(3.9136) ≈ total_dmg^0.8169 * 50.08
    total_dmg.powf(0.8169) * 50.08
}

fn apply_player_defender_triangle_modifiers_for_projection(
    stats: &mut TriangleStats,
    _static_defender: &CombatStaticShip,
    defender_modifiers: ModifierTotals,
) {
    let defense_core = core_stat_threshold_bonus(
        defender_modifiers.officer_defense + defender_modifiers.officer_all,
    );
    stats.dodge *= 1.0 + defender_modifiers.dodge + defender_modifiers.all_defense + defense_core;
    stats.armor_plating *=
        1.0 + defender_modifiers.armor + defender_modifiers.all_defense + defense_core;
    stats.shield_absorption *=
        1.0 + defender_modifiers.shield + defender_modifiers.all_defense + defense_core;
    // We don't have defense_rating without CombatObservation
}
