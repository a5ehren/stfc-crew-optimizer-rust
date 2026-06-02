use stfc_crew_optimizer_rust::core::combat_static_catalog::{CombatStaticCatalog, HullType};

#[test]
fn generator_parses_decoded_static_shapes() {
    let temp = tempfile::tempdir().expect("temp dir");
    let decoded_dir = temp.path().join("decoded-static");
    std::fs::create_dir(&decoded_dir).expect("decoded static dir");

    std::fs::write(
        decoded_dir.join("HullSpecs.json"),
        r#"{
          "hullSpecs": {
            "hull-1": {
              "id": "hull-1",
              "type": "HULLTYPE_BATTLESHIP",
              "componentDefaults": ["armor-1", "-1", "shield-1", "engine-1", "weapon-1"],
              "shipBonuses": ["bonus-1"],
              "idRefs": { "locaId": "hull-name" }
            },
            "hull-2": {
              "id": "hull-2",
              "idStr": "Hull_G4_Destroyer_None_Defiant",
              "componentDefaults": ["armor-1", "shield-1", "engine-1", "weapon-1"]
            },
            "hull-3": {
              "id": "hull-3",
              "idStr": "Hull_L54_Interceptor_Mar_Dominion",
              "componentDefaults": ["armor-1", "shield-1", "engine-1", "weapon-1"]
            }
          }
        }"#,
    )
    .expect("write hull specs");
    std::fs::write(
        decoded_dir.join("ComponentSpecs.json"),
        r#"{
          "componentSpecs": {
            "armor-1": {
              "id": "armor-1",
              "armorSpec": { "hp": "1000", "plating": "200" }
            },
            "shield-1": {
              "id": "shield-1",
              "shieldSpec": { "hp": "500", "absorption": "120", "mitigation": "0.8" }
            },
            "engine-1": {
              "id": "engine-1",
              "impulseSpec": { "dodge": "70" }
            },
            "weapon-1": {
              "id": "weapon-1",
              "weaponSpec": {
                "attack": {
                  "minimumDamage": "100",
                  "maximumDamage": "300",
                  "shots": "2",
                  "warmUp": "1",
                  "coolDown": "2",
                  "accuracy": "90",
                  "penetration": "80",
                  "modulation": "60",
                  "critChance": "0.1",
                  "critModifier": "1.5"
                }
              },
              "3": {
                "tier": 3,
                "statModifiers": {
                  "66": "1000",
                  "67": "100"
                }
              }
            }
          }
        }"#,
    )
    .expect("write component specs");
    std::fs::write(
        decoded_dir.join("ShipTierSpecs.json"),
        r#"{
          "shipTierSpecs": {
            "hull-1": {
              "tierStatModifiers": {
                "2": {
                  "tier": 2,
                  "statModifiers": {
                    "60": "25",
                    "61": "100",
                    "11": "7",
                    "-3": "10",
                    "-2": "12",
                    "6": "9",
                    "7": "8",
                    "8": "6",
                    "9": "0.2",
                    "10": "1.7"
                  }
                }
              }
            }
          }
        }"#,
    )
    .expect("write ship tier specs");
    std::fs::write(
        decoded_dir.join("ClientShipStatLookupSpecs.json"),
        r#"{
          "clientShipStatLookupSpecs": {
            "shipStats": [
              {
                "level": 40,
                "battleshipAccuracy": 116174,
                "battleshipPenetration": 19362,
                "battleshipModulation": 19362,
                "battleshipDodge": 19362,
                "battleshipPlating": 19362,
                "battleshipAbsorption": 77449,
                "destroyerAccuracy": 19362,
                "destroyerPenetration": 19362,
                "destroyerModulation": 116174,
                "destroyerDodge": 19362,
                "destroyerPlating": 77449,
                "destroyerAbsorption": 19362,
                "explorerAccuracy": 19362,
                "explorerPenetration": 116174,
                "explorerModulation": 19362,
                "explorerDodge": 77449,
                "explorerPlating": 19362,
                "explorerAbsorption": 19362,
                "surveyAccuracy": 51633,
                "surveyPenetration": 51633,
                "surveyModulation": 51633,
                "surveyDodge": 38725,
                "surveyPlating": 38725,
                "surveyAbsorption": 38725
              }
            ]
          }
        }"#,
    )
    .expect("write client ship stat lookup specs");
    std::fs::write(
        decoded_dir.join("ShipBonusBuffSpecs.json"),
        r#"{
          "shipBonusSpecs": {
            "bonus-1": {
              "buffId": "bonus-1",
              "modifierCode": "61",
              "op": "BUFFOPERATION_ADD",
              "rankedBuffValues": ["5", "10"],
              "targetCode": 1,
              "triggerCode": 25,
              "conditionCodes": [17],
              "attributes": { "factionId": "hostile-faction" },
              "showPercentage": false,
              "idRefs": { "locaId": "bonus-name" }
            },
            "hull-3": {
              "buffId": "hull-3",
              "modifierCode": "2",
              "op": "BUFFOPERATION_MULTIPLYADD",
              "rankedBuffValues": ["1.0"],
              "targetCode": 1,
              "triggerCode": 25,
              "idRefs": { "locaId": "implicit-bonus-name" }
            }
          }
        }"#,
    )
    .expect("write ship bonus specs");
    std::fs::write(
        decoded_dir.join("ResearchSpecs.json"),
        r#"{
          "researchProjects": {
            "research-1": {
              "id": "research-1",
              "buffEffectsIds": ["research-buff-1"],
              "idRefs": {"locaId": "research-name"}
            },
            "research-effectless": {
              "id": "research-effectless",
              "idRefs": {"locaId": "effectless-name"}
            }
          },
          "researchEffects": {
            "research-buff-1": {
              "buffId": "research-buff-1",
              "modifierCode": "2",
              "op": "BUFFOPERATION_MULTIPLYADD",
              "rankedBuffValues": ["0.25"],
              "idRefs": { "locaId": "research-buff-name" }
            }
          }
        }"#,
    )
    .expect("write research specs");
    std::fs::write(
        decoded_dir.join("StarbaseBuffs.json"),
        r#"{
          "starbaseBuffsSpecs": {
            "module-buff-1": {
              "buffId": "module-buff-1",
              "attributes": { "moduleId": "module-1" },
              "modifierCode": "61",
              "op": "BUFFOPERATION_ADD",
              "rankedBuffValues": ["15", "30"],
              "idRefs": { "locaId": "module-name" }
            }
          }
        }"#,
    )
    .expect("write starbase buffs");
    std::fs::write(
        decoded_dir.join("OfficerAbilityBuffSpecs.json"),
        r#"{
          "officerAbilitySpecs": {
            "ability-buff-1": {
              "buffId": "ability-buff-1",
              "modifierCode": "9",
              "op": "BUFFOPERATION_MULTIPLYADD",
              "rankedBuffValues": ["0.15"],
              "idRefs": { "locaId": "ability-buff-name" }
            }
          }
        }"#,
    )
    .expect("write officer ability buffs");
    std::fs::write(
        decoded_dir.join("ConsumableBuffs.json"),
        r#"{
          "consumableBuffsSpecs": {
            "consumable-buff-1": {
              "buffId": "consumable-buff-1",
              "modifierCode": "2",
              "op": "BUFFOPERATION_MULTIPLYADD",
              "rankedBuffValues": ["0.4"],
              "idRefs": { "locaId": "consumable-buff-name" }
            }
          }
        }"#,
    )
    .expect("write consumable buffs");
    std::fs::write(
        decoded_dir.join("ForbiddenTechSpecs.json"),
        r#"{
          "forbiddenTechSpecs": [
            {
              "id": "ft-1",
              "idRefs": { "locaId": "forbidden-tech-name" },
              "tiers": [
                { "tier": 1, "buffEffectsIds": ["ft-buff-1"] }
              ]
            }
          ]
        }"#,
    )
    .expect("write forbidden tech specs");
    std::fs::write(
        decoded_dir.join("ForbiddenTechBuffs.json"),
        r#"{
          "forbiddenTechBuffsSpecs": {
            "ft-buff-1": {
              "buffId": "ft-buff-1",
              "modifierCode": "7",
              "op": "BUFFOPERATION_MULTIPLYADD",
              "rankedBuffValues": ["0.2"],
              "idRefs": { "locaId": "forbidden-tech-buff-name" }
            }
          }
        }"#,
    )
    .expect("write forbidden tech buffs");

    let out_path = temp.path().join("combat.compact.json");
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_build_combat_static_catalog"))
        .arg(&decoded_dir)
        .arg(&out_path)
        .status()
        .expect("run generator");
    assert!(status.success());

    let json = std::fs::read_to_string(out_path).expect("read generated catalog");
    let catalog = CombatStaticCatalog::from_json(&json).expect("generated catalog parses");

    assert_eq!(
        catalog.hulls["hull-1"].default_component_ids,
        ["armor-1", "shield-1", "engine-1", "weapon-1"]
    );
    assert_eq!(catalog.hulls["hull-1"].ship_bonus_ids, ["bonus-1"]);
    assert_eq!(catalog.hulls["hull-2"].hull_type, HullType::Destroyer);
    assert_eq!(catalog.hulls["hull-3"].hull_type, HullType::Interceptor);
    assert_eq!(catalog.hulls["hull-3"].ship_bonus_ids, ["hull-3"]);
    assert_eq!(catalog.components["armor-1"].stats.hull_hp, 1000.0);
    assert_eq!(catalog.components["armor-1"].stats.armor_plating, 200.0);
    assert_eq!(catalog.components["shield-1"].stats.shield_hp, 500.0);
    assert_eq!(
        catalog.components["shield-1"].stats.shield_absorption,
        120.0
    );
    assert_eq!(catalog.components["shield-1"].stats.shield_mitigation, 0.8);
    assert_eq!(catalog.components["engine-1"].stats.dodge, 70.0);

    let weapon = catalog.components["weapon-1"]
        .weapon
        .as_ref()
        .expect("weapon parsed");
    assert_eq!(weapon.minimum_damage, 100.0);
    assert_eq!(weapon.maximum_damage, 300.0);
    assert_eq!(weapon.shots, 2.0);
    assert_eq!(weapon.warm_up, 1);
    assert_eq!(weapon.cooldown, 2);
    assert_eq!(weapon.accuracy, 90.0);
    assert_eq!(weapon.penetration, 80.0);
    assert_eq!(weapon.modulation, 60.0);
    assert_eq!(weapon.crit_chance, 0.1);
    assert_eq!(weapon.crit_modifier, 1.5);

    let tier = &catalog.ship_tier_modifiers["hull-1"]["2"];
    assert_eq!(tier.shield_hp, 25.0);
    assert_eq!(tier.hull_hp, 100.0);
    assert_eq!(tier.dodge, 7.0);
    assert_eq!(tier.armor_plating, 10.0);
    assert_eq!(tier.shield_absorption, 12.0);
    assert_eq!(tier.accuracy, 9.0);
    assert_eq!(tier.armor_piercing, 8.0);
    assert_eq!(tier.shield_piercing, 6.0);
    assert_eq!(tier.crit_chance, 0.2);
    assert_eq!(tier.crit_modifier, 1.7);
    assert!(!catalog.ship_tier_modifiers["hull-1"].contains_key("3"));
    let lookup = &catalog.client_ship_stat_lookup["40"]["HULLTYPE_DESTROYER"];
    assert_eq!(lookup.armor_plating, 77449.0);
    assert_eq!(lookup.shield_absorption, 19362.0);
    assert_eq!(lookup.dodge, 19362.0);

    let effects = &catalog.modifier_effects["bonus-1"];
    assert_eq!(effects[0].modifier_code, "61");
    assert_eq!(effects[0].values, [5.0, 10.0]);
    assert_eq!(effects[0].target_code.as_deref(), Some("1"));
    assert_eq!(effects[0].trigger_code.as_deref(), Some("25"));
    assert_eq!(effects[0].condition_codes, ["17"]);
    assert_eq!(
        effects[0].attributes["factionId"].as_str(),
        Some("hostile-faction")
    );
    let module_effects = &catalog.modifier_effects["module-1"];
    assert_eq!(module_effects[0].source_id, "module-1");
    assert_eq!(module_effects[0].modifier_code, "61");
    assert_eq!(module_effects[0].values, [15.0, 30.0]);
    let forbidden_tech_effects = &catalog.modifier_effects["ft-1"];
    assert_eq!(forbidden_tech_effects[0].source_id, "ft-1");
    assert_eq!(forbidden_tech_effects[0].modifier_code, "7");
    assert_eq!(forbidden_tech_effects[0].values, [0.2]);
    let research_effects = &catalog.modifier_effects["research-buff-1"];
    assert_eq!(research_effects[0].source_id, "research-1");
    assert_eq!(research_effects[0].modifier_code, "2");
    assert_eq!(research_effects[0].values, [0.25]);
    let ability_effects = &catalog.modifier_effects["ability-buff-1"];
    assert_eq!(ability_effects[0].source_id, "ability-buff-1");
    assert_eq!(ability_effects[0].modifier_code, "9");
    assert_eq!(ability_effects[0].values, [0.15]);
    let consumable_effects = &catalog.modifier_effects["consumable-buff-1"];
    assert_eq!(consumable_effects[0].source_id, "consumable-buff-1");
    assert_eq!(consumable_effects[0].modifier_code, "2");
    assert_eq!(consumable_effects[0].values, [0.4]);
    assert!(catalog.modifier_effects["research-effectless"].is_empty());
}

