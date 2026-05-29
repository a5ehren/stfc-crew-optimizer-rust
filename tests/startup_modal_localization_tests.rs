#[test]
fn startup_sync_modal_uses_translator_for_visible_chrome() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let main_rs =
        std::fs::read_to_string(manifest_dir.join("src/main.rs")).expect("read main view");

    assert!(main_rs.contains("StartupSyncSetupModal {"));
    assert!(main_rs.contains("translator: Translator"));
    assert!(main_rs.contains("translator.text(TextKey::StartupRequiredPrerequisite)"));
    assert!(main_rs.contains("translator.text(TextKey::StartupConfigureTitle)"));
    assert!(main_rs.contains("translator.text(TextKey::Dismiss)"));
    assert!(main_rs.contains("translator.text(TextKey::StartupModPrereqPrefix)"));
    assert!(main_rs.contains("translator.text(TextKey::StartupModReleasesLink)"));
    assert!(main_rs.contains("translator.text(TextKey::StartupTokenMissingBeforeFile)"));
    assert!(main_rs.contains("translator.text(TextKey::StartupTokenMissingAfterFile)"));
    assert!(main_rs.contains("translator.text(TextKey::CopySettings)"));
    assert!(main_rs.contains("translator.text(TextKey::Copied)"));
    assert!(main_rs.contains("https://github.com/netniV/stfc-mod/releases"));
    assert!(!main_rs.contains("\"Required prerequisite\""));
    assert!(!main_rs.contains("\"Configure STFC Mod Sync\""));
    assert!(!main_rs.contains("\"Dismiss\""));
}
