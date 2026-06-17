use std::collections::{BTreeMap, BTreeSet};

use stfc_crew_optimizer_rust::core::static_catalog::{CatalogEffect, StaticCatalog};

#[test]
fn loads_embedded_catalog() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    assert!(!catalog.build_label.is_empty());
    assert!(!catalog.research.is_empty());
    assert!(!catalog.modules.is_empty());
    assert!(!catalog.forbidden_tech.is_empty());
    assert!(!catalog.buffs_by_id.is_empty());
    assert!(!catalog.game_data_version.is_empty());
    assert!(!catalog.targets.is_empty());
    assert!(!catalog.ships.is_empty());
    assert!(!catalog.officers.is_empty());
    assert!(catalog
        .targets
        .iter()
        .any(|target| target.loca_id.as_deref() == Some("823")));
    assert!(catalog
        .targets
        .iter()
        .any(|target| target.loca_id.as_deref() == Some("45031")));
    assert!(catalog
        .ships
        .iter()
        .any(|ship| ship.loca_id.as_deref() == Some("68")));
    assert!(catalog
        .officers
        .iter()
        .any(|officer| officer.loca_id.as_deref() == Some("54002")));

    let buff_id = catalog.buffs_by_id.keys().next().expect("buff IDs exist");
    assert!(!catalog.buff_effects(buff_id).is_empty());

    let forbidden_tech_id = catalog
        .forbidden_tech
        .keys()
        .next()
        .expect("forbidden tech IDs exist");
    let max_tier = catalog.forbidden_tech[forbidden_tech_id]
        .keys()
        .filter_map(|tier| tier.parse::<i64>().ok())
        .max()
        .expect("forbidden tech tiers exist");
    assert!(!catalog
        .forbidden_tech_effects(forbidden_tech_id, max_tier)
        .is_empty());
}

#[test]
fn embedded_catalog_includes_hostile_loot_officer_bonuses() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let rachel = catalog
        .officer_by_id("1409510538")
        .expect("S 31 Rachel Garrett is in the embedded officer catalog");

    assert_eq!(rachel.display_name, "Rachel Garrett");
    assert!(!rachel.loot_bonus_by_rank.is_empty());
}

#[test]
fn embedded_catalog_includes_captain_loot_synergy_for_picard() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let picard = catalog
        .officer_by_id("2852124874")
        .expect("Enterprise-E Picard is in the embedded officer catalog");

    assert_eq!(picard.display_name, "Enterprise-E Picard");
    assert!(
        !picard.loot_captain_synergy.is_empty(),
        "Enterprise-E Picard should have loot_captain_synergy populated"
    );
}

#[test]
fn embedded_catalog_uses_english_server_ship_names_for_hostiles() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let xindi_aquatic = catalog
        .targets
        .iter()
        .find(|target| target.id == "target-hull-1764707521")
        .expect("level 40 Xindi-Aquatic hostile target exists");
    let enhanced_xindi_aquatic = catalog
        .targets
        .iter()
        .find(|target| target.id == "target-hull-512530373")
        .expect("level 40 enhanced Xindi-Aquatic hostile target exists");

    assert_eq!(xindi_aquatic.loca_id.as_deref(), Some("63050"));
    assert_eq!(xindi_aquatic.family_name, "Xindi-Aquatic Cruiser");
    assert_eq!(xindi_aquatic.display_name, "Xindi-Aquatic Cruiser 40");
    assert_eq!(
        enhanced_xindi_aquatic.family_name,
        "Xindi-Aquatic Enhanced Cruiser"
    );
    assert_eq!(
        enhanced_xindi_aquatic.display_name,
        "Xindi-Aquatic Enhanced Cruiser 40"
    );
}