#[test]
fn resolves_static_ship_from_synced_hull_components_tier_and_level() {
    let catalog =
        CombatStaticCatalog::from_json(FIXTURE_WITH_CLIENT_LOOKUP).expect("fixture catalog parses");

    let ship = catalog
        .static_ship(
            "hull-1",
            &[
                "armor-1".to_string(),
                "shield-1".to_string(),
                "engine-1".to_string(),
                "weapon-1".to_string(),
            ],
            2,
            40,
        )
        .expect("ship resolves");

    assert_eq!(ship.hull.id, "hull-1");
    assert_eq!(ship.hull.hull_type, HullType::Destroyer);
    assert_eq!(ship.base.hull_hp, 1100.0);
    assert_eq!(ship.base.shield_hp, 500.0);
    assert_eq!(ship.base.armor_plating, 210.0);
    assert_eq!(ship.base.shield_absorption, 120.0);
    assert_eq!(ship.base.dodge, 70.0);
    assert_eq!(ship.base.accuracy, 90.0);
    assert_eq!(ship.weapons[0].id, "weapon-1");

    let lookup = ship
        .client_ship_lookup_base
        .expect("client lookup stats resolve for level and hull type");
    assert_eq!(lookup.armor_plating, 77449.0);
    assert_eq!(lookup.shield_absorption, 19362.0);
    assert_eq!(lookup.dodge, 19362.0);
}

