use std::process::Command;

use serde_json::{json, Value};

#[test]
fn builder_merges_optimizer_overlay_into_generated_catalog() {
    let dir = tempfile::tempdir().expect("temp dir");
    let decoded_dir = dir.path().join("decoded-static");
    std::fs::create_dir(&decoded_dir).expect("decoded dir");
    write_json(
        decoded_dir.join("ResearchSpecs.json"),
        json!({"researchProjects": {}, "researchEffects": {}}),
    );
    write_json(
        decoded_dir.join("StarbaseBuffs.json"),
        json!({"starbaseBuffsSpecs": {}}),
    );
    write_json(
        decoded_dir.join("ForbiddenTechSpecs.json"),
        json!({"forbiddenTechSpecs": []}),
    );
    write_json(
        decoded_dir.join("ForbiddenTechBuffs.json"),
        json!({"forbiddenTechBuffsSpecs": {}}),
    );
    write_json(
        decoded_dir.join("OptimizerCatalog.json"),
        json!({
            "game_data_version": "test-game-data",
            "targets": [{
                "id": "hostile-trader-39",
                "display_name": "Orion Trader 39",
                "class": "hostile",
                "standard_loot": 1200.0
            }],
            "ships": [{
                "id": "ship-botany-bay",
                "display_name": "Botany Bay",
                "sync_hull_ids": ["200"],
                "specialty_target_ids": ["hostile-trader-39"]
            }],
            "officers": [{
                "id": "101",
                "display_name": "Loot Captain",
                "loot_bonus": 0.35
            }]
        }),
    );
    let out_path = dir.path().join("catalog.json");

    let status = Command::new(env!("CARGO_BIN_EXE_build_static_catalog"))
        .arg(&decoded_dir)
        .arg(&out_path)
        .status()
        .expect("run builder");

    assert!(status.success());
    let catalog: Value =
        serde_json::from_slice(&std::fs::read(out_path).expect("read generated catalog"))
            .expect("generated catalog parses");
    assert_eq!(catalog["game_data_version"], "test-game-data");
    assert_eq!(catalog["targets"][0]["display_name"], "Orion Trader 39");
    assert_eq!(catalog["ships"][0]["sync_hull_ids"][0], "200");
    assert_eq!(catalog["officers"][0]["display_name"], "Loot Captain");
}