#[test]
fn embedded_catalog_marks_nx01_as_xindi_hostile_counter() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let nx01 = catalog
        .ships
        .iter()
        .find(|ship| ship.display_name == "ENTERPRISE NX-01")
        .expect("NX-01 ship exists");
    let xindi_aquatic = catalog
        .targets
        .iter()
        .find(|target| target.id == "target-hull-1764707521")
        .expect("level 40 Xindi-Aquatic hostile target exists");
    let xindi_armada = catalog
        .targets
        .iter()
        .find(|target| target.family_name == "Xindi Final Weapon")
        .expect("Xindi armada target exists");

    assert_eq!(nx01.id, "2289346504");
    assert_eq!(xindi_aquatic.target_class, "hostile");
    assert_eq!(
        xindi_aquatic.specialty_ship_id.as_deref(),
        Some(nx01.id.as_str())
    );
    assert!(nx01
        .specialty_target_ids
        .iter()
        .any(|target_id| target_id == &xindi_aquatic.id));
    assert_eq!(xindi_armada.target_class, "armada");
    assert!(xindi_armada.specialty_ship_id.is_none());
}

#[test]
fn embedded_catalog_mirrors_specialty_counter_links() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");
    let ship_ids = catalog
        .ships
        .iter()
        .map(|ship| ship.id.as_str())
        .collect::<BTreeSet<_>>();
    let target_ids = catalog
        .targets
        .iter()
        .map(|target| target.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut target_side_links = 0;
    let mut ship_side_links = 0;

    for target in &catalog.targets {
        if let Some(ship_id) = target.specialty_ship_id.as_deref() {
            target_side_links += 1;
            assert!(
                ship_ids.contains(ship_id),
                "{ship_id} is not a generated ship"
            );
            let ship = catalog
                .ships
                .iter()
                .find(|ship| ship.id == ship_id)
                .expect("counter ship exists");
            assert!(
                ship.specialty_target_ids
                    .iter()
                    .any(|target_id| target_id == &target.id),
                "{} is not mirrored on {}",
                target.id,
                ship.id
            );
        }
    }

    for ship in &catalog.ships {
        for target_id in &ship.specialty_target_ids {
            ship_side_links += 1;
            assert!(
                target_ids.contains(target_id.as_str()),
                "{target_id} is not a generated target"
            );
            let target = catalog
                .targets
                .iter()
                .find(|target| target.id == *target_id)
                .expect("specialty target exists");
            assert!(
                target
                    .specialty_ship_ids
                    .iter()
                    .any(|ship_id| ship_id == &ship.id),
                "{} does not list {} as a counter ship",
                target.id,
                ship.id
            );
        }
    }

    assert!(target_side_links > 0);
    assert!(ship_side_links > 0);
}

#[test]
fn embedded_catalog_fills_multi_counter_target_fields() {
    let raw: serde_json::Value =
        serde_json::from_str(include_str!("../src/static_catalog/catalog.compact.json"))
            .expect("embedded catalog json parses");
    let targets = raw["targets"].as_array().expect("targets");
    let ships = raw["ships"].as_array().expect("ships");
    let target_by_id = targets
        .iter()
        .map(|target| (target["id"].as_str().expect("target id"), target))
        .collect::<BTreeMap<_, _>>();
    let mut checked_links = 0;

    for ship in ships {
        let Some(ship_id) = ship["id"].as_str() else {
            continue;
        };
        let Some(target_ids) = ship["specialty_target_ids"].as_array() else {
            continue;
        };
        for target_id in target_ids.iter().filter_map(|target_id| target_id.as_str()) {
            checked_links += 1;
            let target = target_by_id
                .get(target_id)
                .expect("ship-side specialty target exists");
            let specialty_ship_ids = target["specialty_ship_ids"]
                .as_array()
                .expect("target has full specialty ship id list")
                .iter()
                .map(|ship_id| ship_id.as_str().expect("specialty ship id"))
                .collect::<BTreeSet<_>>();
            assert!(
                specialty_ship_ids.contains(ship_id),
                "{target_id} does not include {ship_id} in specialty_ship_ids"
            );
            assert!(
                target["specialty_ship_id"]
                    .as_str()
                    .is_some_and(|ship_id| specialty_ship_ids.contains(ship_id)),
                "{target_id} does not expose a primary specialty_ship_id"
            );
        }
    }

    assert!(checked_links > 0);
}

