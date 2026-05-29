use crate::core::combat_static_catalog::{CombatStaticWeapon, HullType};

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
) -> i64 {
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
) -> i64 {
    let shots = shots.round().max(0.0) as i64;
    if shots == 0 {
        return 0;
    }

    let effective_shots = (shots + shot_count_modifier.round() as i64).max(0);
    let base_midpoint = (minimum_damage + maximum_damage) / 2.0;
    let damage_per_shot = base_midpoint / shots as f64;
    let crit_multiplier = 1.0 + crit_chance.max(0.0) * (crit_modifier - 1.0).max(0.0);

    (damage_per_shot * effective_shots as f64 * crit_multiplier * damage_multiplier.max(0.0))
        .round() as i64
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