#[test]
fn builder_generates_level_variants_from_hull_specs() {
    let dir = tempfile::tempdir().expect("temp dir");
    let decoded_dir = dir.path().join("decoded-static");
    std::fs::create_dir(&decoded_dir).expect("decoded dir");
    write_base_static_files(&decoded_dir);
    write_json(
        decoded_dir.join("HullSpecs.json"),
        json!({
            "hullSpecs": {
                "101": {
                    "id": "101",
                    "idStr": "Hull_L39_Explorer_Mar_Orion_Trader",
                    "type": "HULLTYPE_EXPLORER",
                    "grade": 4,
                    "ratingMax": 5000.0,
                    "idRefs": {"artId": "5035", "locaId": "20"},
                    "componentDefaults": ["201", "202", "203", "204"]
                },
                "102": {
                    "id": "102",
                    "idStr": "Hull_L40_Explorer_Mar_Orion_Trader",
                    "type": "HULLTYPE_EXPLORER",
                    "grade": 4,
                    "ratingMax": 6000.0,
                    "idRefs": {"artId": "5035", "locaId": "20"},
                    "componentDefaults": ["201", "202", "203", "204"]
                },
                "999": {
                    "id": "999",
                    "idStr": "Hull_G4_Survey_None_BotanyBay",
                    "name": "BotanyBay",
                    "type": "HULLTYPE_SURVEY",
                    "grade": 4,
                    "ratingMax": 4000.0,
                    "idRefs": {"artId": "7", "locaId": "44"},
                    "componentDefaults": ["202", "203"]
                }
            }
        }),
    );
    write_json(
        decoded_dir.join("ComponentSpecs.json"),
        json!({
            "componentSpecs": {
                "201": {
                    "id": "201",
                    "weaponSpec": {
                        "attack": {
                            "minimumDamage": 100.0,
                            "maximumDamage": 140.0,
                            "shots": 2.0,
                            "coolDown": 1.0
                        }
                    }
                },
                "202": {"id": "202", "armorSpec": {"hp": 1000.0, "plating": 25.0}},
                "203": {"id": "203", "shieldSpec": {"hp": 1500.0, "absorption": 12.0}},
                "204": {"id": "204", "impulseSpec": {"dodge": 18.0}}
            }
        }),
    );
    write_json(
        decoded_dir.join("OfficerSpecs.json"),
        json!({
            "officerSpecs": {
                "107451388": {
                    "id": "107451388",
                    "officerType": "OFFICERTYPE_REGULAROFFICER",
                    "attack": 10,
                    "defense": 20,
                    "health": 30,
                    "officerAbilityId": "401",
                    "idRefs": {"artId": "150", "locaId": "137"}
                },
                "301": {
                    "id": "301",
                    "officerType": "OFFICERTYPE_COMMANDER",
                    "attack": 99,
                    "defense": 99,
                    "health": 99,
                    "idRefs": {"artId": "151", "locaId": "138"}
                }
            }
        }),
    );
    write_json(
        decoded_dir.join("OfficerAbilityBuffSpecs.json"),
        json!({
            "officerAbilitySpecs": {
                "401": {
                    "buffId": "401",
                    "modifierCode": "71001",
                    "rankedValues": [0.25, 0.50],
                    "op": "BUFFOPERATION_MULTIPLYADD"
                }
            }
        }),
    );
    let out_path = dir.path().join("catalog.json");

    let status = Command::new(env!("CARGO_BIN_EXE_build_static_catalog"))
        .arg(&decoded_dir)
        .arg(&out_path)
        .status()
        .expect("run builder");

    assert!(status.success());
    let catalog: Value =
        serde_json::from_slice(&std::fs::read(out_path).expect("read generated catalog"))
            .expect("generated catalog parses");
    assert_eq!(catalog["targets"].as_array().expect("targets").len(), 2);
    assert_eq!(catalog["targets"][0]["family_name"], "Orion Trader");
    assert_eq!(catalog["targets"][0]["level"], 39);
    assert_eq!(catalog["targets"][0]["loca_id"], "20");
    assert_eq!(catalog["targets"][0]["portrait_art_id"], "5035");
    assert_eq!(catalog["targets"][0]["hull_type"], "explorer");
    assert_eq!(catalog["targets"][0]["attack"], 240.0);
    assert_eq!(catalog["targets"][0]["hull"], 2500.0);
    assert_eq!(catalog["targets"][0]["standard_loot"], 100.0);
    assert_eq!(catalog["targets"][0]["chest_loot"], 100.0);
    assert_eq!(catalog["targets"][0]["faction_reputation"], 100.0);
    assert!(catalog["targets"][0]["defense"].as_f64().expect("defense") > 50.0);
    assert_eq!(catalog["ships"].as_array().expect("ships").len(), 1);
    assert_eq!(catalog["ships"][0]["display_name"], "Botany Bay");
    assert_eq!(catalog["ships"][0]["loca_id"], "44");
    assert_eq!(catalog["ships"][0]["sync_hull_ids"][0], "999");
    assert_eq!(catalog["ships"][0]["portrait_art_id"], "7");
    assert_eq!(catalog["officers"].as_array().expect("officers").len(), 1);
    assert!(catalog["officers"][0]["display_name"]
        .as_str()
        .expect("officer display name")
        .contains("Kirk"));
    assert_eq!(catalog["officers"][0]["loca_id"], "137");
    assert_eq!(catalog["officers"][0]["portrait_art_id"], "150");
    assert_eq!(catalog["officers"][0]["attack_bonus"], 0.1);
    assert_eq!(catalog["officers"][0]["loot_bonus"], 0.5);
}