#[test]
fn resolves_fixture_research_effect() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let effects = catalog.research_effects("42");

    assert_eq!(
        effects,
        vec![CatalogEffect {
            source_id: "42".to_string(),
            source_name: "loca:research-42".to_string(),
            modifier_code: "64".to_string(),
            modifier_label: "Modifier 64".to_string(),
            op: "BUFFOPERATION_ADD".to_string(),
            values: vec![10.0, 20.0],
            show_percentage: false,
        }]
    );
}

#[test]
fn resolves_fixture_module_effect() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let effects = catalog.module_effects("59");

    assert_eq!(effects[0].source_name, "loca:module-59");
    assert_eq!(effects[0].modifier_code, "135");
    assert_eq!(effects[0].values[1], 110.0);
}

#[test]
fn resolves_forbidden_tech_effects_through_unlocked_tier() {
    let catalog = StaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let tier_1 = catalog.forbidden_tech_effects("9001", 1);
    let tier_2 = catalog.forbidden_tech_effects("9001", 2);

    assert_eq!(tier_1.len(), 1);
    assert_eq!(tier_1[0].modifier_code, "201");
    assert_eq!(
        tier_2
            .iter()
            .map(|effect| effect.modifier_code.as_str())
            .collect::<Vec<_>>(),
        vec!["201", "202"]
    );
    assert!(catalog.forbidden_tech_effects("9001", 0).is_empty());
}

#[test]
fn attaches_portrait_paths_from_manifest() {
    let catalog = StaticCatalog::from_json(PORTRAIT_FIXTURE).expect("portrait catalog parses");

    assert_eq!(
        catalog.targets[0].portrait_path.as_deref(),
        Some("/assets/hostile/5063.png")
    );
    assert_eq!(
        catalog.targets[1].portrait_path.as_deref(),
        Some("/assets/ship/1029262994.png")
    );
    assert_eq!(
        catalog.ships[0].portrait_path.as_deref(),
        Some("/assets/ship/1029262994.png")
    );
    assert_eq!(
        catalog.officers[0].portrait_path.as_deref(),
        Some("/assets/crew/107451388.png")
    );
}

#[test]
fn groups_target_search_results_by_name_with_level_options() {
    let catalog = StaticCatalog::from_json(TARGET_FAMILY_FIXTURE).expect("target catalog parses");

    let matches = catalog.search_target_families("orion");

    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].display_name, "Orion Trader");
    assert_eq!(
        matches[0]
            .levels
            .iter()
            .map(|level| (level.level, level.target_id.as_str()))
            .collect::<Vec<_>>(),
        vec![(39, "orion-trader-39"), (40, "orion-trader-40")]
    );
    assert!(catalog.search_target_families("39").is_empty());
}

#[test]
fn target_filter_options_group_countered_factions_and_generic_targets() {
    let catalog = StaticCatalog::from_json(TARGET_FILTER_FIXTURE).expect("target catalog parses");

    let options = catalog.target_filter_options();

    assert_eq!(
        options
            .factions
            .iter()
            .map(|option| (option.id.as_str(), option.label.as_str()))
            .collect::<Vec<_>>(),
        vec![("generic", "Generic"), ("swarm", "Swarm")]
    );
    assert_eq!(
        options
            .target_types
            .iter()
            .map(|option| (option.id.as_str(), option.label.as_str()))
            .collect::<Vec<_>>(),
        vec![
            ("armada", "Armada"),
            ("explorer", "Explorer"),
            ("interceptor", "Interceptor")
        ]
    );
}

