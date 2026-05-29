#[test]
fn about_screen_uses_translator_for_visible_chrome() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let about =
        std::fs::read_to_string(manifest_dir.join("src/views/about.rs")).expect("read about view");

    assert!(about.contains("use_context::<Signal<Language>>()"));
    assert!(about.contains("Translator::new(language())"));
    assert!(about.contains("translator.text(TextKey::About)"));
    assert!(about.contains("translator.text(TextKey::Dashboard)"));
    assert!(about.contains("translator.text(TextKey::Attributions)"));
    assert!(about.contains("translator.text(TextKey::AttributionLcarsDescription)"));
    assert!(about.contains("translator.text(TextKey::AttributionDioxusDescription)"));
    assert!(
        about
            .matches("href: \"https://www.thelcars.com\"")
            .count()
            >= 2
    );
    assert!(!about.contains("\"Attributions\""));
    assert!(!about.contains("\"Dashboard\""));
    assert!(!about.contains("\"UI Framework is Dioxus: https://dioxuslabs.com/\""));
}