#[test]
fn reports_missing_static_ship_inputs() {
    let catalog = CombatStaticCatalog::from_json(FIXTURE).expect("fixture catalog parses");

    let err = catalog
        .static_ship("missing-hull", &[], 1, 1)
        .expect_err("missing hull fails");

    assert_eq!(err.to_string(), "missing static hull missing-hull");
}

#[test]
fn rejects_invalid_static_combat_numbers() {
    let error = CombatStaticCatalog::from_json(INVALID_NUMBERS_FIXTURE)
        .expect_err("invalid combat numbers fail catalog load");

    assert!(error.to_string().contains("component armor-1 hull_hp"));
}

#[test]
fn rejects_invalid_static_weapon_schedule() {
    let error = CombatStaticCatalog::from_json(INVALID_WEAPON_FIXTURE)
        .expect_err("invalid weapon schedule fails catalog load");

    assert!(error.to_string().contains("weapon weapon-1 shots"));
}

#[test]
fn loads_embedded_combat_catalog() {
    let catalog = CombatStaticCatalog::embedded().expect("embedded combat catalog parses");

    assert!(!catalog.build_label.is_empty());
    assert!(!catalog.hulls.is_empty());
    assert!(!catalog.components.is_empty());
}

const FIXTURE: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {
    "hull-1": {
      "id": "hull-1",
      "name": "Test Battleship",
      "hull_type": "HULLTYPE_BATTLESHIP",
      "default_component_ids": ["armor-1", "shield-1", "engine-1", "weapon-1"]
    }
  },
  "components": {
    "armor-1": {
      "id": "armor-1",
      "name": "Armor",
      "component_type": "COMPONENTTYPE_ARMOR",
      "hull_hp": 1000.0,
      "armor_plating": 200.0
    },
    "shield-1": {
      "id": "shield-1",
      "name": "Shield",
      "component_type": "COMPONENTTYPE_SHIELD",
      "shield_hp": 500.0,
      "shield_absorption": 120.0,
      "shield_mitigation": 0.8
    },
    "engine-1": {
      "id": "engine-1",
      "name": "Engine",
      "component_type": "COMPONENTTYPE_IMPULSE",
      "dodge": 70.0
    },
    "weapon-1": {
      "id": "weapon-1",
      "name": "Weapon",
      "component_type": "COMPONENTTYPE_WEAPON",
      "weapon": {
        "minimum_damage": 100.0,
        "maximum_damage": 300.0,
        "shots": 2.0,
        "warm_up": 1,
        "cooldown": 2,
        "accuracy": 90.0,
        "penetration": 80.0,
        "modulation": 60.0,
        "crit_chance": 0.1,
        "crit_modifier": 1.5
      }
    }
  },
  "ship_tier_modifiers": {
    "hull-1": {
      "2": {
        "hull_hp": 100.0,
        "armor_plating": 10.0
      }
    }
  },
  "modifier_effects": {}
}"#;