#[test]
fn target_family_search_applies_faction_and_type_filters() {
    let catalog = StaticCatalog::from_json(TARGET_FILTER_FIXTURE).expect("target catalog parses");

    let swarm = catalog.search_target_families_filtered("", "swarm", "interceptor");
    let generic_explorers = catalog.search_target_families_filtered("", "generic", "explorer");
    let armadas = catalog.search_target_families_filtered("", "all", "armada");

    assert_eq!(
        swarm
            .iter()
            .map(|family| family.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Swarm Cluster"]
    );
    assert_eq!(
        generic_explorers
            .iter()
            .map(|family| family.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Independent Marauder"]
    );
    assert_eq!(
        armadas
            .iter()
            .map(|family| family.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Swarm Horde"]
    );
}

#[test]
fn target_filters_use_generated_metadata_not_names_or_counter_ship_ids() {
    let catalog =
        StaticCatalog::from_json(TARGET_FILTER_SOURCE_FIXTURE).expect("target catalog parses");

    let options = catalog.target_filter_options();
    let faction_options = options
        .factions
        .iter()
        .map(|option| (option.id.as_str(), option.label.as_str()))
        .collect::<Vec<_>>();
    let gorn_targets = catalog.search_target_families_filtered("", "gorn-hunting-pack", "all");
    let mirror_targets = catalog.search_target_families_filtered("", "mirror-universe", "all");
    let generic_targets = catalog.search_target_families_filtered("", "generic", "all");

    assert_eq!(
        faction_options,
        vec![
            ("generic", "Generic"),
            ("gorn-hunting-pack", "Gorn Hunting Pack")
        ]
    );
    assert_eq!(
        gorn_targets
            .iter()
            .map(|family| family.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Acrocanth"]
    );
    assert!(mirror_targets.is_empty());
    assert_eq!(
        generic_targets
            .iter()
            .map(|family| family.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Alliance Galor-class"]
    );
}

#[test]
fn embedded_catalog_groups_gorn_hunting_pack_targets_under_one_faction_filter() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let options = catalog.target_filter_options();
    let faction_ids = options
        .factions
        .iter()
        .map(|option| option.id.as_str())
        .collect::<Vec<_>>();
    let gorn_targets = catalog.search_target_families_filtered("", "gorn-hunting-pack", "all");

    assert!(faction_ids.contains(&"gorn-hunting-pack"));
    assert!(!faction_ids.contains(&"acrocanth"));
    assert!(!faction_ids.contains(&"pteran"));
    assert!(!faction_ids.contains(&"macronyx"));
    assert_eq!(
        gorn_targets
            .iter()
            .map(|family| family.display_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Acrocanth", "Macronyx", "Pteran"]
    );
}

#[test]
fn embedded_catalog_groups_mirror_universe_targets_under_nsea_counter_filter() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let options = catalog.target_filter_options();
    let faction_ids = options
        .factions
        .iter()
        .map(|option| option.id.as_str())
        .collect::<Vec<_>>();
    let mirror_targets = catalog.search_target_families_filtered("", "mirror-universe", "all");

    assert!(faction_ids.contains(&"mirror-universe"));
    assert!(!faction_ids.contains(&"alliance-galor-class"));
    assert!(!faction_ids.contains(&"imperial-starfleet-warship"));
    assert!(!faction_ids.contains(&"romulan-republic-cruiser"));
    assert_eq!(
        mirror_targets
            .iter()
            .map(|family| family.display_name.as_str())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            "Alliance Bird-of-Prey",
            "Alliance Galor-class",
            "Alliance Recon",
            "Alliance Warbird",
            "Imperial Starfleet Cruiser",
            "Imperial Starfleet Exterminator",
            "Imperial Starfleet Planet Harvester",
            "Imperial Starfleet Warship",
            "Romulan Republic Cruiser",
            "Romulan Republic Dreadnought",
            "Romulan Republic Miner",
            "Romulan Republic Sentry",
        ])
    );
}

#[test]
fn embedded_catalog_groups_franklin_countered_targets_under_swarm_filter() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let options = catalog.target_filter_options();
    let faction_ids = options
        .factions
        .iter()
        .map(|option| option.id.as_str())
        .collect::<Vec<_>>();
    let swarm_targets = catalog.search_target_families_filtered("", "swarm", "all");

    assert!(faction_ids.contains(&"swarm"));
    assert!(!faction_ids.contains(&"hostile-battleship"));
    assert_eq!(
        swarm_targets
            .iter()
            .map(|family| family.display_name.as_str())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            "HOSTILE BATTLESHIP",
            "SWARM CLUSTER",
            "SWARM HORDE",
            "Swarm Agressor"
        ])
    );
}

