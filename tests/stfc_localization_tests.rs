use std::collections::HashMap;

use stfc_crew_optimizer_rust::core::stfc_localization::{
    parse_localization_response, LocalizationCategory, LocalizationCategoryMap, StfcLanguage,
    StfcLocalization, StfcLocalizationClient,
};

#[test]
fn parses_observed_translation_response_shape() {
    let category = parse_localization_response(
        StfcLanguage::Fr,
        LocalizationCategory::Ships,
        r#"{
          "code": 200,
          "translations": {
            "ships": [
              {
                "id": "",
                "key": "823",
                "modified": "2026-05-29 08:21:38",
                "text": "OISEAU-DE-PROIE ÉCLAIREUR"
              }
            ]
          },
          "version": "4.87.1"
        }"#,
    )
    .expect("observed translation response parses");

    assert_eq!(category.version, "4.87.1");
    assert_eq!(category.language, StfcLanguage::Fr);
    assert_eq!(category.category, LocalizationCategory::Ships);
    assert_eq!(
        category.entries.get("823").map(String::as_str),
        Some("OISEAU-DE-PROIE ÉCLAIREUR")
    );
}

#[test]
fn resolves_officer_name_from_loca_id_join_key() {
    let localization = StfcLocalization::from_maps([LocalizationCategoryMap {
        version: "test".to_string(),
        language: StfcLanguage::En,
        category: LocalizationCategory::OfficerNames,
        entries: HashMap::from([("officer_name_54002".to_string(), "Captain Test".to_string())]),
    }]);

    assert_eq!(
        localization.officer_name(StfcLanguage::En, "54002"),
        Some("Captain Test")
    );
}

#[test]
fn resolves_officer_short_name_from_short_and_full_keys() {
    let localization = StfcLocalization::from_maps([LocalizationCategoryMap {
        version: "test".to_string(),
        language: StfcLanguage::En,
        category: LocalizationCategory::OfficerShortNames,
        entries: HashMap::from([
            (
                "officer_name_short_54002".to_string(),
                "Captain".to_string(),
            ),
            (
                "officer_name_54003".to_string(),
                "Fallback Captain".to_string(),
            ),
        ]),
    }]);

    assert_eq!(
        localization.officer_short_name(StfcLanguage::En, "54002"),
        Some("Captain")
    );
    assert_eq!(
        localization.officer_short_name(StfcLanguage::En, "54003"),
        Some("Fallback Captain")
    );
}

#[test]
fn resolves_ship_name_using_documented_fallback_order() {
    let localization = StfcLocalization::from_maps([LocalizationCategoryMap {
        version: "test".to_string(),
        language: StfcLanguage::Fr,
        category: LocalizationCategory::Ships,
        entries: HashMap::from([
            ("823".to_string(), "OISEAU-DE-PROIE ÉCLAIREUR".to_string()),
            ("ship_name_823".to_string(), "wrong order".to_string()),
            (
                "marauder_name_only_45031".to_string(),
                "Chrysalide actienne".to_string(),
            ),
        ]),
    }]);

    assert_eq!(
        localization.ship_name(StfcLanguage::Fr, "823"),
        Some("OISEAU-DE-PROIE ÉCLAIREUR")
    );
    assert_eq!(
        localization.ship_name(StfcLanguage::Fr, "45031"),
        Some("Chrysalide actienne")
    );
}

#[tokio::test]
async fn caches_category_by_version_language_and_category() {
    let dir = tempfile::tempdir().unwrap();
    let client = StfcLocalizationClient::new(dir.path());
    let map = LocalizationCategoryMap {
        version: "4.87.1".to_string(),
        language: StfcLanguage::Fr,
        category: LocalizationCategory::Ships,
        entries: HashMap::from([("823".to_string(), "OISEAU-DE-PROIE ÉCLAIREUR".to_string())]),
    };

    client
        .save_category(&map)
        .await
        .expect("category cache writes");

    assert!(dir.path().join("fr-ships-4.87.1.json").exists());
    let cached = client
        .load_cached_category(StfcLanguage::Fr, LocalizationCategory::Ships)
        .await
        .expect("category cache reads")
        .expect("cached category exists");

    assert_eq!(cached, map);
}

#[tokio::test]
#[ignore = "hits the live STFC localization CDN"]
async fn live_fetches_french_ship_name() {
    let dir = tempfile::tempdir().unwrap();
    let client = StfcLocalizationClient::new(dir.path());

    let ships = client
        .fetch_category(StfcLanguage::Fr, LocalizationCategory::Ships)
        .await
        .expect("French ships endpoint fetches");

    assert_eq!(
        ships.entries.get("823").map(String::as_str),
        Some("OISEAU-DE-PROIE ÉCLAIREUR")
    );
}