#[test]
fn builder_uses_localized_hull_names_before_internal_tokens() {
    let dir = tempfile::tempdir().expect("temp dir");
    let decoded_dir = dir.path().join("decoded-static");
    std::fs::create_dir(&decoded_dir).expect("decoded dir");
    write_base_static_files(&decoded_dir);
    write_json(
        decoded_dir.join("LocalizationCacheData.json"),
        json!({
            "language": "en",
            "categories": {
                "1": {
                    "info": {"name": "ships"},
                    "translations": {
                        "78100": {"key": "78100", "text": "Hijacked Mayflower"}
                    }
                }
            }
        }),
    );
    write_json(
        decoded_dir.join("HullSpecs.json"),
        json!({
            "hullSpecs": {
                "1004214067": {
                    "id": "1004214067",
                    "idStr": "Hull_L26_Explorer_WOK_Core",
                    "name": "Hull_L26_Explorer_WOK_Core",
                    "type": "HULLTYPE_EXPLORER",
                    "ratingMax": 5000.0,
                    "idRefs": {"artId": "34", "locaId": "78100"},
                    "componentDefaults": ["201", "202", "203", "204"]
                },
                "3376611577": {
                    "id": "3376611577",
                    "idStr": "Hull_G3_Explorer_Fed_FED_KID_Aug",
                    "name": "FED_KID_Aug",
                    "type": "HULLTYPE_EXPLORER",
                    "ratingMax": 4000.0,
                    "idRefs": {"artId": "34", "locaId": "78100"},
                    "componentDefaults": ["201", "202", "203", "204"]
                }
            }
        }),
    );
    write_json(
        decoded_dir.join("ComponentSpecs.json"),
        json!({
            "componentSpecs": {
                "201": {"id": "201", "weaponSpec": {"attack": {"minimumDamage": 100.0, "maximumDamage": 140.0, "shots": 2.0}}},
                "202": {"id": "202", "armorSpec": {"hp": 1000.0, "plating": 25.0}},
                "203": {"id": "203", "shieldSpec": {"hp": 1500.0, "absorption": 12.0}},
                "204": {"id": "204", "impulseSpec": {"dodge": 18.0}}
            }
        }),
    );
    let out_path = dir.path().join("catalog.json");

    let status = Command::new(env!("CARGO_BIN_EXE_build_static_catalog"))
        .arg(&decoded_dir)
        .arg(&out_path)
        .status()
        .expect("run builder");

    assert!(status.success());
    let catalog: Value =
        serde_json::from_slice(&std::fs::read(out_path).expect("read generated catalog"))
            .expect("generated catalog parses");
    assert_eq!(catalog["targets"][0]["family_name"], "Hijacked Mayflower");
    assert_eq!(
        catalog["targets"][0]["display_name"],
        "Hijacked Mayflower 26"
    );
    assert_eq!(catalog["ships"][0]["display_name"], "Hijacked Mayflower");
}

#[test]
fn builder_uses_stfc_localization_cache_for_ships_and_officers() {
    let dir = tempfile::tempdir().expect("temp dir");
    let decoded_dir = dir.path().join("decoded-static");
    let cache_dir = dir.path().join("stfc-localization-cache");
    std::fs::create_dir(&decoded_dir).expect("decoded dir");
    std::fs::create_dir(&cache_dir).expect("cache dir");
    write_base_static_files(&decoded_dir);
    write_stfc_localization_cache(
        &cache_dir,
        "fr",
        "ships",
        json!({
            "823": "OISEAU-DE-PROIE ÉCLAIREUR",
            "ship_name_823": "wrong order",
            "marauder_name_only_45031": "Chrysalide actienne"
        }),
    );
    write_stfc_localization_cache(
        &cache_dir,
        "fr",
        "officer_names",
        json!({
            "officer_name_54002": "Capitaine test"
        }),
    );
    write_stfc_localization_cache(&cache_dir, "fr", "officer_short_names", json!({}));
    write_json(
        decoded_dir.join("HullSpecs.json"),
        json!({
            "hullSpecs": {
                "100": {
                    "id": "100",
                    "idStr": "Hull_L39_Interceptor_Brg_Tactical_Cube",
                    "name": "Hull_L39_Interceptor_Brg_Tactical_Cube",
                    "type": "HULLTYPE_INTERCEPTOR",
                    "ratingMax": 5000.0,
                    "idRefs": {"artId": "34", "locaId": "823"},
                    "componentDefaults": ["201", "202", "203", "204"]
                },
                "200": {
                    "id": "200",
                    "idStr": "Hull_G5_Survey_None_ActianChrysalis",
                    "name": "Hull_G5_Survey_None_ActianChrysalis",
                    "type": "HULLTYPE_SURVEY",
                    "ratingMax": 4000.0,
                    "idRefs": {"artId": "35", "locaId": "45031"},
                    "componentDefaults": ["201", "202", "203", "204"]
                }
            }
        }),
    );
    write_json(
        decoded_dir.join("ComponentSpecs.json"),
        json!({
            "componentSpecs": {
                "201": {"id": "201", "weaponSpec": {"attack": {"minimumDamage": 100.0, "maximumDamage": 140.0, "shots": 2.0}}},
                "202": {"id": "202", "armorSpec": {"hp": 1000.0, "plating": 25.0}},
                "203": {"id": "203", "shieldSpec": {"hp": 1500.0, "absorption": 12.0}},
                "204": {"id": "204", "impulseSpec": {"dodge": 18.0}}
            }
        }),
    );
    write_json(
        decoded_dir.join("OfficerSpecs.json"),
        json!({
            "officerSpecs": {
                "54002": {
                    "id": "54002",
                    "officerType": "OFFICERTYPE_REGULAROFFICER",
                    "attack": 10,
                    "defense": 20,
                    "health": 30,
                    "idRefs": {"artId": "-1", "locaId": "54002"}
                }
            }
        }),
    );
    let out_path = dir.path().join("catalog.json");

    let status = Command::new(env!("CARGO_BIN_EXE_build_static_catalog"))
        .arg(&decoded_dir)
        .arg(&out_path)
        .arg("--stfc-localization-cache-dir")
        .arg(&cache_dir)
        .arg("--stfc-language")
        .arg("fr")
        .status()
        .expect("run builder");

    assert!(status.success());
    let catalog: Value =
        serde_json::from_slice(&std::fs::read(out_path).expect("read generated catalog"))
            .expect("generated catalog parses");
    assert_eq!(
        catalog["targets"][0]["family_name"],
        "OISEAU-DE-PROIE ÉCLAIREUR"
    );
    assert_eq!(
        catalog["targets"][0]["display_name"],
        "OISEAU-DE-PROIE ÉCLAIREUR 39"
    );
    assert_eq!(catalog["targets"][0]["loca_id"], "823");
    assert_eq!(catalog["ships"][0]["display_name"], "Chrysalide actienne");
    assert_eq!(catalog["ships"][0]["loca_id"], "45031");
    assert_eq!(catalog["officers"][0]["display_name"], "Capitaine test");
    assert_eq!(catalog["officers"][0]["loca_id"], "54002");
}