#[test]
fn embedded_catalog_faction_filters_do_not_fall_back_to_target_family_names() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let faction_options = catalog.target_filter_options().factions;
    let faction_labels = faction_options
        .into_iter()
        .map(|option| (option.id, option.label))
        .collect::<BTreeMap<_, _>>();

    assert_eq!(
        faction_labels.get("elite-solo-waves").map(String::as_str),
        Some("Elite Solo Waves")
    );
    assert_eq!(
        faction_labels.get("continuum").map(String::as_str),
        Some("Continuum")
    );
    assert_eq!(
        faction_labels.get("wok-augment").map(String::as_str),
        Some("WoK Augment")
    );
    assert!(!faction_labels.contains_key("t-ab"));
    assert!(!faction_labels.contains_key("revenant-loop-ev"));
    assert!(!faction_labels.contains_key("hijacked"));

    let faction_ids = catalog
        .target_filter_options()
        .factions
        .into_iter()
        .map(|option| option.id)
        .collect::<BTreeSet<_>>();

    assert_eq!(
        faction_ids,
        BTreeSet::from([
            "academy".to_string(),
            "academy-nus-braka".to_string(),
            "actian".to_string(),
            "aggregation".to_string(),
            "borg".to_string(),
            "breen-warship".to_string(),
            "delta-quadrant".to_string(),
            "fcm".to_string(),
            "federation".to_string(),
            "generic".to_string(),
            "gorn-hunting-pack".to_string(),
            "elite-solo-waves".to_string(),
            "continuum".to_string(),
            "klingon".to_string(),
            "krenim".to_string(),
            "mirror-universe".to_string(),
            "romulan".to_string(),
            "swarm".to_string(),
            "texas-class".to_string(),
            "v-ger-fighter".to_string(),
            "wok-augment".to_string(),
            "xindi-aquatic".to_string(),
        ])
    );
    assert!(!faction_ids.contains("academy-training-drone"));
    assert!(!faction_ids.contains("ferengi-plunderer"));
    assert!(!faction_ids.contains("texas-class-invader"));
    assert!(!faction_ids.contains("charged-temporal-dreadnought"));
}

#[test]
fn embedded_catalog_groups_monaveen_countered_targets_under_texas_class_filter() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let texas_targets = catalog.search_target_families_filtered("", "texas-class", "all");

    assert_eq!(
        texas_targets
            .iter()
            .map(|family| family.display_name.as_str())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            "Automated Shipyard",
            "Texas-class",
            "Texas-class Invader",
            "Texas-class Sentry",
            "Texas-class Supply Ship",
        ])
    );
}

#[test]
fn embedded_catalog_groups_aggregation_targets_under_aggregation_filter() {
    let catalog = StaticCatalog::embedded().expect("embedded catalog parses");

    let aggregation_targets = catalog.search_target_families_filtered("", "aggregation", "all");

    let aggregation_targets = aggregation_targets
        .iter()
        .map(|family| family.display_name.as_str())
        .collect::<BTreeSet<_>>();
    assert!(aggregation_targets.is_superset(&BTreeSet::from([
        "Aggregation Capo",
        "Aggregation Exploiter",
        "Aggregation Extractor ★",
        "Aggregation Pawn",
        "Aggregation Underboss",
    ])));
}

const FIXTURE: &str = r#"{
  "build_label": "test-fixture",
  "research": {
    "42": [{
      "source_id": "42",
      "source_name": "loca:research-42",
      "modifier_code": "64",
      "modifier_label": "Modifier 64",
      "op": "BUFFOPERATION_ADD",
      "values": [10.0, 20.0],
      "show_percentage": false
    }]
  },
  "modules": {
    "59": [{
      "source_id": "59",
      "source_name": "loca:module-59",
      "modifier_code": "135",
      "modifier_label": "Modifier 135",
      "op": "BUFFOPERATION_ADD",
      "values": [90.0, 110.0],
      "show_percentage": false
    }]
  },
  "forbidden_tech": {
    "9001": {
      "1": [{
        "source_id": "9001",
        "source_name": "loca:forbidden-tech-9001",
        "modifier_code": "201",
        "modifier_label": "Modifier 201",
        "op": "BUFFOPERATION_ADD",
        "values": [1.0, 2.0],
        "show_percentage": false
      }],
      "2": [{
        "source_id": "9001",
        "source_name": "loca:forbidden-tech-9001",
        "modifier_code": "202",
        "modifier_label": "Modifier 202",
        "op": "BUFFOPERATION_ADD",
        "values": [3.0, 4.0],
        "show_percentage": false
      }]
    }
  },
  "buffs_by_id": {}
}"#;

