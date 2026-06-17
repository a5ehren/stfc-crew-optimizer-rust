use std::borrow::Cow;
use std::collections::{HashMap, BTreeMap};
use std::sync::Arc;

use crate::core::buff_summary::SourceCategory;
use crate::core::optimizer::Objective;
use crate::core::static_catalog::{OfficerSpec, ShipSpec, TargetFamily, TargetSpec};
use crate::core::stfc_localization::{StfcLanguage, StfcLocalization};
use fluent_templates::fluent_bundle::FluentValue;
use fluent_templates::{static_loader, Loader};
use unic_langid::{langid, LanguageIdentifier};

static_loader! {
    static APP_LOCALES = {
        locales: "./locales",
        fallback_language: "en",
        // UI chrome comparisons and Dioxus text nodes expect plain strings without
        // Fluent's bidirectional isolation marks.
        customise: |bundle| bundle.set_use_isolating(false),
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    English,
    French,
    German,
    Italian,
    Spanish,
    Portuguese,
    Turkish,
    Russian,
    Japanese,
    Korean,
    ChineseSimplified,
    ChineseTraditional,
    Pseudo,
}

const LANGUAGES: [Language; 13] = [
    Language::English,
    Language::French,
    Language::German,
    Language::Italian,
    Language::Spanish,
    Language::Portuguese,
    Language::Turkish,
    Language::Russian,
    Language::Japanese,
    Language::Korean,
    Language::ChineseSimplified,
    Language::ChineseTraditional,
    Language::Pseudo,
];

impl Language {
    pub fn all() -> &'static [Language] {
        &LANGUAGES
    }

    pub const fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::French => "fr",
            Language::German => "de",
            Language::Italian => "it",
            Language::Spanish => "es",
            Language::Portuguese => "pt",
            Language::Turkish => "tr",
            Language::Russian => "ru",
            Language::Japanese => "ja",
            Language::Korean => "ko",
            Language::ChineseSimplified => "cn",
            Language::ChineseTraditional => "hk",
            Language::Pseudo => "qps",
        }
    }

    pub fn app_locale(self) -> LanguageIdentifier {
        match self {
            Language::English => langid!("en"),
            Language::French => langid!("fr"),
            Language::German => langid!("de"),
            Language::Italian => langid!("it"),
            Language::Spanish => langid!("es"),
            Language::Portuguese => langid!("pt"),
            Language::Turkish => langid!("tr"),
            Language::Russian => langid!("ru"),
            Language::Japanese => langid!("ja"),
            Language::Korean => langid!("ko"),
            Language::ChineseSimplified => langid!("zh-CN"),
            Language::ChineseTraditional => langid!("zh-HK"),
            Language::Pseudo => langid!("en"),
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::French => "Français",
            Language::German => "Deutsch",
            Language::Italian => "Italiano",
            Language::Spanish => "Español",
            Language::Portuguese => "Português",
            Language::Turkish => "Türkçe",
            Language::Russian => "Русский",
            Language::Japanese => "日本語",
            Language::Korean => "한국어",
            Language::ChineseSimplified => "中文（简体）",
            Language::ChineseTraditional => "中文（繁體）",
            Language::Pseudo => "Pseudo (dev)",
        }
    }

    pub const fn stfc_language(self) -> Option<StfcLanguage> {
        match self {
            Language::English => Some(StfcLanguage::En),
            Language::French => Some(StfcLanguage::Fr),
            Language::German => Some(StfcLanguage::De),
            Language::Italian => Some(StfcLanguage::It),
            Language::Spanish => Some(StfcLanguage::Es),
            Language::Portuguese => Some(StfcLanguage::Pt),
            Language::Turkish => Some(StfcLanguage::Tr),
            Language::Russian => Some(StfcLanguage::Ru),
            Language::Japanese => Some(StfcLanguage::Ja),
            Language::Korean => Some(StfcLanguage::Ko),
            Language::ChineseSimplified => Some(StfcLanguage::Cn),
            Language::ChineseTraditional => Some(StfcLanguage::Hk),
            Language::Pseudo => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextKey {
    AppTitle,
    AppSubtitle,
    Refresh,
    LastError,
    Language,
    CommunityModSettings,
    SyncSettingsCopyInstruction,
    Copied,
    CopySettings,
    StartupRequiredPrerequisite,
    StartupConfigureTitle,
    Dismiss,
    StartupModPrereqPrefix,
    StartupModReleasesLink,
    StartupTokenMissingBeforeFile,
    StartupTokenMissingAfterFile,
    About,
    Dashboard,
    Attributions,
    AboutSubtitle,
    StfcLocalization,
    AttributionLcarsTerm,
    AttributionLcarsDescription,
    AttributionAntonioTerm,
    AttributionAntonioDescription,
    AttributionDioxusTerm,
    AttributionDioxusDescription,
    AttributionStarTrekTerm,
    AttributionStarTrekDescription,
    NoSyncCaptured,
    ReceiverUrl,
    SnapshotPath,
    StaticCatalog,
    LastSync,
    CapturedRows,
    BuffModifiers,
    SyncDashboard,
    SyncDashboardSubtitle,
    CombatProjection,
    ReadyShips,
    ReadinessGaps,
    ModifierGaps,
    NoCombatGaps,
    TargetSearch,
    TargetFaction,
    TargetType,
    AllFactions,
    AllTypes,
    GenericFaction,
    SearchByInGameName,
    NoMatchingTargets,
    HostileLevel,
    CrewOptimizer,
    SelectTarget,
    UnknownTarget,
    SelectedTarget,
    NoViableCrewSets,
    CrewWith,
    HullSpent,
    KillsPerHullMetric,
    Captain,
    Officer,
    CapturedSyncTypes,
    NoSyncRows,
    SyncType,
    Rows,
    BuffSummary,
    NoBuffRows,
    KnownTotal,
    Sources,
    Unresolved,
    Category,
    Source,
    Level,
    Value,
    Status,
    Resolved,
    CategoryBuilding,
    CategoryResearch,
    CategoryGlobalBuff,
    CategoryForbiddenTech,
    CategoryUnknown,
    ObjectiveStandardLoot,
    ObjectiveStandardLootPerKill,
    ObjectiveChestLoot,
    ObjectiveFactionReputation,
    ObjectiveKillsPerHull,
    ScoreStandardLootPerHull,
    ScoreStandardLootPerKill,
    ScoreChestLootPerHull,
    ScoreFactionReputationPerHull,
    ScoreKillsPerHull,
}

const TEXT_KEYS: [TextKey; 91] = [
    TextKey::AppTitle,
    TextKey::AppSubtitle,
    TextKey::Refresh,
    TextKey::LastError,
    TextKey::Language,
    TextKey::CommunityModSettings,
    TextKey::SyncSettingsCopyInstruction,
    TextKey::Copied,
    TextKey::CopySettings,
    TextKey::StartupRequiredPrerequisite,
    TextKey::StartupConfigureTitle,
    TextKey::Dismiss,
    TextKey::StartupModPrereqPrefix,
    TextKey::StartupModReleasesLink,
    TextKey::StartupTokenMissingBeforeFile,
    TextKey::StartupTokenMissingAfterFile,
    TextKey::About,
    TextKey::Dashboard,
    TextKey::Attributions,
    TextKey::AboutSubtitle,
    TextKey::StfcLocalization,
    TextKey::AttributionLcarsTerm,
    TextKey::AttributionLcarsDescription,
    TextKey::AttributionAntonioTerm,
    TextKey::AttributionAntonioDescription,
    TextKey::AttributionDioxusTerm,
    TextKey::AttributionDioxusDescription,
    TextKey::AttributionStarTrekTerm,
    TextKey::AttributionStarTrekDescription,
    TextKey::NoSyncCaptured,
    TextKey::ReceiverUrl,
    TextKey::SnapshotPath,
    TextKey::StaticCatalog,
    TextKey::LastSync,
    TextKey::CapturedRows,
    TextKey::BuffModifiers,
    TextKey::SyncDashboard,
    TextKey::SyncDashboardSubtitle,
    TextKey::CombatProjection,
    TextKey::ReadyShips,
    TextKey::ReadinessGaps,
    TextKey::NoCombatGaps,
    TextKey::TargetSearch,
    TextKey::TargetFaction,
    TextKey::TargetType,
    TextKey::AllFactions,
    TextKey::AllTypes,
    TextKey::GenericFaction,
    TextKey::SearchByInGameName,
    TextKey::NoMatchingTargets,
    TextKey::HostileLevel,
    TextKey::CrewOptimizer,
    TextKey::SelectTarget,
    TextKey::UnknownTarget,
    TextKey::SelectedTarget,
    TextKey::NoViableCrewSets,
    TextKey::CrewWith,
    TextKey::HullSpent,
    TextKey::KillsPerHullMetric,
    TextKey::Captain,
    TextKey::Officer,
    TextKey::CapturedSyncTypes,
    TextKey::NoSyncRows,
    TextKey::SyncType,
    TextKey::Rows,
    TextKey::BuffSummary,
    TextKey::NoBuffRows,
    TextKey::KnownTotal,
    TextKey::Sources,
    TextKey::Unresolved,
    TextKey::Category,
    TextKey::Source,
    TextKey::Level,
    TextKey::Value,
    TextKey::Status,
    TextKey::Resolved,
    TextKey::CategoryBuilding,
    TextKey::CategoryResearch,
    TextKey::CategoryGlobalBuff,
    TextKey::CategoryForbiddenTech,
    TextKey::CategoryUnknown,
    TextKey::ObjectiveStandardLoot,
    TextKey::ObjectiveStandardLootPerKill,
    TextKey::ObjectiveChestLoot,
    TextKey::ObjectiveFactionReputation,
    TextKey::ObjectiveKillsPerHull,
    TextKey::ScoreStandardLootPerHull,
    TextKey::ScoreStandardLootPerKill,
    TextKey::ScoreChestLootPerHull,
    TextKey::ScoreFactionReputationPerHull,
    TextKey::ScoreKillsPerHull,
];

impl TextKey {
    pub fn all() -> &'static [TextKey] {
        &TEXT_KEYS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Translator {
    language: Language,
}

impl Translator {
    pub const fn new(language: Language) -> Self {
        Self { language }
    }

    pub const fn language(self) -> Language {
        self.language
    }

    pub fn text(self, key: TextKey) -> Cow<'static, str> {
        text(self.language, key)
    }

    pub fn target_matches(self, count: usize) -> String {
        self.fluent_with_args(
            "target-matches",
            HashMap::from([(Cow::from("count"), FluentValue::from(count as i64))]),
        )
    }

    pub fn unresolved_sources(self, count: usize) -> String {
        self.fluent_with_args(
            "unresolved-sources",
            HashMap::from([(Cow::from("count"), FluentValue::from(count as i64))]),
        )
    }

    pub fn level_label(self, level: u32) -> String {
        self.fluent_with_args(
            "level-label",
            HashMap::from([(Cow::from("level"), FluentValue::from(level as i64))]),
        )
    }

    pub fn level_summary(self, first: u32, last: u32, descriptor: &str) -> String {
        if first == last {
            self.fluent_with_args(
                "level-summary-single",
                HashMap::from([
                    (Cow::from("level"), FluentValue::from(first as i64)),
                    (
                        Cow::from("descriptor"),
                        FluentValue::from(descriptor.to_string()),
                    ),
                ]),
            )
        } else {
            self.fluent_with_args(
                "level-summary-range",
                HashMap::from([
                    (Cow::from("first"), FluentValue::from(first as i64)),
                    (Cow::from("last"), FluentValue::from(last as i64)),
                    (
                        Cow::from("descriptor"),
                        FluentValue::from(descriptor.to_string()),
                    ),
                ]),
            )
        }
    }

    pub fn crew_with(self, side_officers: &str) -> String {
        format!("{} {side_officers}", self.text(TextKey::CrewWith))
    }

    pub fn diagnostic(self, message: &str) -> String {
        dynamic_text(self.language, message.to_string())
    }

    pub fn category_label(self, category: SourceCategory) -> Cow<'static, str> {
        category_label(self.language, category)
    }

    pub fn objective_label(self, objective: Objective) -> Cow<'static, str> {
        objective_label(self.language, objective)
    }

    pub fn objective_score_label(self, objective: Objective) -> Cow<'static, str> {
        objective_score_label(self.language, objective)
    }

    fn fluent_with_args(
        self,
        id: &'static str,
        args: HashMap<Cow<'static, str>, FluentValue<'static>>,
    ) -> String {
        let english = || APP_LOCALES.lookup_with_args(&Language::English.app_locale(), id, &args);
        match self.language {
            Language::Pseudo => pseudo_text(&english()),
            _ => APP_LOCALES.lookup_with_args(&self.language.app_locale(), id, &args),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GameText {
    language: Language,
    localization: Option<Arc<StfcLocalization>>,
}

impl GameText {
    pub const fn new(language: Language, localization: Option<Arc<StfcLocalization>>) -> Self {
        Self {
            language,
            localization,
        }
    }

    pub const fn language(&self) -> Language {
        self.language
    }

    pub fn target_family_name(&self, family: &TargetFamily) -> String {
        self.ship_loca_name(family.loca_id.as_deref())
            .unwrap_or(&family.display_name)
            .to_string()
    }

    pub fn target_name(&self, target: &TargetSpec) -> String {
        let Some(name) = self.ship_loca_name(target.loca_id.as_deref()) else {
            return target.display_name.clone();
        };
        if target.level == 0 {
            name.to_string()
        } else {
            format!("{name} {}", target.level)
        }
    }

    pub fn ship_name(&self, ship: &ShipSpec) -> String {
        self.ship_loca_name(ship.loca_id.as_deref())
            .unwrap_or(&ship.display_name)
            .to_string()
    }

    pub fn officer_name(&self, officer: &OfficerSpec) -> String {
        self.officer_loca_name(officer.loca_id.as_deref())
            .unwrap_or(&officer.display_name)
            .to_string()
    }

    fn ship_loca_name(&self, loca_id: Option<&str>) -> Option<&str> {
        let language = self.language.stfc_language()?;
        let localization = self.localization.as_deref()?;
        localization.ship_name(language, loca_id?)
    }

    fn officer_loca_name(&self, loca_id: Option<&str>) -> Option<&str> {
        let language = self.language.stfc_language()?;
        let localization = self.localization.as_deref()?;
        localization.officer_name(language, loca_id?)
    }
}

pub fn text(language: Language, key: TextKey) -> Cow<'static, str> {
    let id = text_key_id(key);
    match language {
        Language::Pseudo => Cow::Owned(pseudo_text(
            &APP_LOCALES.lookup(&Language::English.app_locale(), id),
        )),
        _ => Cow::Owned(APP_LOCALES.lookup(&language.app_locale(), id)),
    }
}

pub fn category_label(language: Language, category: SourceCategory) -> Cow<'static, str> {
    let key = match category {
        SourceCategory::Building => TextKey::CategoryBuilding,
        SourceCategory::Research => TextKey::CategoryResearch,
        SourceCategory::GlobalBuff => TextKey::CategoryGlobalBuff,
        SourceCategory::ForbiddenTech => TextKey::CategoryForbiddenTech,
        SourceCategory::Unknown => TextKey::CategoryUnknown,
    };
    text(language, key)
}

