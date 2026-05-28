use std::borrow::Cow;

use crate::core::buff_summary::SourceCategory;
use crate::core::optimizer::Objective;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    English,
    Pseudo,
}

const LANGUAGES: [Language; 2] = [Language::English, Language::Pseudo];

impl Language {
    pub fn all() -> &'static [Language] {
        &LANGUAGES
    }

    pub const fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Pseudo => "qps",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Pseudo => "Pseudo",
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

pub fn text(language: Language, key: TextKey) -> Cow<'static, str> {
    match language {
        Language::English => Cow::Borrowed(english_text(key)),
        Language::Pseudo => Cow::Owned(pseudo_text(english_text(key))),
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
        Language::English => english,
        Language::Pseudo => pseudo_text(&english),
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

    #[test]
    fn every_text_key_has_english_copy() {
        for key in TextKey::all() {
            assert!(!english_text(*key).trim().is_empty(), "{key:?}");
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
}
