use serde::{Deserialize, Serialize};

use crate::core::combat_model::{
    apply_shield_allocation, checked_round_to_i64, combat_triangle_mitigation, ensure_finite,
    weapon_expected_raw_damage_from_stats, CombatMathError,
};
use crate::core::combat_modifiers::ModifierTotals;
use crate::core::combat_static_catalog::HullType;
use crate::core::combat_static_catalog::{CombatBaseStats, CombatStaticShip, CombatStaticWeapon};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectionRequest {
    pub attacker: CombatStaticShip,
    pub defender: CombatStaticShip,
    pub attacker_modifiers: ModifierTotals,
    pub defender_modifiers: ModifierTotals,
    pub max_rounds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct PreparedWeapon<'a> {
    weapon: &'a CombatStaticWeapon,
    raw_damage: i64,
    mitigated_damage: i64,
}

pub fn project_single_target(
    request: ProjectionRequest,
) -> Result<ProjectionReport, ProjectionError> {
    ensure_supported_hull_type("attacker", &request.attacker)?;
    ensure_supported_hull_type("defender", &request.defender)?;
    if request.attacker.weapons.is_empty() {
        return Err(ProjectionError::NoAttackerWeapons);
    }

    let attacker_stats =
        apply_attacker_modifiers(request.attacker.base, request.attacker_modifiers)?;
    let defender_stats =
        apply_defender_modifiers(request.defender.base, request.defender_modifiers)?;
    let mitigation = combat_triangle_mitigation(
        defender_stats.armor_plating,
        defender_stats.shield_absorption,
        defender_stats.dodge,
        attacker_stats.armor_piercing,
        attacker_stats.shield_piercing,
        attacker_stats.accuracy,
        request.defender.hull.hull_type,
    );
    let shield_mitigation = (request.defender.base.shield_mitigation
        + request.defender_modifiers.shield_mitigation)
        .clamp(0.0, 1.0);
    ensure_finite("shield_mitigation", shield_mitigation)?;
    let prepared_weapons = prepare_weapons(
        &request.attacker.weapons,
        request.attacker_modifiers,
        mitigation,
    )?;
    let mut defender_state = combat_state(request.defender.base, request.defender_modifiers)?;
    let initial = defender_state;
    let mut rounds = Vec::new();

    for round in 1..=request.max_rounds {
        for prepared in &prepared_weapons {
            if !weapon_fires_on_round(prepared.weapon, round) {
                continue;
            }

            let before = defender_state;
            let allocation = apply_shield_allocation(
                prepared.mitigated_damage,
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
        formula: "static_baseline_live_profile_combat_triangle_v1".to_string(),
        attacker_hull: request.attacker.hull.id,
        defender_hull: request.defender.hull.id,
        defender_initial: initial,
        defender_final: defender_state,
        rounds,
    })
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ProjectionError {
    #[error("attacker has no weapons")]
    NoAttackerWeapons,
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
    stats: CombatBaseStats,
    modifiers: ModifierTotals,
) -> Result<CombatState, ProjectionError> {
    Ok(CombatState {
        hull: checked_round_to_i64(scaled_stat(stats.hull_hp, modifiers.hull_hp)?, "hull_hp")?,
        shield: checked_round_to_i64(
            scaled_stat(stats.shield_hp, modifiers.shield_hp)?,
            "shield_hp",
        )?,
    })
}

fn prepare_weapons(
    weapons: &[CombatStaticWeapon],
    modifiers: ModifierTotals,
    mitigation: f64,
) -> Result<Vec<PreparedWeapon<'_>>, ProjectionError> {
    weapons
        .iter()
        .map(|weapon| {
            let raw_damage = weapon_expected_raw_damage_from_stats(
                weapon.minimum_damage,
                weapon.maximum_damage,
                weapon.shots,
                scaled_stat(weapon.crit_chance, modifiers.crit_chance)?,
                scaled_stat(weapon.crit_modifier, modifiers.crit_modifier)?,
                1.0 + modifiers.all_damage,
                modifiers.shot_count,
            )?;
            Ok(PreparedWeapon {
                weapon,
                raw_damage,
                mitigated_damage: checked_round_to_i64(
                    (raw_damage as f64) * (1.0 - mitigation),
                    "mitigated_damage",
                )?,
            })
        })
        .collect()
}

fn apply_attacker_modifiers(
    mut stats: CombatBaseStats,
    modifiers: ModifierTotals,
) -> Result<CombatBaseStats, ProjectionError> {
    stats.accuracy = scaled_stat(stats.accuracy, modifiers.accuracy + modifiers.all_piercing)?;
    stats.armor_piercing = scaled_stat(
        stats.armor_piercing,
        modifiers.armor_piercing + modifiers.all_piercing,
    )?;
    stats.shield_piercing = scaled_stat(
        stats.shield_piercing,
        modifiers.shield_piercing + modifiers.all_piercing,
    )?;
    Ok(stats)
}

fn apply_defender_modifiers(
    mut stats: CombatBaseStats,
    modifiers: ModifierTotals,
) -> Result<CombatBaseStats, ProjectionError> {
    stats.dodge = scaled_stat(stats.dodge, modifiers.dodge + modifiers.all_defense)?;
    stats.armor_plating =
        scaled_stat(stats.armor_plating, modifiers.armor + modifiers.all_defense)?;
    stats.shield_absorption = scaled_stat(
        stats.shield_absorption,
        modifiers.shield + modifiers.all_defense,
    )?;
    Ok(stats)
}

fn scaled_stat(base: f64, modifier: f64) -> Result<f64, ProjectionError> {
    ensure_finite("base_stat", base)?;
    ensure_finite("modifier", modifier)?;
    let scaled = base * (1.0 + modifier).max(0.0);
    ensure_finite("scaled_stat", scaled)?;
    Ok(scaled)
}
