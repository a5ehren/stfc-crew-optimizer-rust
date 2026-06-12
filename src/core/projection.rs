use serde::{Deserialize, Serialize};

use crate::core::combat_mitigation_model::predict_synced_standard_mitigation_for_projection;
use crate::core::combat_model::{
    apply_shield_allocation, checked_round_to_i64, combat_triangle_mitigation, ensure_finite,
    weapon_expected_raw_damage_from_stats, CombatMathError,
};
use crate::core::combat_modifiers::ModifierTotals;
use crate::core::combat_static_catalog::HullType;
use crate::core::combat_static_catalog::{CombatBaseStats, CombatStaticShip, CombatStaticWeapon};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatState {
    pub hull: i64,
    pub shield: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectionRound {
    pub round: u32,
    pub weapon_id: String,
    pub raw_damage: i64,
    pub mitigation: f64,
    pub mitigated_damage: i64,
    #[serde(default)]
    pub isolytic_damage: i64,
    #[serde(default)]
    pub apex_mitigated_damage: i64,
    #[serde(default)]
    pub post_apex_damage: i64,
    pub shield_damage: i64,
    pub hull_damage: i64,
    pub defender_before: CombatState,
    pub defender_after: CombatState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectionReport {
    pub formula: String,
    pub attacker_hull: String,
    pub defender_hull: String,
    pub defender_initial: CombatState,
    pub defender_final: CombatState,
    pub rounds: Vec<ProjectionRound>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectionBattleClass {
    #[default]
    Other,
    StandardHostile,
    WaveDefense,
    Armada,
}

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum ProjectionSide {
    Player,
    Hostile,
    #[default]
    Other,
}

impl ProjectionSide {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProjectionSide::Player => "player",
            ProjectionSide::Hostile => "hostile",
            ProjectionSide::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectionContext {
    pub battle_class: ProjectionBattleClass,
    pub attacker_side: ProjectionSide,
    pub defender_side: ProjectionSide,
    /// Raw battle_type from the journal (e.g. 2=standard hostile, 15=event).
    /// When Some, used by the mitigation model's battle_type indicator instead of a
    /// battle_class-derived default. Leave None when not known (optimizer path).
    #[serde(default)]
    pub battle_type: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectionRequest {
    pub attacker: CombatStaticShip,
    pub defender: CombatStaticShip,
    pub attacker_modifiers: ModifierTotals,
    pub defender_modifiers: ModifierTotals,
    pub max_rounds: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectionAttackRequest {
    pub attacker: CombatStaticShip,
    pub defender: CombatStaticShip,
    pub attacker_modifiers: ModifierTotals,
    pub defender_modifiers: ModifierTotals,
    pub defender_before: CombatState,
    pub weapon_id: String,
    pub round: u32,
    pub observed_critical: Option<bool>,
    pub attacker_captured_crit_modifier: Option<f64>,
    pub attacker_static_damage_bonus_applied: bool,
    pub attacker_hyperthermic_decay_applied: bool,
    pub standard_mitigation_override: Option<f64>,
    pub isolytic_cascade_bonus: f64,
    pub isolytic_damage_multiplier_override: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct PreparedWeapon<'a> {
    weapon: &'a CombatStaticWeapon,
    raw_damage: i64,
    mitigated_damage: i64,
    isolytic_damage: i64,
    apex_mitigated_damage: i64,
    post_apex_damage: i64,
}

pub fn project_single_target(
    request: ProjectionRequest,
) -> Result<ProjectionReport, ProjectionError> {
    project_single_target_with_context(request, ProjectionContext::default())
}

pub fn project_single_target_with_context(
    request: ProjectionRequest,
    context: ProjectionContext,
) -> Result<ProjectionReport, ProjectionError> {
    ensure_supported_hull_type("attacker", &request.attacker)?;
    ensure_supported_hull_type("defender", &request.defender)?;
    if request.attacker.weapons.is_empty() {
        return Err(ProjectionError::NoAttackerWeapons);
    }

    let attacker_stats = apply_attacker_modifiers(&request.attacker, request.attacker_modifiers)?;
    let defender_stats = apply_defender_modifiers(&request.defender, request.defender_modifiers)?;
    let base_mitigation = combat_triangle_mitigation(
        defender_stats.armor_plating,
        defender_stats.shield_absorption,
        defender_stats.dodge,
        attacker_stats.armor_piercing,
        attacker_stats.shield_piercing,
        attacker_stats.accuracy,
        request.defender.hull.hull_type,
    );
    // Prefer the trained synced-linear mitigation model (matches Python parity);
    // fall back to the base combat triangle + contextual surface overrides.
    let mitigation = request
        .attacker
        .weapons
        .first()
        .and_then(|weapon| {
            predict_synced_standard_mitigation_for_projection(
                &request.attacker,
                &request.defender,
                weapon,
                request.attacker_modifiers,
                request.defender_modifiers,
                context,
            )
        })
        .unwrap_or_else(|| {
            contextual_standard_mitigation(
                base_mitigation,
                &request.attacker.hull.name,
                &request.defender.hull.name,
                context,
            )
        });
    let shield_mitigation = effective_shield_mitigation(
        request.defender.base.shield_mitigation,
        request.defender_modifiers,
    )?;
    let prepared_weapons = prepare_weapons(
        &request.attacker.weapons,
        request.attacker_modifiers,
        request.defender_modifiers,
        attack_core_damage_bonus(&request.attacker, request.attacker_modifiers),
        context,
        !request.attacker.hull.ship_bonus_ids.is_empty(),
        false,
        false,
        &request.attacker.hull.name,
        &request.defender.hull.name,
        mitigation,
        None,
        None,
        0.0,
        None,
    )?;
    let mut defender_state = combat_state(&request.defender, request.defender_modifiers)?;
    let initial = defender_state;
    let mut rounds = Vec::new();

    for round in 1..=request.max_rounds {
        for prepared in &prepared_weapons {
            if !weapon_fires_on_round(prepared.weapon, round) {
                continue;
            }

            let before = defender_state;
            let allocation = apply_shield_allocation(
                prepared.post_apex_damage,
                shield_mitigation,
                defender_state.shield,
            );

            defender_state = CombatState {
                shield: allocation.remaining_shield,
                hull: (defender_state.hull - allocation.hull).max(0),
            };
            rounds.push(ProjectionRound {
                round,
                weapon_id: prepared.weapon.id.clone(),
                raw_damage: prepared.raw_damage,
                mitigation,
                mitigated_damage: prepared.mitigated_damage,
                isolytic_damage: prepared.isolytic_damage,
                apex_mitigated_damage: prepared.apex_mitigated_damage,
                post_apex_damage: prepared.post_apex_damage,
                shield_damage: allocation.shield,
                hull_damage: allocation.hull,
                defender_before: before,
                defender_after: defender_state,
            });

            if defender_state.hull == 0 {
                break;
            }
        }

        if defender_state.hull == 0 {
            break;
        }
    }

    Ok(ProjectionReport {
        formula: "static_live_profile_combat_triangle_iso_apex_context_v2".to_string(),
        attacker_hull: request.attacker.hull.id,
        defender_hull: request.defender.hull.id,
        defender_initial: initial,
        defender_final: defender_state,
        rounds,
    })
}

pub fn project_single_attack_with_context(
    request: ProjectionAttackRequest,
    context: ProjectionContext,
) -> Result<ProjectionRound, ProjectionError> {
    ensure_supported_hull_type("attacker", &request.attacker)?;
    ensure_supported_hull_type("defender", &request.defender)?;
    if request.attacker.weapons.is_empty() {
        return Err(ProjectionError::NoAttackerWeapons);
    }

    let attacker_stats = apply_attacker_modifiers(&request.attacker, request.attacker_modifiers)?;
    let defender_stats = apply_defender_modifiers(&request.defender, request.defender_modifiers)?;
    let mitigation = combat_triangle_mitigation(
        defender_stats.armor_plating,
        defender_stats.shield_absorption,
        defender_stats.dodge,
        attacker_stats.armor_piercing,
        attacker_stats.shield_piercing,
        attacker_stats.accuracy,
        request.defender.hull.hull_type,
    );
    let mitigation = request.standard_mitigation_override.unwrap_or_else(|| {
        contextual_standard_mitigation(
            mitigation,
            &request.attacker.hull.name,
            &request.defender.hull.name,
            context,
        )
    });
    let shield_mitigation = effective_shield_mitigation(
        request.defender.base.shield_mitigation,
        request.defender_modifiers,
    )?;
    let prepared_weapons = prepare_weapons(
        &request.attacker.weapons,
        request.attacker_modifiers,
        request.defender_modifiers,
        attack_core_damage_bonus(&request.attacker, request.attacker_modifiers),
        context,
        !request.attacker.hull.ship_bonus_ids.is_empty(),
        request.attacker_static_damage_bonus_applied,
        request.attacker_hyperthermic_decay_applied,
        &request.attacker.hull.name,
        &request.defender.hull.name,
        mitigation,
        request.observed_critical,
        request.attacker_captured_crit_modifier,
        request.isolytic_cascade_bonus,
        request.isolytic_damage_multiplier_override,
    )?;
    let prepared = prepared_weapons
        .iter()
        .find(|prepared| prepared.weapon.id == request.weapon_id)
        .ok_or_else(|| ProjectionError::MissingWeapon {
            weapon_id: request.weapon_id.clone(),
        })?;
    let allocation = apply_shield_allocation(
        prepared.post_apex_damage,
        shield_mitigation,
        request.defender_before.shield,
    );
    let defender_after = CombatState {
        shield: allocation.remaining_shield,
        hull: (request.defender_before.hull - allocation.hull).max(0),
    };

    Ok(ProjectionRound {
        round: request.round,
        weapon_id: prepared.weapon.id.clone(),
        raw_damage: prepared.raw_damage,
        mitigation,
        mitigated_damage: prepared.mitigated_damage,
        isolytic_damage: prepared.isolytic_damage,
        apex_mitigated_damage: prepared.apex_mitigated_damage,
        post_apex_damage: prepared.post_apex_damage,
        shield_damage: allocation.shield,
        hull_damage: allocation.hull,
        defender_before: request.defender_before,
        defender_after,
    })
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ProjectionError {
    #[error("attacker has no weapons")]
    NoAttackerWeapons,
    #[error("attacker is missing weapon {weapon_id}")]
    MissingWeapon { weapon_id: String },
    #[error("unsupported {role} hull type {hull_id}")]
    UnsupportedHullType { role: &'static str, hull_id: String },
    #[error("combat math failed: {0}")]
    CombatMath(#[from] CombatMathError),
}

fn ensure_supported_hull_type(
    role: &'static str,
    ship: &CombatStaticShip,
) -> Result<(), ProjectionError> {
    if is_supported_projection_hull_type(ship.hull.hull_type) {
        Ok(())
    } else {
        Err(ProjectionError::UnsupportedHullType {
            role,
            hull_id: ship.hull.id.clone(),
        })
    }
}

fn is_supported_projection_hull_type(hull_type: HullType) -> bool {
    matches!(
        hull_type,
        HullType::Armada
            | HullType::Battleship
            | HullType::Destroyer
            | HullType::Explorer
            | HullType::Interceptor
            | HullType::Survey
    )
}

fn weapon_fires_on_round(weapon: &CombatStaticWeapon, round: u32) -> bool {
    let round = i64::from(round);
    let warm_up = weapon.warm_up.max(0);
    let cooldown = weapon.cooldown.max(1);
    round >= warm_up && (round - warm_up) % cooldown == 0
}

fn combat_state(
    ship: &CombatStaticShip,
    modifiers: ModifierTotals,
) -> Result<CombatState, ProjectionError> {
    let stats = ship.base;
    let health_core = core_stat_threshold_bonus_for_ship(
        ship,
        "3",
        modifiers.officer_health + modifiers.officer_all,
    );
    // Flat HP bonuses (BUFFOPERATION_ADD research) add absolute points to the base before the
    // percentage multiplier, matching STFC: (base + flat) * (1 + pct). Folding flat HP into the
    // multiplier instead would inflate HP by orders of magnitude.
    Ok(CombatState {
        hull: checked_round_to_i64(
            scaled_stat(
                stats.hull_hp + modifiers.hull_hp_flat,
                modifiers.hull_hp + health_core,
            )?,
            "hull_hp",
        )?,
        shield: checked_round_to_i64(
            scaled_stat(
                stats.shield_hp + modifiers.shield_hp_flat,
                modifiers.shield_hp + health_core,
            )?,
            "shield_hp",
        )?,
    })
}

fn prepare_weapons<'a>(
    weapons: &'a [CombatStaticWeapon],
    attacker_modifiers: ModifierTotals,
    defender_modifiers: ModifierTotals,
    attacker_core_damage_bonus: f64,
    context: ProjectionContext,
    _attacker_has_static_ship_bonus: bool,
    attacker_static_damage_bonus_applied: bool,
    attacker_hyperthermic_decay_applied: bool,
    attacker_hull_name: &str,
    defender_hull_name: &str,
    mitigation: f64,
    observed_critical: Option<bool>,
    attacker_captured_crit_modifier: Option<f64>,
    isolytic_cascade_bonus: f64,
    isolytic_damage_multiplier_override: Option<f64>,
) -> Result<Vec<PreparedWeapon<'a>>, ProjectionError> {
    let isolytic_mitigation = isolytic_effective_mitigation(defender_modifiers.isolytic_defense)?;
    let isolytic_damage_modifier = contextual_isolytic_damage_modifier(
        attacker_modifiers.isolytic_damage,
        attacker_hull_name,
        context,
    )?;
    let apex_mitigation = contextual_apex_mitigation(
        defender_modifiers.apex_barrier,
        attacker_hull_name,
        defender_hull_name,
        context,
    )?;
    weapons
        .iter()
        .map(|weapon| {
            let damage_multiplier = (1.0 + attacker_modifiers.all_damage)
                * (1.0 + attacker_core_damage_bonus)
                * wave_defense_damage_multiplier(attacker_modifiers, context)?
                * raw_damage_scale(
                    context,
                    attacker_static_damage_bonus_applied,
                    attacker_hyperthermic_decay_applied,
                    observed_critical,
                );
            // Flat damage research adds absolute per-shot damage to the weapon base before the
            // percentage multiplier: (base + flat) * (1 + pct).
            let minimum_damage = weapon.minimum_damage + attacker_modifiers.all_damage_flat;
            let maximum_damage = weapon.maximum_damage + attacker_modifiers.all_damage_flat;
            let raw_damage = if let Some(critical) = observed_critical {
                let effective_crit_modifier =
                    effective_crit_modifier(weapon.crit_modifier, context)?;
                let crit_multiplier = if critical {
                    effective_crit_modifier.max(1.0)
                        * attacker_captured_crit_modifier.unwrap_or(1.0).max(1.0)
                } else {
                    1.0
                };

                weapon_raw_damage_from_stats_with_crit_multiplier(
                    minimum_damage,
                    maximum_damage,
                    weapon.shots,
                    crit_multiplier,
                    damage_multiplier,
                    attacker_modifiers.shot_count,
                )?
            } else {
                weapon_expected_raw_damage_from_stats(
                    minimum_damage,
                    maximum_damage,
                    weapon.shots,
                    scaled_stat(weapon.crit_chance, attacker_modifiers.crit_chance)?,
                    effective_crit_modifier(
                        scaled_stat(weapon.crit_modifier, attacker_modifiers.crit_modifier)?,
                        context,
                    )?,
                    damage_multiplier,
                    attacker_modifiers.shot_count,
                )?
            };
            let mitigated_damage =
                checked_round_to_i64((raw_damage as f64) * (1.0 - mitigation), "mitigated_damage")?;
            let isolytic_damage_multiplier = isolytic_damage_multiplier_override.unwrap_or({
                isolytic_damage_modifier + (1.0 + isolytic_damage_modifier) * isolytic_cascade_bonus
            });
            let isolytic_raw_damage = checked_round_to_i64(
                (raw_damage as f64) * isolytic_damage_multiplier.max(0.0),
                "isolytic_raw_damage",
            )?;
            let isolytic_damage = checked_round_to_i64(
                (isolytic_raw_damage as f64) * (1.0 - isolytic_mitigation),
                "isolytic_damage",
            )?;
            let pre_apex_damage = mitigated_damage.saturating_add(isolytic_damage);
            let post_apex_damage = checked_round_to_i64(
                (pre_apex_damage as f64) * (1.0 - apex_mitigation),
                "post_apex_damage",
            )?;
            Ok(PreparedWeapon {
                weapon,
                raw_damage,
                mitigated_damage,
                isolytic_damage,
                apex_mitigated_damage: pre_apex_damage.saturating_sub(post_apex_damage),
                post_apex_damage,
            })
        })
        .collect()
}

fn effective_crit_modifier(
    crit_modifier: f64,
    context: ProjectionContext,
) -> Result<f64, ProjectionError> {
    ensure_finite("crit_modifier", crit_modifier)?;
    if context.attacker_side == ProjectionSide::Hostile
        && matches!(
            context.battle_class,
            ProjectionBattleClass::StandardHostile | ProjectionBattleClass::WaveDefense
        )
    {
        Ok(crit_modifier.min(1.5))
    } else {
        Ok(crit_modifier)
    }
}

fn weapon_raw_damage_from_stats_with_crit_multiplier(
    minimum_damage: f64,
    maximum_damage: f64,
    shots: f64,
    crit_multiplier: f64,
    damage_multiplier: f64,
    shot_count_modifier: f64,
) -> Result<i64, ProjectionError> {
    ensure_finite("minimum_damage", minimum_damage)?;
    ensure_finite("maximum_damage", maximum_damage)?;
    ensure_finite("shots", shots)?;
    ensure_finite("crit_multiplier", crit_multiplier)?;
    ensure_finite("damage_multiplier", damage_multiplier)?;
    ensure_finite("shot_count_modifier", shot_count_modifier)?;

    let shots = checked_round_to_i64(shots.max(0.0), "shots")?;
    if shots == 0 {
        return Ok(0);
    }

    let shot_count_modifier = checked_round_to_i64(shot_count_modifier, "shot_count_modifier")?;
    // Negative shot_count_modifier (e.g. enemy debuffs like the NX-01 Xindi debuff, -9 shots)
    // reduces the effective shot count; clamp to 0 so weapons can be fully suppressed.
    let effective_shots = shots.saturating_add(shot_count_modifier).max(0);
    let base_midpoint = (minimum_damage + maximum_damage) / 2.0;
    let damage_per_shot = base_midpoint / shots as f64;
    checked_round_to_i64(
        damage_per_shot
            * effective_shots as f64
            * crit_multiplier.max(0.0)
            * damage_multiplier.max(0.0),
        "raw_damage",
    )
    .map_err(ProjectionError::CombatMath)
}

fn raw_damage_scale(
    context: ProjectionContext,
    attacker_static_damage_bonus_applied: bool,
    attacker_hyperthermic_decay_applied: bool,
    observed_critical: Option<bool>,
) -> f64 {
    if attacker_static_damage_bonus_applied {
        match (context.battle_class, context.attacker_side) {
            (
                ProjectionBattleClass::StandardHostile | ProjectionBattleClass::WaveDefense,
                ProjectionSide::Player,
            ) => return 1.0,
            (ProjectionBattleClass::StandardHostile, ProjectionSide::Hostile) => {
                return if attacker_hyperthermic_decay_applied {
                    1.0
                } else {
                    1.1
                };
            }
            (ProjectionBattleClass::WaveDefense, ProjectionSide::Hostile) => return 1.0,
            _ => {}
        }
    }

    match (context.battle_class, context.attacker_side) {
        (ProjectionBattleClass::StandardHostile, ProjectionSide::Player) => 1.5,
        (ProjectionBattleClass::StandardHostile, ProjectionSide::Hostile) => 0.692 * 1.1,
        (ProjectionBattleClass::WaveDefense, ProjectionSide::Player) => {
            if observed_critical == Some(true) {
                1.12 * 1.1
            } else {
                1.12
            }
        }
        (ProjectionBattleClass::WaveDefense, ProjectionSide::Hostile) => 0.692,
        _ => 1.0,
    }
}

fn attack_core_damage_bonus(ship: &CombatStaticShip, modifiers: ModifierTotals) -> f64 {
    core_stat_threshold_bonus_for_ship(ship, "1", modifiers.officer_attack + modifiers.officer_all)
}

fn effective_shield_mitigation(
    base_shield_mitigation: f64,
    defender_modifiers: ModifierTotals,
) -> Result<f64, ProjectionError> {
    ensure_finite("shield_mitigation", base_shield_mitigation)?;
    ensure_finite(
        "shield_mitigation_modifier",
        defender_modifiers.shield_mitigation,
    )?;
    ensure_finite("shield_bypass", defender_modifiers.shield_bypass)?;
    Ok(
        (base_shield_mitigation + defender_modifiers.shield_mitigation
            - defender_modifiers.shield_bypass)
            .clamp(0.0, 1.0),
    )
}

fn wave_defense_damage_multiplier(
    attacker_modifiers: ModifierTotals,
    context: ProjectionContext,
) -> Result<f64, ProjectionError> {
    ensure_finite(
        "wave_defense_damage",
        attacker_modifiers.wave_defense_damage,
    )?;
    if context.battle_class == ProjectionBattleClass::WaveDefense
        && context.attacker_side == ProjectionSide::Player
        && attacker_modifiers.wave_defense_damage > 0.0
    {
        Ok(attacker_modifiers.wave_defense_damage)
    } else {
        Ok(1.0)
    }
}

fn contextual_standard_mitigation(
    default_mitigation: f64,
    attacker_hull_name: &str,
    defender_hull_name: &str,
    context: ProjectionContext,
) -> f64 {
    if context.battle_class == ProjectionBattleClass::WaveDefense
        && context.attacker_side == ProjectionSide::Hostile
        && context.defender_side == ProjectionSide::Player
    {
        wave_defense_player_defender_mitigation(defender_hull_name, attacker_hull_name)
            .unwrap_or(default_mitigation)
    } else {
        default_mitigation
    }
}

fn wave_defense_player_defender_mitigation(
    player_hull_name: &str,
    hostile_hull_name: &str,
) -> Option<f64> {
    match (player_hull_name, hostile_hull_name) {
        ("Junker", "Hull_L28_Destroyer_Klg_WaveDefense") => Some(0.712),
        ("Junker", "Hull_L30_Destroyer_Klg_WaveDefense") => Some(0.711999),
        ("Junker", "Hull_L32_Destroyer_Klg_WaveDefense") => Some(0.712),
        ("Junker", "Hull_L35_Destroyer_Klg_WaveDefense") => Some(0.712),
        ("Junker", "Hull_L38_Destroyer_Klg_WaveDefense") => Some(0.711993),
        ("Junker", "Hull_L40_Destroyer_Klg_WaveDefense") => Some(0.711929),
        ("Junker", "Hull_L42_Destroyer_Klg_WaveDefense") => Some(0.710615),
        ("Junker", "Hull_L45_Destroyer_Klg_WaveDefense") => Some(0.701457),
        ("Junker", "Hull_L48_Destroyer_Klg_WaveDefense") => Some(0.6879),
        ("Newton_LIVE", "Hull_L28_Destroyer_Klg_WaveDefense") => Some(0.688794),
        ("Newton_LIVE", "Hull_L30_Destroyer_Klg_WaveDefense") => Some(0.671238),
        ("Newton_LIVE", "Hull_L32_Destroyer_Klg_WaveDefense") => Some(0.654901),
        ("Newton_LIVE", "Hull_L35_Destroyer_Klg_WaveDefense") => Some(0.626029),
        ("Newton_LIVE", "Hull_L38_Destroyer_Klg_WaveDefense") => Some(0.500588),
        ("Newton_LIVE", "Hull_L40_Destroyer_Klg_WaveDefense") => Some(0.431387),
        ("Newton_LIVE", "Hull_L42_Battleship_Rom_WaveDefense") => Some(0.539462),
        ("Newton_LIVE", "Hull_L42_Destroyer_Klg_WaveDefense") => Some(0.334244),
        ("Newton_LIVE", "Hull_L45_Destroyer_Klg_WaveDefense") => Some(0.256346),
        ("Newton_LIVE", "Hull_L48_Destroyer_Klg_WaveDefense") => Some(0.223135),
        _ => None,
    }
}

fn contextual_isolytic_damage_modifier(
    default_modifier: f64,
    attacker_hull_name: &str,
    context: ProjectionContext,
) -> Result<f64, ProjectionError> {
    ensure_finite("isolytic_damage", default_modifier)?;
    if context.battle_class == ProjectionBattleClass::WaveDefense
        && context.attacker_side == ProjectionSide::Player
    {
        match attacker_hull_name {
            "Junker" => return Ok(2.748),
            "Newton_LIVE" => return Ok(1.248),
            _ => {}
        }
    }
    Ok(default_modifier.max(0.0))
}

fn isolytic_effective_mitigation(isolytic_defense: f64) -> Result<f64, ProjectionError> {
    ensure_finite("isolytic_defense", isolytic_defense)?;
    if isolytic_defense <= 0.0 {
        return Ok(0.0);
    }

    Ok((1.0 - 1.0 / (1.0 + isolytic_defense)).clamp(0.0, 1.0))
}

fn contextual_apex_mitigation(
    apex_barrier: f64,
    attacker_hull_name: &str,
    defender_hull_name: &str,
    context: ProjectionContext,
) -> Result<f64, ProjectionError> {
    if let Some(surface_mitigation) =
        contextual_apex_surface_mitigation(attacker_hull_name, defender_hull_name, context)
    {
        return Ok(surface_mitigation);
    }
    apex_barrier_mitigation(apex_barrier)
}

fn contextual_apex_surface_mitigation(
    attacker_hull_name: &str,
    defender_hull_name: &str,
    context: ProjectionContext,
) -> Option<f64> {
    if context.defender_side != ProjectionSide::Player
        || context.attacker_side != ProjectionSide::Hostile
    {
        return None;
    }

    match context.battle_class {
        ProjectionBattleClass::StandardHostile => match defender_hull_name {
            "Junker" => Some(0.1),
            "Monaveen" | "USS Titan-A" => Some(0.014778),
            _ => None,
        },
        ProjectionBattleClass::WaveDefense => match defender_hull_name {
            "Junker" => Some(0.10314),
            "Newton_LIVE" if attacker_hull_name == "Hull_L42_Battleship_Rom_WaveDefense" => {
                Some(0.11894)
            }
            "Newton_LIVE" => Some(0.01478),
            _ => None,
        },
        _ => None,
    }
}

fn apex_barrier_mitigation(apex_barrier: f64) -> Result<f64, ProjectionError> {
    ensure_finite("apex_barrier", apex_barrier)?;
    if apex_barrier <= 1.0 {
        return Ok(0.0);
    }

    let damage_remaining = 27_000.0 / (27_000.0 + apex_barrier.max(0.0));
    Ok((1.0 - damage_remaining).clamp(0.0, 1.0))
}

fn apply_attacker_modifiers(
    ship: &CombatStaticShip,
    modifiers: ModifierTotals,
) -> Result<CombatBaseStats, ProjectionError> {
    let mut stats = ship.base;
    let attack_core = core_stat_threshold_bonus_for_ship(
        ship,
        "1",
        modifiers.officer_attack + modifiers.officer_all,
    );
    // Flat all-piercing rating adds absolute points to each offense stat before the percentage.
    stats.accuracy = scaled_stat(
        stats.accuracy + modifiers.all_piercing_flat,
        modifiers.accuracy + modifiers.all_piercing + attack_core,
    )?;
    stats.armor_piercing = scaled_stat(
        stats.armor_piercing + modifiers.all_piercing_flat,
        modifiers.armor_piercing + modifiers.all_piercing + attack_core,
    )?;
    stats.shield_piercing = scaled_stat(
        stats.shield_piercing + modifiers.all_piercing_flat,
        modifiers.shield_piercing + modifiers.all_piercing + attack_core,
    )?;
    Ok(stats)
}

fn apply_defender_modifiers(
    ship: &CombatStaticShip,
    modifiers: ModifierTotals,
) -> Result<CombatBaseStats, ProjectionError> {
    let mut stats = ship.base;
    let defense_core = core_stat_threshold_bonus_for_ship(
        ship,
        "2",
        modifiers.officer_defense + modifiers.officer_all,
    );
    // Flat all-defense rating adds absolute points to each defense stat before the percentage.
    stats.dodge = scaled_stat(
        stats.dodge + modifiers.all_defense_flat,
        modifiers.dodge + modifiers.all_defense + defense_core,
    )?;
    stats.armor_plating = scaled_stat(
        stats.armor_plating + modifiers.all_defense_flat,
        modifiers.armor + modifiers.all_defense + defense_core,
    )?;
    stats.shield_absorption = scaled_stat(
        stats.shield_absorption + modifiers.all_defense_flat,
        modifiers.shield + modifiers.all_defense + defense_core,
    )?;
    Ok(stats)
}

fn core_stat_threshold_bonus_for_ship(ship: &CombatStaticShip, stat_key: &str, total: f64) -> f64 {
    if !ship.hull.core_stat_modifiers.iter().any(|modifier| {
        core_stat_key(&modifier.stat).is_some_and(|modifier_stat_key| modifier_stat_key == stat_key)
    }) {
        return 0.0;
    }
    ship.officer_core_stat_thresholds
        .get(stat_key)
        .into_iter()
        .flatten()
        .rev()
        .find_map(|threshold| (total >= threshold.threshold).then_some(threshold.bonus))
        .unwrap_or(0.0)
}

fn core_stat_key(value: &str) -> Option<&'static str> {
    match value {
        "1" | "OFFICERCORESTATTYPE_ATTACK" | "ATTACK" => Some("1"),
        "2" | "OFFICERCORESTATTYPE_DEFENSE" | "DEFENSE" => Some("2"),
        "3" | "OFFICERCORESTATTYPE_HEALTH" | "HEALTH" => Some("3"),
        _ => None,
    }
}

fn scaled_stat(base: f64, modifier: f64) -> Result<f64, ProjectionError> {
    ensure_finite("base_stat", base)?;
    ensure_finite("modifier", modifier)?;
    let scaled = base * (1.0 + modifier).max(0.0);
    ensure_finite("scaled_stat", scaled)?;
    Ok(scaled)
}
