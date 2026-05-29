use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use fluent_templates::fluent_bundle::FluentValue;
use fluent_templates::{static_loader, Loader};
use stfc_crew_optimizer_rust::i18n::Language;
use unic_langid::langid;

static_loader! {
    static LOCALES = {
        locales: "./locales",
        fallback_language: "en",
        customise: |bundle| bundle.set_use_isolating(false),
    };
}

fn locales_under_test() -> BTreeSet<String> {
    Language::all()
        .iter()
        .map(|language| language.app_locale().to_string())
        .collect()
}

#[test]
fn fluent_locale_catalogs_exist_for_all_app_languages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    for locale in locales_under_test() {
        assert!(
            root.join(&locale).join("app.ftl").exists(),
            "missing locale catalog {locale}"
        );
    }
}

#[test]
fn english_catalog_loads_through_static_loader() {
    assert_eq!(
        LOCALES.lookup(&langid!("en"), "app-title"),
        "STFC Crew Optimizer"
    );
    assert_eq!(LOCALES.lookup(&langid!("en"), "refresh"), "Refresh");
    assert_eq!(LOCALES.lookup(&langid!("fr"), "refresh"), "Actualiser");
    assert_eq!(LOCALES.lookup(&langid!("de"), "language"), "Sprache");
    assert_eq!(LOCALES.lookup(&langid!("es"), "dashboard"), "Panel");
    assert_eq!(LOCALES.lookup(&langid!("ja"), "captain"), "艦長");
    assert_eq!(
        LOCALES.lookup(&langid!("zh-CN"), "copy-settings"),
        "复制设置"
    );
    assert_eq!(
        LOCALES.lookup(&langid!("zh-HK"), "copy-settings"),
        "複製設定"
    );
}

#[test]
fn locale_catalogs_have_same_message_ids_as_english() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    let english = message_ids(&root.join("en").join("app.ftl"));
    for locale in locales_under_test()
        .into_iter()
        .filter(|locale| locale != "en")
    {
        let ids = message_ids(&root.join(&locale).join("app.ftl"));
        assert_eq!(ids, english, "message id mismatch in {locale}");
    }
}

fn message_ids(path: &Path) -> BTreeSet<String> {
    let text = std::fs::read_to_string(path).expect("read fluent catalog");
    text.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(id, _)| id.trim())
        .filter(|id| !id.is_empty() && !id.starts_with('#') && !id.starts_with('-'))
        .map(str::to_string)
        .collect()
}

#[test]
fn dynamic_messages_accept_expected_arguments() {
    let lang = langid!("en");
    let count_one_args: HashMap<Cow<'static, str>, FluentValue<'static>> =
        HashMap::from([(Cow::from("count"), 1.into())]);
    assert_eq!(
        LOCALES.lookup_with_args(&lang, "target-matches", &count_one_args),
        "1 match"
    );

    let count_two_args: HashMap<Cow<'static, str>, FluentValue<'static>> =
        HashMap::from([(Cow::from("count"), 2.into())]);
    assert_eq!(
        LOCALES.lookup_with_args(&lang, "target-matches", &count_two_args),
        "2 matches"
    );

    assert_eq!(
        LOCALES.lookup_with_args(&lang, "unresolved-sources", &count_one_args),
        "1 unresolved source"
    );
    assert_eq!(
        LOCALES.lookup_with_args(&lang, "unresolved-sources", &count_two_args),
        "2 unresolved sources"
    );

    let level_args: HashMap<Cow<'static, str>, FluentValue<'static>> =
        HashMap::from([(Cow::from("level"), 39.into())]);
    assert_eq!(
        LOCALES.lookup_with_args(&lang, "level-label", &level_args),
        "Level 39"
    );

    let summary_single_args: HashMap<Cow<'static, str>, FluentValue<'static>> = HashMap::from([
        (Cow::from("level"), 39.into()),
        (Cow::from("descriptor"), "explorer".into()),
    ]);
    assert_eq!(
        LOCALES.lookup_with_args(&lang, "level-summary-single", &summary_single_args),
        "Level 39 explorer"
    );

    let summary_range_args: HashMap<Cow<'static, str>, FluentValue<'static>> = HashMap::from([
        (Cow::from("first"), 26.into()),
        (Cow::from("last"), 30.into()),
        (Cow::from("descriptor"), "explorer".into()),
    ]);
    assert_eq!(
        LOCALES.lookup_with_args(&lang, "level-summary-range", &summary_range_args),
        "Levels 26-30 explorer"
    );
}

