use std::path::Path;

#[test]
fn fluent_locale_catalogs_exist_for_all_app_languages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    for locale in [
        "en", "fr", "de", "it", "es", "pt", "tr", "ru", "ja", "ko", "zh-CN", "zh-HK",
    ] {
        assert!(
            root.join(locale).join("app.ftl").exists(),
            "missing locale catalog {locale}"
        );
    }
}
