use std::collections::BTreeMap;

use stfc_crew_optimizer_rust::core::combat_mitigation_model::{
    predict_static_player_max_mitigation, predict_synced_standard_mitigation,
};
use stfc_crew_optimizer_rust::core::combat_modifiers::ModifierTotals;
use stfc_crew_optimizer_rust::core::combat_observations::{
    CombatObservation, CombatObservationBuff, CombatObservationShip, ObservedAttack,
    ResolvedModifierRow,
};
use stfc_crew_optimizer_rust::core::combat_static_catalog::{
    CombatBaseStats, CombatStaticHull, CombatStaticShip, CombatStaticWeapon, HullType,
};
use stfc_crew_optimizer_rust::core::projection::{
    CombatState, ProjectionBattleClass, ProjectionContext, ProjectionSide,
};

#[test]
fn synced_linear_model_matches_python_current_junker_standard_hostile_sample() {
    let weapon = CombatStaticWeapon {
        id: "542680747".to_string(),
        name: "Weap_Energy_G4_Destroyer_None_Junker_W1_T3".to_string(),
        minimum_damage: 0.0,
        maximum_damage: 0.0,
        shots: 2.0,
        warm_up: 1,
        cooldown: 1,
        accuracy: 4713.0,
        penetration: 49784.0,
        modulation: 4865.0,
        crit_chance: 0.1,
        crit_modifier: 1.5,
    };
    let attacker = CombatStaticShip {
        hull: CombatStaticHull {
            id: "1773930736".to_string(),
            name: "Junker".to_string(),
            hull_type: HullType::Destroyer,
            default_component_ids: Vec::new(),
            ship_bonus_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
        },
        base: CombatBaseStats {
            accuracy: 4713.0,
            armor_piercing: 49784.0,
            shield_piercing: 4865.0,
            ..CombatBaseStats::default()
        },
        client_ship_lookup_base: None,
        components: Vec::new(),
        weapons: vec![weapon.clone()],
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let defender = CombatStaticShip {
        hull: CombatStaticHull {
            id: "674065289".to_string(),
            name: "Hull_L50_Battleship_T2AB".to_string(),
            hull_type: HullType::Battleship,
            default_component_ids: Vec::new(),
            ship_bonus_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
        },
        base: CombatBaseStats {
            armor_plating: 159_949.0,
            shield_absorption: 13_045.0,
            dodge: 13_232.0,
            ..CombatBaseStats::default()
        },
        client_ship_lookup_base: None,
        components: Vec::new(),
        weapons: Vec::new(),
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let row = CombatObservation {
        battle_id: "2733932711219357092".to_string(),
        battle_type: Some(2),
        attack_index: 2,
        battle_round: 1,
        sub_round: 1,
        attacker_side: "player".to_string(),
        defender_side: "hostile".to_string(),
        attacker_ship_id: "2699791971412952268".to_string(),
        defender_ship_id: "0".to_string(),
        attacker_log_ship_id: "2699791971412952268".to_string(),
        defender_log_ship_id: "0".to_string(),
        weapon_id: "542680747".to_string(),
        attacker: observation_ship(
            "2699791971412952268",
            "1773930736",
            [("56", 998.0), ("59", 4035.0)],
            [("offense_rating", 2_111_419.0)],
        ),
        defender: observation_ship("0", "674065289", [], []),
        attacker_state: CombatState::default(),
        defender_state: CombatState::default(),
        observed: ObservedAttack {
            accuracy_roll: 0.0,
            dodge_roll: 0.0,
            hit: true,
            critical: false,
            damage: CombatState {
                hull: 17_417_908,
                shield: 69_671_630,
            },
            remaining: CombatState {
                hull: 29_238_202,
                shield: 0,
            },
            observed_damage: 87_089_538,
            raw_damage: 100_104_186,
            mitigated_damage: 13_014_648,
            isolytic_damage: 122_093_624,
            mitigated_isolytic_damage: 164_511_127,
            mitigated_apex_barrier: 87_739_553,
            mitigated_critical_damage: 0,
            mitigated_isolytic_critical_damage: 0,
            effective_mitigation: 0.13001102671171014,
            triggered_effects: vec!["isolytic".to_string()],
            normal_mitigation: None,
            isolytic_damage_model: None,
            forbidden_tech_activations: Vec::new(),
            officer_activations: Vec::new(),
        },
    };

    let mitigation = predict_synced_standard_mitigation(
        &row,
        &attacker,
        &defender,
        &weapon,
        ModifierTotals::default(),
        ModifierTotals::default(),
        ModifierTotals::default(),
        ProjectionContext {
            battle_class: ProjectionBattleClass::StandardHostile,
            attacker_side: ProjectionSide::Player,
            defender_side: ProjectionSide::Hostile,
            battle_type: None,
        },
    )
    .expect("synced mitigation");

    assert!(
        (mitigation - 0.5822061024068608).abs() < 1e-12,
        "mitigation was {mitigation}"
    );
}

#[test]
fn synced_linear_model_uses_officer_defense_modifier_for_player_defender_core_stat() {
    let weapon = CombatStaticWeapon {
        id: "hostile-weapon".to_string(),
        name: "Hostile Weapon".to_string(),
        minimum_damage: 0.0,
        maximum_damage: 0.0,
        shots: 1.0,
        warm_up: 1,
        cooldown: 1,
        accuracy: 10_000.0,
        penetration: 10_000.0,
        modulation: 10_000.0,
        crit_chance: 0.0,
        crit_modifier: 1.0,
    };
    let attacker = CombatStaticShip {
        hull: CombatStaticHull {
            id: "674065289".to_string(),
            name: "Hull_L50_Battleship_T2AB".to_string(),
            hull_type: HullType::Battleship,
            default_component_ids: Vec::new(),
            ship_bonus_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
        },
        base: CombatBaseStats::default(),
        client_ship_lookup_base: None,
        components: Vec::new(),
        weapons: vec![weapon.clone()],
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let defender = CombatStaticShip {
        hull: CombatStaticHull {
            id: "2057434885".to_string(),
            name: "Newton_LIVE".to_string(),
            hull_type: HullType::Explorer,
            default_component_ids: Vec::new(),
            ship_bonus_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
        },
        base: CombatBaseStats {
            armor_plating: 10_000.0,
            shield_absorption: 10_000.0,
            dodge: 10_000.0,
            ..CombatBaseStats::default()
        },
        client_ship_lookup_base: None,
        components: Vec::new(),
        weapons: Vec::new(),
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let row = CombatObservation {
        battle_id: "officer-defense".to_string(),
        battle_type: Some(2),
        attack_index: 1,
        battle_round: 1,
        sub_round: 1,
        attacker_side: "hostile".to_string(),
        defender_side: "player".to_string(),
        attacker_ship_id: "0".to_string(),
        defender_ship_id: "111".to_string(),
        attacker_log_ship_id: "0".to_string(),
        defender_log_ship_id: "111".to_string(),
        weapon_id: "hostile-weapon".to_string(),
        attacker: observation_ship("0", "674065289", [], []),
        defender: observation_ship("111", "2057434885", [("57", 0.0), ("59", 0.0)], []),
        attacker_state: CombatState::default(),
        defender_state: CombatState::default(),
        observed: ObservedAttack {
            accuracy_roll: 0.0,
            dodge_roll: 0.0,
            hit: true,
            critical: false,
            damage: CombatState::default(),
            remaining: CombatState::default(),
            observed_damage: 0,
            raw_damage: 0,
            mitigated_damage: 0,
            isolytic_damage: 0,
            mitigated_isolytic_damage: 0,
            mitigated_apex_barrier: 0,
            mitigated_critical_damage: 0,
            mitigated_isolytic_critical_damage: 0,
            effective_mitigation: 0.0,
            triggered_effects: Vec::new(),
            normal_mitigation: None,
            isolytic_damage_model: None,
            forbidden_tech_activations: Vec::new(),
            officer_activations: Vec::new(),
        },
    };
    let context = ProjectionContext {
        battle_class: ProjectionBattleClass::StandardHostile,
        attacker_side: ProjectionSide::Hostile,
        defender_side: ProjectionSide::Player,
        battle_type: None,
    };

    let baseline = predict_synced_standard_mitigation(
        &row,
        &attacker,
        &defender,
        &weapon,
        ModifierTotals::default(),
        ModifierTotals::default(),
        ModifierTotals::default(),
        context,
    )
    .expect("baseline");
    let boosted = predict_synced_standard_mitigation(
        &row,
        &attacker,
        &defender,
        &weapon,
        ModifierTotals::default(),
        ModifierTotals {
            officer_defense: 90.0,
            ..ModifierTotals::default()
        },
        ModifierTotals::default(),
        context,
    )
    .expect("boosted");

    assert_ne!(boosted, baseline);
}

#[test]
fn synced_linear_model_uses_resolved_starbase_rating_multiplier_row() {
    let weapon = CombatStaticWeapon {
        id: "hostile-weapon".to_string(),
        name: "Hostile Weapon".to_string(),
        minimum_damage: 0.0,
        maximum_damage: 0.0,
        shots: 1.0,
        warm_up: 1,
        cooldown: 1,
        accuracy: 10_000.0,
        penetration: 10_000.0,
        modulation: 10_000.0,
        crit_chance: 0.0,
        crit_modifier: 1.0,
    };
    let attacker = CombatStaticShip {
        hull: CombatStaticHull {
            id: "674065289".to_string(),
            name: "Hull_L50_Battleship_T2AB".to_string(),
            hull_type: HullType::Battleship,
            default_component_ids: Vec::new(),
            ship_bonus_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
        },
        base: CombatBaseStats::default(),
        client_ship_lookup_base: None,
        components: Vec::new(),
        weapons: vec![weapon.clone()],
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let defender = CombatStaticShip {
        hull: CombatStaticHull {
            id: "2057434885".to_string(),
            name: "Newton_LIVE".to_string(),
            hull_type: HullType::Battleship,
            default_component_ids: Vec::new(),
            ship_bonus_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
        },
        base: CombatBaseStats {
            armor_plating: 10_000.0,
            shield_absorption: 10_000.0,
            dodge: 10_000.0,
            ..CombatBaseStats::default()
        },
        client_ship_lookup_base: None,
        components: Vec::new(),
        weapons: Vec::new(),
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let mut row = mitigation_row(
        "starbase-rating",
        "hostile",
        "player",
        "0",
        "111",
        "674065289",
        "2057434885",
    );
    row.defender
        .captured_fleet_stats
        .insert("59".to_string(), 100.0);
    row.defender
        .captured_fleet_ratings
        .insert("defense_rating".to_string(), 1_000.0);
    let context = ProjectionContext {
        battle_class: ProjectionBattleClass::StandardHostile,
        attacker_side: ProjectionSide::Hostile,
        defender_side: ProjectionSide::Player,
        battle_type: None,
    };

    let fallback = predict_synced_standard_mitigation(
        &row,
        &attacker,
        &defender,
        &weapon,
        ModifierTotals::default(),
        ModifierTotals::default(),
        ModifierTotals::default(),
        context,
    )
    .expect("fallback");
    row.defender
        .resolved_modifier_rows
        .push(ResolvedModifierRow {
            buff_id: "660954013".to_string(),
            modifier_code: Some("59".to_string()),
            buff_operation: None,
            target_code: None,
            trigger_code: None,
            selected_ranked_value: 6.0,
            selected_rank: None,
            source_type: Some("starbase".to_string()),
            source_key: None,
        });
    let resolved = predict_synced_standard_mitigation(
        &row,
        &attacker,
        &defender,
        &weapon,
        ModifierTotals::default(),
        ModifierTotals::default(),
        ModifierTotals::default(),
        context,
    )
    .expect("resolved");

    assert_ne!(
        resolved, fallback,
        "resolved starbase multiplier row should change mitigation from fallback {fallback}"
    );
}

#[test]
fn synced_linear_model_matches_python_current_t3ab_into_junker_sample() {
    let weapon = CombatStaticWeapon {
        id: "4102387074".to_string(),
        name: "Weap_Kinetic_L45_Battleship_T3AB_Default".to_string(),
        minimum_damage: 79_075.0,
        maximum_damage: 96_648.0,
        shots: 1.0,
        warm_up: 1,
        cooldown: 1,
        accuracy: 50_270.0,
        penetration: 47_876.0,
        modulation: 47_121.0,
        crit_chance: 0.1,
        crit_modifier: 1.5,
    };
    let attacker = CombatStaticShip {
        hull: CombatStaticHull {
            id: "1031310443".to_string(),
            name: "Hull_L45_Battleship_T3AB".to_string(),
            hull_type: HullType::Battleship,
            default_component_ids: Vec::new(),
            ship_bonus_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
        },
        base: CombatBaseStats {
            accuracy: 71_929.0,
            armor_piercing: 68_504.0,
            shield_piercing: 92_998.0,
            dodge: 9_676.0,
            armor_plating: 184_754.0,
            shield_absorption: 10_160.0,
            ..CombatBaseStats::default()
        },
        client_ship_lookup_base: None,
        components: Vec::new(),
        weapons: vec![weapon.clone()],
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let defender = CombatStaticShip {
        hull: CombatStaticHull {
            id: "1773930736".to_string(),
            name: "Junker".to_string(),
            hull_type: HullType::Destroyer,
            default_component_ids: Vec::new(),
            ship_bonus_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
        },
        base: CombatBaseStats {
            dodge: 45_973.0,
            armor_plating: 20_825.0,
            shield_absorption: 20_401.0,
            ..CombatBaseStats::default()
        },
        client_ship_lookup_base: None,
        components: Vec::new(),
        weapons: Vec::new(),
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let row = CombatObservation {
        battle_id: "2733933560255538641".to_string(),
        battle_type: Some(2),
        attack_index: 1,
        battle_round: 1,
        sub_round: 1,
        attacker_side: "hostile".to_string(),
        defender_side: "player".to_string(),
        attacker_ship_id: "0".to_string(),
        defender_ship_id: "111".to_string(),
        attacker_log_ship_id: "0".to_string(),
        defender_log_ship_id: "111".to_string(),
        weapon_id: "4102387074".to_string(),
        attacker: observation_ship("0", "1031310443", [], []),
        defender: observation_ship(
            "111",
            "1773930736",
            [("57", 1496.0), ("59", 4035.0)],
            [("defense_rating", 1_585_320.0)],
        ),
        attacker_state: CombatState::default(),
        defender_state: CombatState::default(),
        observed: ObservedAttack {
            accuracy_roll: 0.0,
            dodge_roll: 0.0,
            hit: true,
            critical: false,
            damage: CombatState {
                hull: 9_134_467,
                shield: 36_537_869,
            },
            remaining: CombatState {
                hull: 48_223_786,
                shield: 29_048_985,
            },
            observed_damage: 45_672_336,
            raw_damage: 119_793_058,
            mitigated_damage: 1_388_961,
            isolytic_damage: 48_738_202,
            mitigated_isolytic_damage: 65_670_722,
            mitigated_apex_barrier: 5_074_298,
            mitigated_critical_damage: 0,
            mitigated_isolytic_critical_damage: 0,
            effective_mitigation: 0.011594683328403224,
            triggered_effects: vec!["isolytic".to_string()],
            normal_mitigation: None,
            isolytic_damage_model: None,
            forbidden_tech_activations: Vec::new(),
            officer_activations: Vec::new(),
        },
    };

    let mitigation = predict_synced_standard_mitigation(
        &row,
        &attacker,
        &defender,
        &weapon,
        ModifierTotals::default(),
        ModifierTotals::default(),
        ModifierTotals::default(),
        ProjectionContext {
            battle_class: ProjectionBattleClass::StandardHostile,
            attacker_side: ProjectionSide::Hostile,
            defender_side: ProjectionSide::Player,
            battle_type: None,
        },
    )
    .expect("synced mitigation");

    assert!(
        (mitigation - 0.6080845584236705).abs() < 1e-12,
        "mitigation was {mitigation}"
    );
}

#[test]
fn static_player_max_mitigation_matches_python_formula_for_t3ab_into_junker_sample() {
    let weapon = CombatStaticWeapon {
        id: "4102387074".to_string(),
        name: "Weap_Kinetic_L45_Battleship_T3AB_Default".to_string(),
        minimum_damage: 79_075.0,
        maximum_damage: 96_648.0,
        shots: 1.0,
        warm_up: 1,
        cooldown: 1,
        accuracy: 50_270.0,
        penetration: 47_876.0,
        modulation: 47_121.0,
        crit_chance: 0.1,
        crit_modifier: 1.5,
    };
    let attacker = CombatStaticShip {
        hull: CombatStaticHull {
            id: "1031310443".to_string(),
            name: "Hull_L45_Battleship_T3AB".to_string(),
            hull_type: HullType::Battleship,
            default_component_ids: Vec::new(),
            ship_bonus_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
        },
        base: CombatBaseStats {
            accuracy: 71_929.0,
            armor_piercing: 68_504.0,
            shield_piercing: 92_998.0,
            dodge: 9_676.0,
            armor_plating: 184_754.0,
            shield_absorption: 10_160.0,
            ..CombatBaseStats::default()
        },
        client_ship_lookup_base: None,
        components: Vec::new(),
        weapons: vec![weapon.clone()],
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let defender = CombatStaticShip {
        hull: CombatStaticHull {
            id: "1773930736".to_string(),
            name: "Junker".to_string(),
            hull_type: HullType::Destroyer,
            default_component_ids: Vec::new(),
            ship_bonus_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
        },
        base: CombatBaseStats {
            dodge: 45_973.0,
            armor_plating: 20_825.0,
            shield_absorption: 20_401.0,
            ..CombatBaseStats::default()
        },
        client_ship_lookup_base: None,
        components: Vec::new(),
        weapons: Vec::new(),
        officer_core_stat_thresholds: BTreeMap::new(),
    };
    let row = mitigation_row(
        "2733933560255538641",
        "hostile",
        "player",
        "0",
        "111",
        "1031310443",
        "1773930736",
    );
    let mut row = row;
    row.defender
        .captured_fleet_stats
        .insert("57".to_string(), 1496.0);
    row.defender
        .captured_fleet_stats
        .insert("59".to_string(), 4035.0);
    row.defender
        .captured_fleet_ratings
        .insert("defense_rating".to_string(), 1_585_320.0);

    let mitigation = predict_static_player_max_mitigation(
        &row,
        &attacker,
        &defender,
        &weapon,
        ModifierTotals::default(),
        ModifierTotals {
            dodge: 5.78,
            armor: 3.26,
            shield: 3.26,
            all_defense: 15.869999999999997,
            officer_defense: 11.03,
            officer_all: 43.440000000000005,
            ..ModifierTotals::default()
        },
        ModifierTotals::default(),
        ProjectionContext {
            battle_class: ProjectionBattleClass::StandardHostile,
            attacker_side: ProjectionSide::Hostile,
            defender_side: ProjectionSide::Player,
            battle_type: None,
        },
    );

    assert!(
        (mitigation - 0.7119999999998461).abs() < 1e-12,
        "mitigation was {mitigation}"
    );
}

fn mitigation_row(
    battle_id: &str,
    attacker_side: &str,
    defender_side: &str,
    attacker_ship_id: &str,
    defender_ship_id: &str,
    attacker_hull_id: &str,
    defender_hull_id: &str,
) -> CombatObservation {
    CombatObservation {
        battle_id: battle_id.to_string(),
        battle_type: Some(2),
        attack_index: 1,
        battle_round: 1,
        sub_round: 1,
        attacker_side: attacker_side.to_string(),
        defender_side: defender_side.to_string(),
        attacker_ship_id: attacker_ship_id.to_string(),
        defender_ship_id: defender_ship_id.to_string(),
        attacker_log_ship_id: attacker_ship_id.to_string(),
        defender_log_ship_id: defender_ship_id.to_string(),
        weapon_id: "hostile-weapon".to_string(),
        attacker: observation_ship(attacker_ship_id, attacker_hull_id, [], []),
        defender: observation_ship(defender_ship_id, defender_hull_id, [], []),
        attacker_state: CombatState::default(),
        defender_state: CombatState::default(),
        observed: ObservedAttack {
            accuracy_roll: 0.0,
            dodge_roll: 0.0,
            hit: true,
            critical: false,
            damage: CombatState::default(),
            remaining: CombatState::default(),
            observed_damage: 0,
            raw_damage: 0,
            mitigated_damage: 0,
            isolytic_damage: 0,
            mitigated_isolytic_damage: 0,
            mitigated_apex_barrier: 0,
            mitigated_critical_damage: 0,
            mitigated_isolytic_critical_damage: 0,
            effective_mitigation: 0.0,
            triggered_effects: Vec::new(),
            normal_mitigation: None,
            isolytic_damage_model: None,
            forbidden_tech_activations: Vec::new(),
            officer_activations: Vec::new(),
        },
    }
}

fn observation_ship<const N: usize, const M: usize>(
    ship_id: &str,
    hull_id: &str,
    fleet_stats: [(&str, f64); N],
    fleet_ratings: [(&str, f64); M],
) -> CombatObservationShip {
    CombatObservationShip {
        ship_id: ship_id.to_string(),
        hull_id: hull_id.to_string(),
        component_ids: Vec::new(),
        tier: 1,
        level: 1,
        active_buffs: Vec::<CombatObservationBuff>::new(),
        captured_stats: BTreeMap::new(),
        captured_fleet_stats: fleet_stats
            .into_iter()
            .map(|(code, value)| (code.to_string(), value))
            .collect(),
        resolved_stats: BTreeMap::new(),
        resolved_modifiers: BTreeMap::new(),
        resolved_modifier_rows: Vec::new(),
        resolved_stat_source: None,
        static_ship_bonus_effects: None,
        captured_fleet_attributes: BTreeMap::new(),
        captured_fleet_ratings: fleet_ratings
            .into_iter()
            .map(|(code, value)| (code.to_string(), value))
            .collect(),
        status_effects: BTreeMap::new(),
        fleet_faction_id: None,
        state: CombatState::default(),
    }
}