pub fn objective_label(language: Language, objective: Objective) -> Cow<'static, str> {
    let key = match objective {
        Objective::StandardLoot => TextKey::ObjectiveStandardLoot,
        Objective::StandardLootPerKill => TextKey::ObjectiveStandardLootPerKill,
        Objective::ChestLoot => TextKey::ObjectiveChestLoot,
        Objective::FactionReputation => TextKey::ObjectiveFactionReputation,
        Objective::KillsPerHull => TextKey::ObjectiveKillsPerHull,
    };
    text(language, key)
}

pub fn objective_score_label(language: Language, objective: Objective) -> Cow<'static, str> {
    let key = match objective {
        Objective::StandardLoot => TextKey::ScoreStandardLootPerHull,
        Objective::StandardLootPerKill => TextKey::ScoreStandardLootPerKill,
        Objective::ChestLoot => TextKey::ScoreChestLootPerHull,
        Objective::FactionReputation => TextKey::ScoreFactionReputationPerHull,
        Objective::KillsPerHull => TextKey::ScoreKillsPerHull,
    };
    text(language, key)
}

fn dynamic_text(language: Language, english: String) -> String {
    match language {
        Language::Pseudo => pseudo_text(&english),
        _ => english,
    }
}

fn text_key_id(key: TextKey) -> &'static str {
    match key {
        TextKey::AppTitle => "app-title",
        TextKey::AppSubtitle => "app-subtitle",
        TextKey::Refresh => "refresh",
        TextKey::LastError => "last-error",
        TextKey::Language => "language",
        TextKey::CommunityModSettings => "community-mod-settings",
        TextKey::SyncSettingsCopyInstruction => "sync-settings-copy-instruction",
        TextKey::Copied => "copied",
        TextKey::CopySettings => "copy-settings",
        TextKey::StartupRequiredPrerequisite => "startup-required-prerequisite",
        TextKey::StartupConfigureTitle => "startup-configure-title",
        TextKey::Dismiss => "dismiss",
        TextKey::StartupModPrereqPrefix => "startup-mod-prereq-prefix",
        TextKey::StartupModReleasesLink => "startup-mod-releases-link",
        TextKey::StartupTokenMissingBeforeFile => "startup-token-missing-before-file",
        TextKey::StartupTokenMissingAfterFile => "startup-token-missing-after-file",
        TextKey::About => "about",
        TextKey::Dashboard => "dashboard",
        TextKey::Attributions => "attributions",
        TextKey::AboutSubtitle => "about-subtitle",
        TextKey::StfcLocalization => "stfc-localization",
        TextKey::AttributionLcarsTerm => "attribution-lcars-term",
        TextKey::AttributionLcarsDescription => "attribution-lcars-description",
        TextKey::AttributionAntonioTerm => "attribution-antonio-term",
        TextKey::AttributionAntonioDescription => "attribution-antonio-description",
        TextKey::AttributionDioxusTerm => "attribution-dioxus-term",
        TextKey::AttributionDioxusDescription => "attribution-dioxus-description",
        TextKey::AttributionStarTrekTerm => "attribution-star-trek-term",
        TextKey::AttributionStarTrekDescription => "attribution-star-trek-description",
        TextKey::NoSyncCaptured => "no-sync-captured",
        TextKey::ReceiverUrl => "receiver-url",
        TextKey::SnapshotPath => "snapshot-path",
        TextKey::StaticCatalog => "static-catalog",
        TextKey::LastSync => "last-sync",
        TextKey::CapturedRows => "captured-rows",
        TextKey::BuffModifiers => "buff-modifiers",
        TextKey::SyncDashboard => "sync-dashboard",
        TextKey::SyncDashboardSubtitle => "sync-dashboard-subtitle",
        TextKey::CombatProjection => "combat-projection",
        TextKey::ReadyShips => "ready-ships",
        TextKey::ReadinessGaps => "readiness-gaps",
        TextKey::ModifierGaps => "modifier-gaps",
        TextKey::NoCombatGaps => "no-combat-gaps",
        TextKey::TargetSearch => "target-search",
        TextKey::TargetFaction => "target-faction",
        TextKey::TargetType => "target-type",
        TextKey::AllFactions => "all-factions",
        TextKey::AllTypes => "all-types",
        TextKey::GenericFaction => "generic-faction",
        TextKey::SearchByInGameName => "search-by-in-game-name",
        TextKey::NoMatchingTargets => "no-matching-targets",
        TextKey::HostileLevel => "hostile-level",
        TextKey::CrewOptimizer => "crew-optimizer",
        TextKey::SelectTarget => "select-target",
        TextKey::UnknownTarget => "unknown-target",
        TextKey::SelectedTarget => "selected-target",
        TextKey::NoViableCrewSets => "no-viable-crew-sets",
        TextKey::CrewWith => "crew-with",
        TextKey::HullSpent => "hull-spent",
        TextKey::KillsPerHullMetric => "kills-per-hull-metric",
        TextKey::Captain => "captain",
        TextKey::Officer => "officer",
        TextKey::CapturedSyncTypes => "captured-sync-types",
        TextKey::NoSyncRows => "no-sync-rows",
        TextKey::SyncType => "sync-type",
        TextKey::Rows => "rows",
        TextKey::BuffSummary => "buff-summary",
        TextKey::NoBuffRows => "no-buff-rows",
        TextKey::KnownTotal => "known-total",
        TextKey::Sources => "sources",
        TextKey::Unresolved => "unresolved",
        TextKey::Category => "category",
        TextKey::Source => "source",
        TextKey::Level => "level",
        TextKey::Value => "value",
        TextKey::Status => "status",
        TextKey::Resolved => "resolved",
        TextKey::CategoryBuilding => "category-building",
        TextKey::CategoryResearch => "category-research",
        TextKey::CategoryGlobalBuff => "category-global-buff",
        TextKey::CategoryForbiddenTech => "category-forbidden-tech",
        TextKey::CategoryUnknown => "category-unknown",
        TextKey::ObjectiveStandardLoot => "objective-standard-loot",
        TextKey::ObjectiveStandardLootPerKill => "objective-standard-loot-per-kill",
        TextKey::ObjectiveChestLoot => "objective-chest-loot",
        TextKey::ObjectiveFactionReputation => "objective-faction-reputation",
        TextKey::ObjectiveKillsPerHull => "objective-kills-per-hull",
        TextKey::ScoreStandardLootPerHull => "score-standard-loot-per-hull",
        TextKey::ScoreStandardLootPerKill => "score-standard-loot-per-kill",
        TextKey::ScoreChestLootPerHull => "score-chest-loot-per-hull",
        TextKey::ScoreFactionReputationPerHull => "score-faction-reputation-per-hull",
        TextKey::ScoreKillsPerHull => "score-kills-per-hull",
    }
}

