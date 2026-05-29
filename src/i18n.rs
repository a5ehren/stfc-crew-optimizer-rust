use std::borrow::Cow;
use std::sync::Arc;

use crate::core::buff_summary::SourceCategory;
use crate::core::optimizer::Objective;
use crate::core::static_catalog::{OfficerSpec, ShipSpec, TargetFamily, TargetSpec};
use crate::core::stfc_localization::{StfcLanguage, StfcLocalization};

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
    NoCombatGaps,
    TargetSearch,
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

const TEXT_KEYS: [TextKey; 62] = [
    TextKey::AppTitle,
    TextKey::AppSubtitle,
    TextKey::Refresh,
    TextKey::LastError,
    TextKey::Language,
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
        let unit = if count == 1 { "match" } else { "matches" };
        dynamic_text(self.language, format!("{count} {unit}"))
    }

    pub fn unresolved_sources(self, count: usize) -> String {
        let unit = if count == 1 {
            "unresolved source"
        } else {
            "unresolved sources"
        };
        dynamic_text(self.language, format!("{count} {unit}"))
    }

    pub fn level_label(self, level: u32) -> String {
        dynamic_text(
            self.language,
            format!("{} {level}", english_text(TextKey::Level)),
        )
    }

    pub fn level_summary(self, first: u32, last: u32, descriptor: &str) -> String {
        let label = if first == last {
            format!("Level {first} {descriptor}")
        } else {
            format!("Levels {first}-{last} {descriptor}")
        };
        dynamic_text(self.language, label)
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
    match language {
        Language::French => Cow::Borrowed(french_text(key)),
        Language::Pseudo => Cow::Owned(pseudo_text(english_text(key))),
        _ => Cow::Borrowed(english_text(key)),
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

fn english_text(key: TextKey) -> &'static str {
    match key {
        TextKey::AppTitle => "STFC Crew Optimizer",
        TextKey::AppSubtitle => "PvE target search, crew scoring, and current sync state",
        TextKey::Refresh => "Refresh",
        TextKey::LastError => "Last error",
        TextKey::Language => "Language",
        TextKey::NoSyncCaptured => "No sync captured",
        TextKey::ReceiverUrl => "Receiver URL",
        TextKey::SnapshotPath => "Snapshot Path",
        TextKey::StaticCatalog => "Static Catalog",
        TextKey::LastSync => "Last Sync",
        TextKey::CapturedRows => "Captured Rows",
        TextKey::BuffModifiers => "Buff Modifiers",
        TextKey::SyncDashboard => "Sync Dashboard",
        TextKey::SyncDashboardSubtitle => "latest capture and buff state",
        TextKey::CombatProjection => "Combat Projection",
        TextKey::ReadyShips => "Ready Ships",
        TextKey::ReadinessGaps => "Readiness Gaps",
        TextKey::NoCombatGaps => "No combat projection gaps are available.",
        TextKey::TargetSearch => "Target Search",
        TextKey::SearchByInGameName => "Search by in-game name",
        TextKey::NoMatchingTargets => "No matching targets in the compiled catalog.",
        TextKey::HostileLevel => "Hostile level",
        TextKey::CrewOptimizer => "Crew Optimizer",
        TextKey::SelectTarget => "Select a target to run an optimization.",
        TextKey::UnknownTarget => "Unknown target",
        TextKey::SelectedTarget => "Selected target",
        TextKey::NoViableCrewSets => {
            "No viable crew sets yet. Sync ship and officer data to improve coverage."
        }
        TextKey::CrewWith => "with",
        TextKey::HullSpent => "Hull spent",
        TextKey::KillsPerHullMetric => "Kills/hull",
        TextKey::Captain => "Captain",
        TextKey::Officer => "Officer",
        TextKey::CapturedSyncTypes => "Captured Sync Types",
        TextKey::NoSyncRows => "No sync rows have been captured yet.",
        TextKey::SyncType => "Sync type",
        TextKey::Rows => "Rows",
        TextKey::BuffSummary => "Buff Summary",
        TextKey::NoBuffRows => {
            "No building, research, global buff, or forbidden tech rows are available yet."
        }
        TextKey::KnownTotal => "Known total",
        TextKey::Sources => "Sources",
        TextKey::Unresolved => "Unresolved",
        TextKey::Category => "Category",
        TextKey::Source => "Source",
        TextKey::Level => "Level",
        TextKey::Value => "Value",
        TextKey::Status => "Status",
        TextKey::Resolved => "resolved",
        TextKey::CategoryBuilding => "Building",
        TextKey::CategoryResearch => "Research",
        TextKey::CategoryGlobalBuff => "Global buff",
        TextKey::CategoryForbiddenTech => "Forbidden tech",
        TextKey::CategoryUnknown => "Unknown",
        TextKey::ObjectiveStandardLoot => "Standard loot / hull",
        TextKey::ObjectiveStandardLootPerKill => "Standard loot / kill",
        TextKey::ObjectiveChestLoot => "Chest loot",
        TextKey::ObjectiveFactionReputation => "Faction reputation",
        TextKey::ObjectiveKillsPerHull => "Kills per hull",
        TextKey::ScoreStandardLootPerHull => "standard loot per hull",
        TextKey::ScoreStandardLootPerKill => "standard loot per kill",
        TextKey::ScoreChestLootPerHull => "chest loot per hull",
        TextKey::ScoreFactionReputationPerHull => "faction reputation per hull",
        TextKey::ScoreKillsPerHull => "kills per hull",
    }
}

fn french_text(key: TextKey) -> &'static str {
    match key {
        TextKey::AppTitle => "Optimiseur d'equipage STFC",
        TextKey::AppSubtitle => "Recherche de cibles PvE, score d'equipage et etat de synchronisation",
        TextKey::Refresh => "Actualiser",
        TextKey::LastError => "Derniere erreur",
        TextKey::Language => "Langue",
        TextKey::NoSyncCaptured => "Aucune synchronisation capturee",
        TextKey::ReceiverUrl => "URL du recepteur",
        TextKey::SnapshotPath => "Chemin de l'instantane",
        TextKey::StaticCatalog => "Catalogue statique",
        TextKey::LastSync => "Derniere synchro",
        TextKey::CapturedRows => "Lignes capturees",
        TextKey::BuffModifiers => "Modificateurs de bonus",
        TextKey::SyncDashboard => "Tableau de synchronisation",
        TextKey::SyncDashboardSubtitle => "derniere capture et etat des bonus",
        TextKey::CombatProjection => "Projection de combat",
        TextKey::ReadyShips => "Vaisseaux prets",
        TextKey::ReadinessGaps => "Ecarts de preparation",
        TextKey::NoCombatGaps => "Aucun ecart de projection de combat disponible.",
        TextKey::TargetSearch => "Recherche de cible",
        TextKey::SearchByInGameName => "Rechercher par nom en jeu",
        TextKey::NoMatchingTargets => "Aucune cible correspondante dans le catalogue compile.",
        TextKey::HostileLevel => "Niveau hostile",
        TextKey::CrewOptimizer => "Optimiseur d'equipage",
        TextKey::SelectTarget => "Selectionnez une cible pour lancer une optimisation.",
        TextKey::UnknownTarget => "Cible inconnue",
        TextKey::SelectedTarget => "Cible selectionnee",
        TextKey::NoViableCrewSets => {
            "Aucun equipage viable pour le moment. Synchronisez les vaisseaux et les officiers pour ameliorer la couverture."
        }
        TextKey::CrewWith => "avec",
        TextKey::HullSpent => "Coque consommee",
        TextKey::KillsPerHullMetric => "Eliminations/coque",
        TextKey::Captain => "Capitaine",
        TextKey::Officer => "Officier",
        TextKey::CapturedSyncTypes => "Types de synchro captures",
        TextKey::NoSyncRows => "Aucune ligne de synchronisation n'a encore ete capturee.",
        TextKey::SyncType => "Type de synchro",
        TextKey::Rows => "Lignes",
        TextKey::BuffSummary => "Resume des bonus",
        TextKey::NoBuffRows => {
            "Aucune ligne de batiment, recherche, bonus global ou technologie interdite n'est encore disponible."
        }
        TextKey::KnownTotal => "Total connu",
        TextKey::Sources => "Sources",
        TextKey::Unresolved => "Non resolu",
        TextKey::Category => "Categorie",
        TextKey::Source => "Source",
        TextKey::Level => "Niveau",
        TextKey::Value => "Valeur",
        TextKey::Status => "Statut",
        TextKey::Resolved => "resolu",
        TextKey::CategoryBuilding => "Batiment",
        TextKey::CategoryResearch => "Recherche",
        TextKey::CategoryGlobalBuff => "Bonus global",
        TextKey::CategoryForbiddenTech => "Technologie interdite",
        TextKey::CategoryUnknown => "Inconnu",
        TextKey::ObjectiveStandardLoot => "Butin standard / coque",
        TextKey::ObjectiveStandardLootPerKill => "Butin standard / elimination",
        TextKey::ObjectiveChestLoot => "Butin de coffre",
        TextKey::ObjectiveFactionReputation => "Reputation de faction",
        TextKey::ObjectiveKillsPerHull => "Eliminations par coque",
        TextKey::ScoreStandardLootPerHull => "butin standard par coque",
        TextKey::ScoreStandardLootPerKill => "butin standard par elimination",
        TextKey::ScoreChestLootPerHull => "butin de coffre par coque",
        TextKey::ScoreFactionReputationPerHull => "reputation de faction par coque",
        TextKey::ScoreKillsPerHull => "eliminations par coque",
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
    use std::collections::HashMap;
    use std::sync::Arc;

    use crate::core::static_catalog::{
        OfficerSpec, ShipSpec, TargetFamily, TargetLevelOption, TargetSpec,
    };
    use crate::core::stfc_localization::{
        LocalizationCategory, LocalizationCategoryMap, StfcLocalization, SUPPORTED_LANGUAGES,
    };

    #[test]
    fn every_text_key_has_english_copy() {
        for key in TextKey::all() {
            assert!(!english_text(*key).trim().is_empty(), "{key:?}");
        }
    }

    #[test]
    fn every_text_key_has_french_copy() {
        for key in TextKey::all() {
            assert!(!french_text(*key).trim().is_empty(), "{key:?}");
        }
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
    fn french_static_copy_is_visible_in_the_ui() {
        let translator = Translator::new(Language::French);

        assert_eq!(translator.text(TextKey::Language), "Langue");
        assert_eq!(translator.text(TextKey::Refresh), "Actualiser");
        assert_eq!(
            translator.text(TextKey::SyncDashboard),
            "Tableau de synchronisation"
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
    fn non_english_supported_languages_fall_back_to_english_ui_copy() {
        for language in Language::all()
            .iter()
            .copied()
            .filter(|language| language.stfc_language().is_some() && *language != Language::French)
        {
            assert_eq!(Translator::new(language).text(TextKey::Refresh), "Refresh");
        }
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
            attack: 0.0,
            defense: 0.0,
            hull: 0.0,
            standard_loot: 0.0,
            chest_loot: 0.0,
            faction_reputation: 0.0,
            ship_slots: 1,
            specialty_ship_id: None,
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
            attack_bonus: 0.0,
            defense_bonus: 0.0,
            loot_bonus: 0.0,
            rep_bonus: 0.0,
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
