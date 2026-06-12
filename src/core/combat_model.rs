use crate::core::combat_static_catalog::{CombatStaticWeapon, HullType};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum CombatMathError {
    #[error("{field} must be finite")]
    NonFinite { field: &'static str },
    #[error("{field} is outside the supported i64 range: {value}")]
    OutOfRange { field: &'static str, value: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HullWeights {
    pub armor: f64,
    pub shield: f64,
    pub dodge: f64,
}

impl HullWeights {
    pub fn for_hull(hull_type: HullType) -> Self {
        match hull_type {
            HullType::Armada | HullType::Survey | HullType::Unknown => Self {
                armor: 0.3,
                shield: 0.3,
                dodge: 0.3,
            },
            HullType::Battleship => Self {
                armor: 0.55,
                shield: 0.2,
                dodge: 0.2,
            },
            HullType::Explorer => Self {
                armor: 0.2,
                shield: 0.55,
                dodge: 0.2,
            },
            HullType::Interceptor | HullType::Destroyer => Self {
                armor: 0.2,
                shield: 0.2,
                dodge: 0.55,
            },
            HullType::Station => Self {
                armor: 0.3,
                shield: 0.3,
                dodge: 0.3,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldAllocation {
    pub shield: i64,
    pub hull: i64,
    pub remaining_shield: i64,
}

pub fn mitigation_component(defense_value: f64, piercing_value: f64) -> f64 {
    let piercing = piercing_value.max(0.0);
    if piercing == 0.0 {
        return 0.0;
    }

    1.0 / (1.0 + 4.0_f64.powf(1.1 - defense_value / piercing))
}

pub fn combat_triangle_mitigation(
    armor: f64,
    shield: f64,
    dodge: f64,
    armor_piercing: f64,
    shield_piercing: f64,
    accuracy: f64,
    defender_hull_type: HullType,
) -> f64 {
    let weights = HullWeights::for_hull(defender_hull_type);
    let armor_component = mitigation_component(armor, armor_piercing);
    let shield_component = mitigation_component(shield, shield_piercing);
    let dodge_component = mitigation_component(dodge, accuracy);
    let unmitigated = (1.0 - weights.armor * armor_component)
        * (1.0 - weights.shield * shield_component)
        * (1.0 - weights.dodge * dodge_component);

    (1.0 - unmitigated).clamp(0.0, 1.0)
}

pub fn weapon_expected_raw_damage(
    weapon: &CombatStaticWeapon,
    damage_multiplier: f64,
    shot_count_modifier: f64,
) -> Result<i64, CombatMathError> {
    weapon_expected_raw_damage_from_stats(
        weapon.minimum_damage,
        weapon.maximum_damage,
        weapon.shots,
        weapon.crit_chance,
        weapon.crit_modifier,
        damage_multiplier,
        shot_count_modifier,
    )
}

pub fn weapon_expected_raw_damage_from_stats(
    minimum_damage: f64,
    maximum_damage: f64,
    shots: f64,
    crit_chance: f64,
    crit_modifier: f64,
    damage_multiplier: f64,
    shot_count_modifier: f64,
) -> Result<i64, CombatMathError> {
    ensure_finite("minimum_damage", minimum_damage)?;
    ensure_finite("maximum_damage", maximum_damage)?;
    ensure_finite("shots", shots)?;
    ensure_finite("crit_chance", crit_chance)?;
    ensure_finite("crit_modifier", crit_modifier)?;
    ensure_finite("damage_multiplier", damage_multiplier)?;
    ensure_finite("shot_count_modifier", shot_count_modifier)?;

    let shots = checked_round_to_i64(shots.max(0.0), "shots")?;
    if shots == 0 {
        return Ok(0);
    }

    let shot_count_modifier = checked_round_to_i64(shot_count_modifier, "shot_count_modifier")?;
    // Negative shot_count_modifier (e.g. the NX-01 Xindi debuff, -9) reduces effective shots;
    // clamp to 0 so weapons can be fully suppressed by an opponent's ship bonus.
    let effective_shots = shots.saturating_add(shot_count_modifier).max(0);
    let base_midpoint = (minimum_damage + maximum_damage) / 2.0;
    let damage_per_shot = base_midpoint / shots as f64;
    let crit_multiplier = 1.0 + crit_chance.max(0.0) * (crit_modifier - 1.0).max(0.0);

    checked_round_to_i64(
        damage_per_shot * effective_shots as f64 * crit_multiplier * damage_multiplier.max(0.0),
        "raw_damage",
    )
}

pub fn apply_shield_allocation(
    total_unmitigated_damage: i64,
    shield_mitigation: f64,
    shield_before: i64,
) -> ShieldAllocation {
    let total = total_unmitigated_damage.max(0);
    let shield_available = shield_before.max(0);
    let shield = ((total as f64) * shield_mitigation.clamp(0.0, 1.0)).floor() as i64;
    let shield = shield.min(shield_available);
    let hull = (total - shield).max(0);

    ShieldAllocation {
        shield,
        hull,
        remaining_shield: (shield_available - shield).max(0),
    }
}

pub fn checked_round_to_i64(value: f64, field: &'static str) -> Result<i64, CombatMathError> {
    ensure_finite(field, value)?;
    let rounded = value.round();
    if rounded < i64::MIN as f64 || rounded > i64::MAX as f64 {
        Err(CombatMathError::OutOfRange { field, value })
    } else {
        Ok(rounded as i64)
    }
}

pub fn ensure_finite(field: &'static str, value: f64) -> Result<(), CombatMathError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(CombatMathError::NonFinite { field })
    }
}