fn pseudo_text(source: &str) -> String {
    let mut expanded = String::with_capacity(source.len() + 8);
    for ch in source.chars() {
        expanded.push(ch);
        if matches!(ch.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u' | 'y') {
            expanded.push(ch);
        }
    }
    format!("[!! {expanded} !!]")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, BTreeMap};
    use std::sync::Arc;

    use crate::core::static_catalog::{
        OfficerSpec, ShipSpec, TargetFamily, TargetLevelOption, TargetSpec,
    };
    use crate::core::stfc_localization::{
        LocalizationCategory, LocalizationCategoryMap, StfcLocalization, SUPPORTED_LANGUAGES,
    };

    #[test]
    fn every_text_key_has_a_fluent_message_id() {
        for key in TextKey::all() {
            assert!(!text_key_id(*key).trim().is_empty(), "{key:?}");
        }
    }

    #[test]
    fn every_text_key_resolves_for_every_app_catalog() {
        for language in Language::all()
            .iter()
            .copied()
            .filter(|language| *language != Language::Pseudo)
        {
            let locale = language.app_locale();
            for key in TextKey::all() {
                let id = text_key_id(*key);
                let rendered = APP_LOCALES.lookup(&locale, id);
                assert!(
                    !rendered.starts_with("Unknown localization key:"),
                    "{language:?}:{locale}:{id} rendered {rendered:?}"
                );
            }
        }
    }

    #[test]
    fn app_locale_mapping_uses_catalog_locale_names() {
        let locales = Language::all()
            .iter()
            .map(|language| language.app_locale().to_string())
            .collect::<Vec<_>>();

        assert!(locales.contains(&"zh-CN".to_string()));
        assert!(locales.contains(&"zh-HK".to_string()));

        for language in Language::all() {
            assert!(
                !Translator::new(*language)
                    .text(TextKey::Refresh)
                    .trim()
                    .is_empty(),
                "{language:?}"
            );
        }
    }

    #[test]
    fn chinese_app_locales_use_intended_catalogs_at_runtime() {
        assert_eq!(
            Translator::new(Language::ChineseSimplified).text(TextKey::Refresh),
            "刷新"
        );
        assert_eq!(
            Translator::new(Language::ChineseTraditional).text(TextKey::Refresh),
            "重新整理"
        );
    }

    #[test]
    fn pseudo_locale_is_visible_for_static_and_dynamic_copy() {
        let translator = Translator::new(Language::Pseudo);

        assert_ne!(
            translator.text(TextKey::Refresh),
            Translator::new(Language::English).text(TextKey::Refresh)
        );
        assert_ne!(
            translator.diagnostic("missing live data"),
            "missing live data"
        );
        assert!(translator.target_matches(2).starts_with("[!! "));
        assert!(translator
            .level_summary(26, 30, "explorer")
            .contains("26-30"));
    }

    #[test]
    fn english_dynamic_copy_handles_plural_counts() {
        let translator = Translator::new(Language::English);

        assert_eq!(translator.target_matches(1), "1 match");
        assert_eq!(translator.target_matches(2), "2 matches");
        assert_eq!(translator.unresolved_sources(1), "1 unresolved source");
        assert_eq!(translator.unresolved_sources(2), "2 unresolved sources");
    }

    #[test]
    fn translator_reads_static_copy_from_fluent_catalogs() {
        assert_eq!(
            Translator::new(Language::English).text(TextKey::Refresh),
            "Refresh"
        );
        assert_eq!(
            Translator::new(Language::French).text(TextKey::Refresh),
            "Actualiser"
        );
        assert_eq!(
            Translator::new(Language::German).text(TextKey::Language),
            "Sprache"
        );
    }

    #[test]
    fn translator_reads_dynamic_copy_from_fluent_catalogs() {
        let english = Translator::new(Language::English);

        assert_eq!(english.target_matches(1), "1 match");
        assert_eq!(english.target_matches(2), "2 matches");
        assert_eq!(english.level_label(39), "Level 39");
        assert_eq!(
            english.level_summary(26, 30, "explorer"),
            "Levels 26-30 explorer"
        );
    }

    #[test]
    fn selectable_languages_include_all_supported_stfc_languages() {
        let selectable = Language::all()
            .iter()
            .filter_map(|language| language.stfc_language())
            .collect::<Vec<_>>();

        assert_eq!(selectable, SUPPORTED_LANGUAGES);
    }

    #[test]
    fn game_text_uses_stfc_loca_ids_for_ship_target_and_officer_names() {
        let game_text = GameText::new(
            Language::French,
            Some(Arc::new(StfcLocalization::from_maps([
                LocalizationCategoryMap {
                    version: "test".to_string(),
                    language: StfcLanguage::Fr,
                    category: LocalizationCategory::Ships,
                    entries: HashMap::from([
                        ("823".to_string(), "OISEAU-DE-PROIE ÉCLAIREUR".to_string()),
                        (
                            "marauder_name_only_45031".to_string(),
                            "Chrysalide actienne".to_string(),
                        ),
                    ]),
                },
                LocalizationCategoryMap {
                    version: "test".to_string(),
                    language: StfcLanguage::Fr,
                    category: LocalizationCategory::OfficerNames,
                    entries: HashMap::from([(
                        "officer_name_54002".to_string(),
                        "Capitaine test".to_string(),
                    )]),
                },
                LocalizationCategoryMap {
                    version: "test".to_string(),
                    language: StfcLanguage::Fr,
                    category: LocalizationCategory::OfficerShortNames,
                    entries: HashMap::new(),
                },
            ]))),
        );
        let family = TargetFamily {
            id: "bird-of-prey-scout".to_string(),
            display_name: "Bird of Prey Scout".to_string(),
            loca_id: Some("823".to_string()),
            target_class: "hostile".to_string(),
            faction: "klingon".to_string(),
            hull_type: "interceptor".to_string(),
            faction_filter_id: "klingon".to_string(),
            faction_filter_label: "Klingon".to_string(),
            target_type_filter_id: "interceptor".to_string(),
            target_type_filter_label: "Interceptor".to_string(),
            portrait_path: None,
            levels: vec![TargetLevelOption {
                target_id: "target-hull-100".to_string(),
                level: 39,
                label: "Level 39".to_string(),
            }],
        };
        let target = TargetSpec {
            id: "target-hull-100".to_string(),
            display_name: "Bird of Prey Scout 39".to_string(),
            loca_id: Some("823".to_string()),
            family_id: "bird-of-prey-scout".to_string(),
            family_name: "Bird of Prey Scout".to_string(),
            target_class: "hostile".to_string(),
            level: 39,
            faction: "klingon".to_string(),
            hull_type: "interceptor".to_string(),
            faction_filter_id: String::new(),
            faction_filter_label: String::new(),
            attack: 0.0,
            defense: 0.0,
            hull: 0.0,
            standard_loot: 0.0,
            chest_loot: 0.0,
            faction_reputation: 0.0,
            ship_slots: 1,
            specialty_ship_id: None,
            specialty_ship_ids: Vec::new(),
            portrait_path: None,
            portrait_art_id: None,
            portrait_internal_id: None,
            portrait_asset_name: None,
            portrait_identifier: None,
        };
        let ship = ShipSpec {
            id: "45031".to_string(),
            display_name: "Actian Chrysalis".to_string(),
            loca_id: Some("45031".to_string()),
            sync_hull_ids: Vec::new(),
            hull_type: "survey".to_string(),
            attack: 0.0,
            defense: 0.0,
            hull: 0.0,
            specialty_target_ids: Vec::new(),
            core_stat_modifiers: Vec::new(),
            portrait_path: None,
            portrait_art_id: None,
            portrait_internal_id: None,
            portrait_asset_name: None,
            portrait_identifier: None,
        };
        let officer = OfficerSpec {
            id: "54002".to_string(),
            display_name: "Test Captain".to_string(),
            loca_id: Some("54002".to_string()),
            rarity: String::new(),
            core_attack: 0.0,
            core_defense: 0.0,
            core_health: 0.0,
            attack_bonus: 0.0,
            defense_bonus: 0.0,
            loot_bonus_by_rank: vec![],
            rep_bonus_by_rank: vec![],
            loot_captain_synergy: vec![],
            synergy_id: None,
            officer_class: None,
            captain_synergy: BTreeMap::new(),
            captain_ability_id: None,
            captain_ability_pvp_only: false,
            captain_ability_non_combat_only: false,
            officer_ability_id: None,
            officer_ability_pvp_only: false,
            officer_ability_non_combat_only: false,
            below_deck_ability_id: None,
            below_deck_ability_pvp_only: false,
            below_deck_ability_non_combat_only: false,
            portrait_path: None,
            portrait_art_id: None,
            portrait_internal_id: None,
            portrait_asset_name: None,
            portrait_identifier: None,
        };

        assert_eq!(
            game_text.target_family_name(&family),
            "OISEAU-DE-PROIE ÉCLAIREUR"
        );
        assert_eq!(
            game_text.target_name(&target),
            "OISEAU-DE-PROIE ÉCLAIREUR 39"
        );
        assert_eq!(game_text.ship_name(&ship), "Chrysalide actienne");
        assert_eq!(game_text.officer_name(&officer), "Capitaine test");
    }
}