const FIXTURE_WITH_CLIENT_LOOKUP: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {
    "hull-1": {
      "id": "hull-1",
      "name": "Test Battleship",
      "hull_type": "HULLTYPE_DESTROYER",
      "default_component_ids": ["armor-1", "shield-1", "engine-1", "weapon-1"]
    }
  },
  "components": {
    "armor-1": {
      "id": "armor-1",
      "name": "Armor",
      "component_type": "COMPONENTTYPE_ARMOR",
      "hull_hp": 1000.0,
      "armor_plating": 200.0
    },
    "shield-1": {
      "id": "shield-1",
      "name": "Shield",
      "component_type": "COMPONENTTYPE_SHIELD",
      "shield_hp": 500.0,
      "shield_absorption": 120.0,
      "shield_mitigation": 0.8
    },
    "engine-1": {
      "id": "engine-1",
      "name": "Engine",
      "component_type": "COMPONENTTYPE_IMPULSE",
      "dodge": 70.0
    },
    "weapon-1": {
      "id": "weapon-1",
      "name": "Weapon",
      "component_type": "COMPONENTTYPE_WEAPON",
      "weapon": {
        "minimum_damage": 100.0,
        "maximum_damage": 300.0,
        "shots": 2.0,
        "warm_up": 1,
        "cooldown": 2,
        "accuracy": 90.0,
        "penetration": 80.0,
        "modulation": 60.0,
        "crit_chance": 0.1,
        "crit_modifier": 1.5
      }
    }
  },
  "ship_tier_modifiers": {
    "hull-1": {
      "2": {
        "hull_hp": 100.0,
        "armor_plating": 10.0
      }
    }
  },
  "client_ship_stat_lookup": {
    "40": {
      "HULLTYPE_DESTROYER": {
        "armor_plating": 77449.0,
        "shield_absorption": 19362.0,
        "dodge": 19362.0,
        "accuracy": 19362.0,
        "armor_piercing": 19362.0,
        "shield_piercing": 116174.0
      }
    }
  },
  "modifier_effects": {}
}"#;