const PORTRAIT_FIXTURE: &str = r#"{
  "build_label": "portrait-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [{
    "id": "hostile-nausicaan-39",
    "display_name": "Nausicaan 39",
    "class": "hostile",
    "portrait_art_id": "5063"
  }, {
    "id": "hostile-orion-1",
    "display_name": "Orion 1",
    "class": "hostile",
    "portrait_art_id": "7"
  }],
  "ships": [{
    "id": "ship-test",
    "display_name": "Test Ship",
    "portrait_art_id": "7"
  }],
  "officers": [{
    "id": "officer-test",
    "display_name": "Test Officer",
    "portrait_art_id": "150"
  }]
}"#;

const TARGET_FAMILY_FIXTURE: &str = r#"{
  "build_label": "target-family-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [
    {
      "id": "orion-trader-40",
      "display_name": "Orion Trader 40",
      "family_id": "orion-trader",
      "family_name": "Orion Trader",
      "class": "hostile",
      "level": 40
    },
    {
      "id": "orion-trader-39",
      "display_name": "Orion Trader 39",
      "family_id": "orion-trader",
      "family_name": "Orion Trader",
      "class": "hostile",
      "level": 39
    }
  ]
}"#;

const TARGET_FILTER_FIXTURE: &str = r#"{
  "build_label": "target-filter-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [
    {
      "id": "swarm-cluster-35",
      "display_name": "Swarm Cluster 35",
      "family_id": "swarm-cluster",
      "family_name": "Swarm Cluster",
      "class": "hostile",
      "level": 35,
      "hull_type": "interceptor",
      "faction_filter_id": "swarm",
      "faction_filter_label": "Swarm",
      "specialty_ship_ids": ["franklin", "franklin-a"]
    },
    {
      "id": "swarm-horde-40",
      "display_name": "Swarm Horde 40",
      "family_id": "swarm-horde",
      "family_name": "Swarm Horde",
      "class": "hostile",
      "level": 40,
      "hull_type": "armada",
      "faction_filter_id": "swarm",
      "faction_filter_label": "Swarm",
      "specialty_ship_ids": ["franklin", "franklin-a"]
    },
    {
      "id": "independent-marauder-40",
      "display_name": "Independent Marauder 40",
      "family_id": "independent-marauder",
      "family_name": "Independent Marauder",
      "class": "hostile",
      "level": 40,
      "faction": "neutral",
      "hull_type": "explorer"
    }
  ]
}"#;

const TARGET_FILTER_SOURCE_FIXTURE: &str = r#"{
  "build_label": "target-filter-source-fixture",
  "game_data_version": "static-test-v1",
  "research": {},
  "modules": {},
  "forbidden_tech": {},
  "buffs_by_id": {},
  "targets": [
    {
      "id": "acrocanth-40",
      "display_name": "Acrocanth 40",
      "family_id": "acrocanth",
      "family_name": "Acrocanth",
      "class": "hostile",
      "level": 40,
      "hull_type": "battleship",
      "faction_filter_id": "gorn-hunting-pack",
      "faction_filter_label": "Gorn Hunting Pack"
    },
    {
      "id": "alliance-galor-40",
      "display_name": "Alliance Galor-class 40",
      "family_id": "alliance-galor",
      "family_name": "Alliance Galor-class",
      "class": "hostile",
      "level": 40,
      "hull_type": "explorer",
      "specialty_ship_ids": ["3759537032"]
    }
  ]
}"#;
