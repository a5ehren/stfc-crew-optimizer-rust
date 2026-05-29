use stfc_crew_optimizer_rust::core::combat_model::{
    apply_shield_allocation, combat_triangle_mitigation, mitigation_component,
    weapon_expected_raw_damage, HullWeights,
};
use stfc_crew_optimizer_rust::core::combat_static_catalog::{CombatStaticWeapon, HullType};

#[test]
fn mitigation_component_matches_current_python_curve() {
    assert!((mitigation_component(1100.0, 1000.0) - 0.5).abs() < 1e-12);
    assert!((mitigation_component(0.0, 1000.0) - (1.0 / (1.0 + 4.0_f64.powf(1.1)))).abs() < 1e-12);
    assert_eq!(mitigation_component(1000.0, 0.0), 0.0);
}

#[test]
fn combat_triangle_uses_hull_weighted_product() {
    let mitigation = combat_triangle_mitigation(
        1100.0,
        1100.0,
        1100.0,
        1000.0,
        1000.0,
        1000.0,
        HullType::Battleship,
    );

    let expected = 1.0 - (1.0 - 0.55 * 0.5) * (1.0 - 0.2 * 0.5) * (1.0 - 0.2 * 0.5);
    assert!((mitigation - expected).abs() < 1e-12);
}

#[test]
fn hull_weights_match_python_model() {
    assert_eq!(
        HullWeights::for_hull(HullType::Armada),
        HullWeights {
            armor: 0.3,
            shield: 0.3,
            dodge: 0.3
        }
    );
    assert_eq!(
        HullWeights::for_hull(HullType::Battleship),
        HullWeights {
            armor: 0.55,
            shield: 0.2,
            dodge: 0.2
        }
    );
    assert_eq!(
        HullWeights::for_hull(HullType::Explorer),
        HullWeights {
            armor: 0.2,
            shield: 0.55,
            dodge: 0.2
        }
    );
    assert_eq!(
        HullWeights::for_hull(HullType::Interceptor),
        HullWeights {
            armor: 0.2,
            shield: 0.2,
            dodge: 0.55
        }
    );
    assert_eq!(
        HullWeights::for_hull(HullType::Destroyer),
        HullWeights {
            armor: 0.2,
            shield: 0.2,
            dodge: 0.55
        }
    );
    assert_eq!(
        HullWeights::for_hull(HullType::Survey),
        HullWeights {
            armor: 0.3,
            shield: 0.3,
            dodge: 0.3
        }
    );
}

#[test]
fn weapon_raw_damage_uses_midpoint_effective_shots_and_expected_crit() {
    let weapon = CombatStaticWeapon {
        id: String::new(),
        name: String::new(),
        minimum_damage: 100.0,
        maximum_damage: 300.0,
        shots: 2.0,
        warm_up: 1,
        cooldown: 1,
        accuracy: 0.0,
        penetration: 0.0,
        modulation: 0.0,
        crit_chance: 0.25,
        crit_modifier: 2.0,
    };

    assert_eq!(weapon_expected_raw_damage(&weapon, 1.0, 0.0).unwrap(), 250);
    assert_eq!(weapon_expected_raw_damage(&weapon, 1.0, 1.0).unwrap(), 375);
}

#[test]
fn weapon_raw_damage_rejects_non_finite_inputs() {
    let weapon = CombatStaticWeapon {
        id: String::new(),
        name: String::new(),
        minimum_damage: f64::INFINITY,
        maximum_damage: 300.0,
        shots: 2.0,
        warm_up: 1,
        cooldown: 1,
        accuracy: 0.0,
        penetration: 0.0,
        modulation: 0.0,
        crit_chance: 0.25,
        crit_modifier: 2.0,
    };

    let error = weapon_expected_raw_damage(&weapon, 1.0, 0.0)
        .expect_err("non-finite weapon damage is rejected");

    assert!(error.to_string().contains("minimum_damage"));
}

#[test]
fn shield_allocation_matches_current_damage_stage_order() {
    let allocation = apply_shield_allocation(1000, 0.8, 600);

    assert_eq!(allocation.shield, 600);
    assert_eq!(allocation.hull, 400);
    assert_eq!(allocation.remaining_shield, 0);

    let allocation = apply_shield_allocation(1000, 0.8, 2000);

    assert_eq!(allocation.shield, 800);
    assert_eq!(allocation.hull, 200);
    assert_eq!(allocation.remaining_shield, 1200);
}