const INVALID_NUMBERS_FIXTURE: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {
    "hull-1": {
      "id": "hull-1",
      "name": "Test Battleship",
      "hull_type": "HULLTYPE_BATTLESHIP",
      "default_component_ids": ["armor-1"]
    }
  },
  "components": {
    "armor-1": {
      "id": "armor-1",
      "name": "Armor",
      "component_type": "COMPONENTTYPE_ARMOR",
      "hull_hp": -1.0
    }
  },
  "ship_tier_modifiers": {},
  "modifier_effects": {}
}"#;

const INVALID_WEAPON_FIXTURE: &str = r#"{
  "build_label": "combat-fixture",
  "hulls": {
    "hull-1": {
      "id": "hull-1",
      "name": "Test Battleship",
      "hull_type": "HULLTYPE_BATTLESHIP",
      "default_component_ids": ["weapon-1"]
    }
  },
  "components": {
    "weapon-1": {
      "id": "weapon-1",
      "name": "Weapon",
      "component_type": "COMPONENTTYPE_WEAPON",
      "weapon": {
        "minimum_damage": 100.0,
        "maximum_damage": 300.0,
        "shots": 0.0,
        "warm_up": 1,
        "cooldown": 1,
        "accuracy": 90.0,
        "penetration": 80.0,
        "modulation": 60.0,
        "crit_chance": 0.1,
        "crit_modifier": 1.5
      }
    }
  },
  "ship_tier_modifiers": {},
  "modifier_effects": {}
}"#;