#[test]
fn builder_uses_existing_localization_cache_for_officer_loca_ids() {
    let dir = tempfile::tempdir().expect("temp dir");
    let decoded_dir = dir.path().join("decoded-static");
    std::fs::create_dir(&decoded_dir).expect("decoded dir");
    write_base_static_files(&decoded_dir);
    write_json(
        decoded_dir.join("LocalizationCacheData.json"),
        json!({
            "language": "en",
            "categories": {
                "1": {
                    "info": {"name": "officer_names"},
                    "translations": {
                        "officer_name_54002": {
                            "key": "officer_name_54002",
                            "text": "Localized Captain"
                        }
                    }
                }
            }
        }),
    );
    write_json(
        decoded_dir.join("OfficerSpecs.json"),
        json!({
            "officerSpecs": {
                "54002": {
                    "id": "54002",
                    "officerType": "OFFICERTYPE_REGULAROFFICER",
                    "attack": 10,
                    "defense": 20,
                    "health": 30,
                    "idRefs": {"artId": "-1", "locaId": "54002"}
                }
            }
        }),
    );
    let out_path = dir.path().join("catalog.json");

    let status = Command::new(env!("CARGO_BIN_EXE_build_static_catalog"))
        .arg(&decoded_dir)
        .arg(&out_path)
        .status()
        .expect("run builder");

    assert!(status.success());
    let catalog: Value =
        serde_json::from_slice(&std::fs::read(out_path).expect("read generated catalog"))
            .expect("generated catalog parses");
    assert_eq!(catalog["officers"][0]["display_name"], "Localized Captain");
}

fn write_base_static_files(decoded_dir: &std::path::Path) {
    write_json(
        decoded_dir.join("ResearchSpecs.json"),
        json!({"researchProjects": {}, "researchEffects": {}}),
    );
    write_json(
        decoded_dir.join("StarbaseBuffs.json"),
        json!({"starbaseBuffsSpecs": {}}),
    );
    write_json(
        decoded_dir.join("ForbiddenTechSpecs.json"),
        json!({"forbiddenTechSpecs": []}),
    );
    write_json(
        decoded_dir.join("ForbiddenTechBuffs.json"),
        json!({"forbiddenTechBuffsSpecs": {}}),
    );
}

fn write_json(path: impl AsRef<std::path::Path>, value: Value) {
    std::fs::write(
        path,
        serde_json::to_vec_pretty(&value).expect("serialize fixture"),
    )
    .expect("write fixture");
}

fn write_stfc_localization_cache(
    cache_dir: &std::path::Path,
    language: &str,
    category: &str,
    entries: Value,
) {
    write_json(
        cache_dir.join(format!("{language}-{category}-4.87.1.json")),
        json!({
            "version": "4.87.1",
            "language": language,
            "category": category,
            "entries": entries
        }),
    );
}