#[test]
fn dynamic_messages_render_arguments_for_all_app_languages() {
    let count_one_args: HashMap<Cow<'static, str>, FluentValue<'static>> =
        HashMap::from([(Cow::from("count"), 1.into())]);
    let count_two_args: HashMap<Cow<'static, str>, FluentValue<'static>> =
        HashMap::from([(Cow::from("count"), 2.into())]);
    let level_args: HashMap<Cow<'static, str>, FluentValue<'static>> =
        HashMap::from([(Cow::from("level"), 39.into())]);
    let summary_single_args: HashMap<Cow<'static, str>, FluentValue<'static>> = HashMap::from([
        (Cow::from("level"), 39.into()),
        (Cow::from("descriptor"), "explorer".into()),
    ]);
    let summary_range_args: HashMap<Cow<'static, str>, FluentValue<'static>> = HashMap::from([
        (Cow::from("first"), 26.into()),
        (Cow::from("last"), 30.into()),
        (Cow::from("descriptor"), "explorer".into()),
    ]);

    for locale in locales_under_test() {
        let lang = locale.parse().expect("valid locale under test");

        assert_dynamic_message(
            &locale,
            "target-matches",
            LOCALES.lookup_with_args(&lang, "target-matches", &count_one_args),
            &["1"],
        );
        assert_dynamic_message(
            &locale,
            "target-matches",
            LOCALES.lookup_with_args(&lang, "target-matches", &count_two_args),
            &["2"],
        );
        assert_dynamic_message(
            &locale,
            "unresolved-sources",
            LOCALES.lookup_with_args(&lang, "unresolved-sources", &count_one_args),
            &["1"],
        );
        assert_dynamic_message(
            &locale,
            "unresolved-sources",
            LOCALES.lookup_with_args(&lang, "unresolved-sources", &count_two_args),
            &["2"],
        );
        assert_dynamic_message(
            &locale,
            "level-label",
            LOCALES.lookup_with_args(&lang, "level-label", &level_args),
            &["39"],
        );
        assert_dynamic_message(
            &locale,
            "level-summary-single",
            LOCALES.lookup_with_args(&lang, "level-summary-single", &summary_single_args),
            &["39", "explorer"],
        );
        assert_dynamic_message(
            &locale,
            "level-summary-range",
            LOCALES.lookup_with_args(&lang, "level-summary-range", &summary_range_args),
            &["26", "30", "explorer"],
        );
    }

    let ru = langid!("ru");
    assert_eq!(
        LOCALES.lookup_with_args(&ru, "target-matches", &count_two_args),
        "2 совп."
    );
    assert_eq!(
        LOCALES.lookup_with_args(&ru, "unresolved-sources", &count_two_args),
        "2 неразр. источн."
    );
}

fn assert_dynamic_message(locale: &str, id: &str, rendered: String, expected_parts: &[&str]) {
    for expected in expected_parts {
        assert!(
            rendered.contains(expected),
            "{locale}:{id} did not contain {expected:?}: {rendered:?}"
        );
    }

    for raw_variable in ["$count", "$level", "$descriptor", "$first", "$last"] {
        assert!(
            !rendered.contains(raw_variable),
            "{locale}:{id} rendered raw Fluent variable {raw_variable}: {rendered:?}"
        );
    }
}
