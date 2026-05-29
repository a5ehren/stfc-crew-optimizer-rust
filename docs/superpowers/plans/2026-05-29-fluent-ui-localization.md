# Fluent UI Localization Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace hardcoded UI chrome strings with embedded Fluent catalogs for every selectable STFC language, while keeping STFC game-data localization separate and `loca_id` based.

**Architecture:** Use `fluent-templates` `static_loader!` for compile-time embedded UI catalogs under `locales/<locale>/app.ftl`. Keep `GameText` as the STFC ship/officer/target-name adapter and replace `Translator` internals with an `AppLocalizer` that reads Fluent messages through typed Rust message ids. Dioxus continues to store the selected `Language` in a `Signal`; components re-render because they read that signal and construct a language-scoped localizer.

**Tech Stack:** Rust 2021, Dioxus 0.7, `fluent-templates 0.14`, `unic-langid 0.9`, existing STFC CDN localization client, existing Rust tests.

---

## File Structure

- Modify `Cargo.toml`: add Fluent dependencies.
- Create `locales/en/app.ftl`: source UI catalog in English.
- Create `locales/fr/app.ftl`, `locales/de/app.ftl`, `locales/it/app.ftl`, `locales/es/app.ftl`, `locales/pt/app.ftl`, `locales/tr/app.ftl`, `locales/ru/app.ftl`, `locales/ja/app.ftl`, `locales/ko/app.ftl`, `locales/zh-CN/app.ftl`, `locales/zh-HK/app.ftl`: Codex-generated machine translations.
- Modify `src/i18n.rs`: keep `Language`, `TextKey`, `Translator`, and `GameText`; replace handwritten UI string match tables with Fluent lookup helpers.
- Modify `src/views/dashboard.rs`: route hardcoded dashboard chrome through `Translator`.
- Modify `src/views/about.rs`: consume `Signal<Language>` and route About text through `Translator`.
- Modify `src/main.rs`: route startup modal text through `Translator` by consuming the selected language signal.
- Create `tests/app_localization_catalog_tests.rs`: validate catalog presence, parseability, key parity, and variable parity.
- Modify `tests/dashboard_layout_tests.rs`: assert Fluent-backed localizer usage and no remaining hardcoded UI labels in dashboard.
- Create `tests/about_localization_tests.rs`: assert About screen uses translator keys.
- Modify `README.md`: document app UI catalogs separately from STFC game-name localization.

## Message Ids

Use kebab-case Fluent ids. Keep Rust enum names unchanged where possible.

Static ids:

```text
app-title
app-subtitle
refresh
last-error
language
no-sync-captured
receiver-url
snapshot-path
static-catalog
last-sync
captured-rows
buff-modifiers
sync-dashboard
sync-dashboard-subtitle
combat-projection
ready-ships
readiness-gaps
no-combat-gaps
target-search
search-by-in-game-name
no-matching-targets
hostile-level
crew-optimizer
select-target
unknown-target
selected-target
no-viable-crew-sets
crew-with
hull-spent
kills-per-hull-metric
captain
officer
captured-sync-types
no-sync-rows
sync-type
rows
buff-summary
no-buff-rows
known-total
sources
unresolved
category
source
level
value
status
resolved
category-building
category-research
category-global-buff
category-forbidden-tech
category-unknown
objective-standard-loot
objective-standard-loot-per-kill
objective-chest-loot
objective-faction-reputation
objective-kills-per-hull
score-standard-loot-per-hull
score-standard-loot-per-kill
score-chest-loot-per-hull
score-faction-reputation-per-hull
score-kills-per-hull
community-mod-settings
sync-settings-copy-instruction
copied
copy-settings
about
dashboard
attributions
about-subtitle
attribution-lcars-term
attribution-lcars-description
attribution-antonio-term
attribution-antonio-description
attribution-dioxus-term
attribution-dioxus-description
attribution-star-trek-term
attribution-star-trek-description
startup-required-prerequisite
startup-configure-title
dismiss
startup-mod-prereq-prefix
startup-mod-releases-link
startup-token-missing-before-file
startup-token-missing-after-file
stfc-localization
```

Dynamic ids:

```text
target-matches
unresolved-sources
level-label
level-summary-single
level-summary-range
```

---

### Task 1: Add Fluent Dependencies And Catalog Smoke Test

**Files:**
- Modify: `Cargo.toml`
- Create: `tests/app_localization_catalog_tests.rs`

- [ ] **Step 1: Write the failing catalog dependency test**

Create `tests/app_localization_catalog_tests.rs`:

```rust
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
```

- [ ] **Step 2: Run the test to verify it fails**

Run:

```bash
cargo test --test app_localization_catalog_tests fluent_locale_catalogs_exist_for_all_app_languages
```

Expected: FAIL with `missing locale catalog en`.

- [ ] **Step 3: Add dependencies**

Edit `Cargo.toml`:

```toml
fluent-templates = "0.14"
unic-langid = { version = "0.9", features = ["macros"] }
```

- [ ] **Step 4: Create empty catalog directories**

Create these files with one temporary message each so the existence test passes:

```text
locales/en/app.ftl
locales/fr/app.ftl
locales/de/app.ftl
locales/it/app.ftl
locales/es/app.ftl
locales/pt/app.ftl
locales/tr/app.ftl
locales/ru/app.ftl
locales/ja/app.ftl
locales/ko/app.ftl
locales/zh-CN/app.ftl
locales/zh-HK/app.ftl
```

Initial content for each file:

```fluent
app-title = STFC Crew Optimizer
```

- [ ] **Step 5: Run the test to verify it passes**

Run:

```bash
cargo test --test app_localization_catalog_tests fluent_locale_catalogs_exist_for_all_app_languages
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock locales tests/app_localization_catalog_tests.rs
git commit -m "test: add fluent locale catalog skeleton"
```

---

### Task 2: Add English Source Catalog And Fluent Validation

**Files:**
- Modify: `locales/en/app.ftl`
- Modify: `tests/app_localization_catalog_tests.rs`

- [ ] **Step 1: Replace `locales/en/app.ftl` with the complete English source catalog**

Use this exact English catalog as the translation source of truth:

```fluent
app-title = STFC Crew Optimizer
app-subtitle = PvE target search, crew scoring, and current sync state
refresh = Refresh
last-error = Last error
language = Language
no-sync-captured = No sync captured
receiver-url = Receiver URL
snapshot-path = Snapshot Path
static-catalog = Static Catalog
last-sync = Last Sync
captured-rows = Captured Rows
buff-modifiers = Buff Modifiers
sync-dashboard = Sync Dashboard
sync-dashboard-subtitle = latest capture and buff state
combat-projection = Combat Projection
ready-ships = Ready Ships
readiness-gaps = Readiness Gaps
no-combat-gaps = No combat projection gaps are available.
target-search = Target Search
search-by-in-game-name = Search by in-game name
no-matching-targets = No matching targets in the compiled catalog.
hostile-level = Hostile level
crew-optimizer = Crew Optimizer
select-target = Select a target to run an optimization.
unknown-target = Unknown target
selected-target = Selected target
no-viable-crew-sets = No viable crew sets yet. Sync ship and officer data to improve coverage.
crew-with = with
hull-spent = Hull spent
kills-per-hull-metric = Kills/hull
captain = Captain
officer = Officer
captured-sync-types = Captured Sync Types
no-sync-rows = No sync rows have been captured yet.
sync-type = Sync type
rows = Rows
buff-summary = Buff Summary
no-buff-rows = No building, research, global buff, or forbidden tech rows are available yet.
known-total = Known total
sources = Sources
unresolved = Unresolved
category = Category
source = Source
level = Level
value = Value
status = Status
resolved = resolved
category-building = Building
category-research = Research
category-global-buff = Global buff
category-forbidden-tech = Forbidden tech
category-unknown = Unknown
objective-standard-loot = Standard loot / hull
objective-standard-loot-per-kill = Standard loot / kill
objective-chest-loot = Chest loot
objective-faction-reputation = Faction reputation
objective-kills-per-hull = Kills per hull
score-standard-loot-per-hull = standard loot per hull
score-standard-loot-per-kill = standard loot per kill
score-chest-loot-per-hull = chest loot per hull
score-faction-reputation-per-hull = faction reputation per hull
score-kills-per-hull = kills per hull
community-mod-settings = Community Mod Settings
sync-settings-copy-instruction = Copy this target into community_patch_settings.toml.
copied = Copied
copy-settings = Copy settings
about = About
dashboard = Dashboard
attributions = Attributions
about-subtitle = Local desktop tooling for inspecting STFC account state and derived buff summaries.
attribution-lcars-term = LCARS visual template
attribution-lcars-description = LCARS Inspired Website Template by www.TheLCARS.com.
attribution-antonio-term = Antonio typeface
attribution-antonio-description = Antonio font by Vernon Adams and the Antonio Project Authors, licensed under the SIL Open Font License 1.1.
attribution-dioxus-term = UI framework
attribution-dioxus-description = UI Framework is Dioxus: https://dioxuslabs.com/
attribution-star-trek-term = Star Trek and STFC references
attribution-star-trek-description = Star Trek, Star Trek Fleet Command, LCARS, and related names or assets are property of their respective owners. This project is unofficial and unaffiliated.
startup-required-prerequisite = Required prerequisite
startup-configure-title = Configure STFC Mod Sync
dismiss = Dismiss
startup-mod-prereq-prefix = Install or update the STFC community mod before syncing:
startup-mod-releases-link = STFC mod releases
startup-token-missing-before-file = No crew-optimizer sync token was configured. Add this target to
startup-token-missing-after-file = :
stfc-localization = STFC localization

target-matches = { $count ->
    [one] { $count } match
   *[other] { $count } matches
}
unresolved-sources = { $count ->
    [one] { $count } unresolved source
   *[other] { $count } unresolved sources
}
level-label = Level { $level }
level-summary-single = Level { $level } { $descriptor }
level-summary-range = Levels { $first }-{ $last } { $descriptor }
```

- [ ] **Step 2: Extend catalog tests to parse Fluent and compare keys**

Replace `tests/app_localization_catalog_tests.rs` with:

```rust
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use fluent_templates::{static_loader, Loader};
use unic_langid::langid;

static_loader! {
    static LOCALES = {
        locales: "./locales",
        fallback_language: "en",
        customise: |bundle| bundle.set_use_isolating(false),
    };
}

const LOCALES_UNDER_TEST: &[&str] = &[
    "en", "fr", "de", "it", "es", "pt", "tr", "ru", "ja", "ko", "zh-CN", "zh-HK",
];

#[test]
fn fluent_locale_catalogs_exist_for_all_app_languages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    for locale in LOCALES_UNDER_TEST {
        assert!(
            root.join(locale).join("app.ftl").exists(),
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
}

#[test]
fn locale_catalogs_have_same_message_ids_as_english() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    let english = message_ids(&root.join("en").join("app.ftl"));
    for locale in LOCALES_UNDER_TEST.iter().copied().filter(|locale| *locale != "en") {
        let ids = message_ids(&root.join(locale).join("app.ftl"));
        assert_eq!(ids, english, "message id mismatch in {locale}");
    }
}

fn message_ids(path: &PathBuf) -> BTreeSet<String> {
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
    let count_args = BTreeMap::from([(String::from("count"), 2.into())]);
    assert_eq!(
        LOCALES.lookup_with_args(&lang, "target-matches", &count_args),
        "2 matches"
    );

    let level_args = BTreeMap::from([(String::from("level"), 39.into())]);
    assert_eq!(
        LOCALES.lookup_with_args(&lang, "level-label", &level_args),
        "Level 39"
    );
}
```

- [ ] **Step 3: Run the tests to verify partial failure**

Run:

```bash
cargo test --test app_localization_catalog_tests
```

Expected: `locale_catalogs_have_same_message_ids_as_english` FAILS because non-English catalogs still only contain `app-title`.

- [ ] **Step 4: Commit**

```bash
git add locales/en/app.ftl tests/app_localization_catalog_tests.rs
git commit -m "test: define app fluent source catalog"
```

---

### Task 3: Generate Complete Machine-Translated Fluent Catalogs

**Files:**
- Modify: `locales/fr/app.ftl`
- Modify: `locales/de/app.ftl`
- Modify: `locales/it/app.ftl`
- Modify: `locales/es/app.ftl`
- Modify: `locales/pt/app.ftl`
- Modify: `locales/tr/app.ftl`
- Modify: `locales/ru/app.ftl`
- Modify: `locales/ja/app.ftl`
- Modify: `locales/ko/app.ftl`
- Modify: `locales/zh-CN/app.ftl`
- Modify: `locales/zh-HK/app.ftl`

- [ ] **Step 1: Translate the complete English catalog**

Codex creates every non-English `app.ftl` from `locales/en/app.ftl`.

Translation rules:
- Translate UI chrome naturally for a desktop utility.
- Preserve product names and external names: `STFC`, `Star Trek Fleet Command`, `LCARS`, `Dioxus`, `Antonio`, `www.TheLCARS.com`, `community_patch_settings.toml`.
- Preserve every Fluent id exactly.
- Preserve every variable exactly: `$count`, `$level`, `$descriptor`, `$first`, `$last`.
- Preserve plural/select structures. The category names `[one]` and `[other]` must not be translated.
- Keep URLs unchanged.
- For `zh-CN`, use Simplified Chinese.
- For `zh-HK`, use Traditional Chinese.
- For `fr`, replace the current rough ASCII French copy with normal accented French in Fluent.

- [ ] **Step 2: Run catalog parity and parse tests**

Run:

```bash
cargo test --test app_localization_catalog_tests
```

Expected: PASS.

- [ ] **Step 3: Spot-check representative translations**

Add these assertions to `english_catalog_loads_through_static_loader`:

```rust
assert_eq!(LOCALES.lookup(&langid!("fr"), "refresh"), "Actualiser");
assert_eq!(LOCALES.lookup(&langid!("de"), "language"), "Sprache");
assert_eq!(LOCALES.lookup(&langid!("es"), "dashboard"), "Panel");
assert_eq!(LOCALES.lookup(&langid!("ja"), "captain"), "艦長");
assert_eq!(LOCALES.lookup(&langid!("zh-CN"), "copy-settings"), "复制设置");
assert_eq!(LOCALES.lookup(&langid!("zh-HK"), "copy-settings"), "複製設定");
```

- [ ] **Step 4: Run the tests again**

Run:

```bash
cargo test --test app_localization_catalog_tests
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add locales tests/app_localization_catalog_tests.rs
git commit -m "feat: add machine translated app fluent catalogs"
```

---

### Task 4: Replace Handwritten UI String Tables With Fluent

**Files:**
- Modify: `src/i18n.rs`
- Test: `src/i18n.rs` module tests

- [ ] **Step 1: Write failing tests for Fluent-backed Translator**

In `src/i18n.rs`, update tests:

```rust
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
```

Remove the old `non_english_supported_languages_fall_back_to_english_ui_copy` test because non-English UI copy will no longer fall back by design.

- [ ] **Step 2: Run tests to verify they fail before implementation**

Run:

```bash
cargo test i18n::tests --lib
```

Expected: FAIL because German still falls back to English.

- [ ] **Step 3: Add Fluent loader and language locale mapping**

Add to `src/i18n.rs`:

```rust
use std::collections::BTreeMap;

use fluent_templates::{static_loader, Loader};
use unic_langid::{langid, LanguageIdentifier};

static_loader! {
    static APP_LOCALES = {
        locales: "./locales",
        fallback_language: "en",
        customise: |bundle| bundle.set_use_isolating(false),
    };
}
```

Add this method to `impl Language`:

```rust
pub const fn app_locale(self) -> LanguageIdentifier {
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
```

- [ ] **Step 4: Add TextKey to Fluent id mapping**

Replace `english_text` and `french_text` with:

```rust
fn text_key_id(key: TextKey) -> &'static str {
    match key {
        TextKey::AppTitle => "app-title",
        TextKey::AppSubtitle => "app-subtitle",
        TextKey::Refresh => "refresh",
        TextKey::LastError => "last-error",
        TextKey::Language => "language",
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
        TextKey::NoCombatGaps => "no-combat-gaps",
        TextKey::TargetSearch => "target-search",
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
```

- [ ] **Step 5: Implement Fluent lookup helpers**

Replace the body of `text` and dynamic methods with:

```rust
pub fn text(language: Language, key: TextKey) -> Cow<'static, str> {
    let value = APP_LOCALES.lookup(&language.app_locale(), text_key_id(key));
    match language {
        Language::Pseudo => Cow::Owned(pseudo_text(&value)),
        _ => Cow::Owned(value),
    }
}

fn fluent_text(language: Language, id: &str, args: Option<&BTreeMap<String, fluent_templates::fluent_bundle::FluentValue<'_>>>) -> String {
    let value = match args {
        Some(args) => APP_LOCALES.lookup_with_args(&language.app_locale(), id, args),
        None => APP_LOCALES.lookup(&language.app_locale(), id),
    };
    match language {
        Language::Pseudo => pseudo_text(&value),
        _ => value,
    }
}
```

Then update `Translator::target_matches`, `unresolved_sources`, `level_label`, and `level_summary` to call `lookup_with_args` using the dynamic ids from this plan.

- [ ] **Step 6: Run tests**

Run:

```bash
cargo test i18n::tests --lib
cargo test --test app_localization_catalog_tests
```

Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add src/i18n.rs tests/app_localization_catalog_tests.rs
git commit -m "feat: back app translator with fluent catalogs"
```

---

### Task 5: Localize Remaining Dashboard Chrome

**Files:**
- Modify: `src/i18n.rs`
- Modify: `src/views/dashboard.rs`
- Modify: `tests/dashboard_layout_tests.rs`

- [ ] **Step 1: Write failing layout guards**

Update `tests/dashboard_layout_tests.rs` with assertions:

```rust
assert!(dashboard.contains("translator.text(TextKey::CommunityModSettings)"));
assert!(dashboard.contains("translator.text(TextKey::CopySettings)"));
assert!(dashboard.contains("translator.text(TextKey::Copied)"));
assert!(dashboard.contains("translator.text(TextKey::About)"));
assert!(dashboard.contains("translator.text(TextKey::StfcLocalization)"));
assert!(!dashboard.contains("\"Community Mod Settings\""));
assert!(!dashboard.contains("\"Copy this target into community_patch_settings.toml.\""));
assert!(!dashboard.contains("\"STFC localization\""));
```

- [ ] **Step 2: Run the focused layout test to verify failure**

Run:

```bash
cargo test --test dashboard_layout_tests sync_dashboard_is_collapsible_above_horizontal_optimizer_panes
```

Expected: FAIL on missing `TextKey::CommunityModSettings`.

- [ ] **Step 3: Add TextKey variants**

Add variants to `TextKey` and `TEXT_KEYS`:

```rust
CommunityModSettings,
SyncSettingsCopyInstruction,
Copied,
CopySettings,
About,
StfcLocalization,
```

Map them in `text_key_id`:

```rust
TextKey::CommunityModSettings => "community-mod-settings",
TextKey::SyncSettingsCopyInstruction => "sync-settings-copy-instruction",
TextKey::Copied => "copied",
TextKey::CopySettings => "copy-settings",
TextKey::About => "about",
TextKey::StfcLocalization => "stfc-localization",
```

- [ ] **Step 4: Replace dashboard hardcoded strings**

In `src/views/dashboard.rs`, replace:

```rust
"About"
"STFC localization"
"Community Mod Settings"
"Copy this target into community_patch_settings.toml."
"Copied"
"Copy settings"
```

with local variables from `translator.text(...)` inside the relevant components.

For `SyncSettingsCopyPanel`, change the signature to:

```rust
fn SyncSettingsCopyPanel(setup: CommunityPatchSetup, translator: Translator) -> Element
```

and call:

```rust
let title = translator.text(TextKey::CommunityModSettings).to_string();
let instruction = translator.text(TextKey::SyncSettingsCopyInstruction).to_string();
let copied_label = translator.text(TextKey::Copied).to_string();
let copy_label = translator.text(TextKey::CopySettings).to_string();
```

- [ ] **Step 5: Run tests**

Run:

```bash
cargo test --test dashboard_layout_tests sync_dashboard_is_collapsible_above_horizontal_optimizer_panes
cargo test i18n::tests --lib
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src/i18n.rs src/views/dashboard.rs tests/dashboard_layout_tests.rs
git commit -m "feat: localize dashboard chrome through fluent"
```

---

### Task 6: Localize About Screen

**Files:**
- Modify: `src/i18n.rs`
- Modify: `src/views/about.rs`
- Create: `tests/about_localization_tests.rs`

- [ ] **Step 1: Write failing About screen source test**

Create `tests/about_localization_tests.rs`:

```rust
#[test]
fn about_screen_uses_translator_for_visible_chrome() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let about = std::fs::read_to_string(manifest_dir.join("src/views/about.rs"))
        .expect("read about view");

    assert!(about.contains("use_context::<Signal<Language>>()"));
    assert!(about.contains("Translator::new(language())"));
    assert!(about.contains("translator.text(TextKey::About)"));
    assert!(about.contains("translator.text(TextKey::Dashboard)"));
    assert!(about.contains("translator.text(TextKey::Attributions)"));
    assert!(about.contains("translator.text(TextKey::AttributionDioxusDescription)"));
    assert!(!about.contains("\"Attributions\""));
    assert!(!about.contains("\"Dashboard\""));
    assert!(!about.contains("\"UI Framework is Dioxus: https://dioxuslabs.com/\""));
}
```

- [ ] **Step 2: Run the failing test**

Run:

```bash
cargo test --test about_localization_tests
```

Expected: FAIL because `about.rs` still has hardcoded strings.

- [ ] **Step 3: Add TextKey variants**

Add variants and `text_key_id` mappings:

```rust
Dashboard,
Attributions,
AboutSubtitle,
AttributionLcarsTerm,
AttributionLcarsDescription,
AttributionAntonioTerm,
AttributionAntonioDescription,
AttributionDioxusTerm,
AttributionDioxusDescription,
AttributionStarTrekTerm,
AttributionStarTrekDescription,
```

- [ ] **Step 4: Update `src/views/about.rs`**

Add:

```rust
use stfc_crew_optimizer_rust::i18n::{Language, TextKey, Translator};
```

Inside `About`:

```rust
let language = use_context::<Signal<Language>>();
let translator = Translator::new(language());
let about = translator.text(TextKey::About).to_string();
let app_title = translator.text(TextKey::AppTitle).to_string();
let subtitle = translator.text(TextKey::AboutSubtitle).to_string();
let dashboard = translator.text(TextKey::Dashboard).to_string();
let attributions = translator.text(TextKey::Attributions).to_string();
```

Replace every visible hardcoded About/attribution string with a `translator.text(...)` local variable.

- [ ] **Step 5: Run tests**

Run:

```bash
cargo test --test about_localization_tests
cargo test i18n::tests --lib
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src/i18n.rs src/views/about.rs tests/about_localization_tests.rs
git commit -m "feat: localize about screen through fluent"
```

---

### Task 7: Localize Startup Modal Chrome

**Files:**
- Modify: `src/i18n.rs`
- Modify: `src/main.rs`
- Create: `tests/startup_modal_localization_tests.rs`

- [ ] **Step 1: Write failing startup modal source test**

Create `tests/startup_modal_localization_tests.rs`:

```rust
#[test]
fn startup_sync_modal_uses_translator_for_visible_chrome() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let main_rs = std::fs::read_to_string(manifest_dir.join("src/main.rs"))
        .expect("read main view");

    assert!(main_rs.contains("StartupSyncSetupModal {"));
    assert!(main_rs.contains("translator: Translator"));
    assert!(main_rs.contains("translator.text(TextKey::StartupRequiredPrerequisite)"));
    assert!(main_rs.contains("translator.text(TextKey::StartupConfigureTitle)"));
    assert!(main_rs.contains("translator.text(TextKey::Dismiss)"));
    assert!(main_rs.contains("translator.text(TextKey::StartupModPrereqPrefix)"));
    assert!(main_rs.contains("translator.text(TextKey::StartupModReleasesLink)"));
    assert!(main_rs.contains("translator.text(TextKey::StartupTokenMissingBeforeFile)"));
    assert!(!main_rs.contains("\"Required prerequisite\""));
    assert!(!main_rs.contains("\"Configure STFC Mod Sync\""));
    assert!(!main_rs.contains("\"Dismiss\""));
}
```

- [ ] **Step 2: Run the failing test**

Run:

```bash
cargo test --test startup_modal_localization_tests
```

Expected: FAIL because `StartupSyncSetupModal` does not accept a translator yet.

- [ ] **Step 3: Add TextKey variants**

Add variants and `text_key_id` mappings:

```rust
StartupRequiredPrerequisite,
StartupConfigureTitle,
Dismiss,
StartupModPrereqPrefix,
StartupModReleasesLink,
StartupTokenMissingBeforeFile,
StartupTokenMissingAfterFile,
```

- [ ] **Step 4: Pass translator into startup modal**

In `App`, after `let language = use_signal(|| Language::English);`, create:

```rust
let translator = Translator::new(language());
```

Pass it:

```rust
StartupSyncSetupModal {
    setup,
    translator,
    on_close: move |_| setup_notice.set(None),
}
```

Change the component:

```rust
fn StartupSyncSetupModal(
    setup: CommunityPatchSetup,
    translator: Translator,
    on_close: EventHandler<()>,
) -> Element
```

Use `translator.text(...)` for all visible modal labels.

- [ ] **Step 5: Run tests**

Run:

```bash
cargo test --test startup_modal_localization_tests
cargo test i18n::tests --lib
cargo check --bin stfc-crew-optimizer-rust
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src/i18n.rs src/main.rs tests/startup_modal_localization_tests.rs
git commit -m "feat: localize startup sync modal"
```

---

### Task 8: Documentation And Final Verification

**Files:**
- Modify: `README.md`

- [ ] **Step 1: Update README localization notes**

Add under `## STFC Localization`:

```markdown
App UI chrome is localized separately from STFC game data. UI strings live in embedded Fluent catalogs under `locales/<locale>/app.ftl`; game names still come from the STFC translation cache and join through catalog `loca_id` values.

Codex generated the initial non-English UI catalogs by machine translation from `locales/en/app.ftl`. Preserve Fluent ids and variables exactly when editing translations.
```

- [ ] **Step 2: Run full verification**

Run:

```bash
cargo fmt --check
git diff --check
cargo check --bin stfc-crew-optimizer-rust
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

Expected: every command exits 0. `cargo test --all-targets` should keep the existing live CDN test ignored unless explicitly invoked.

- [ ] **Step 3: Run optional live STFC localization check**

Run:

```bash
cargo test --test stfc_localization_tests live_fetches_french_ship_name -- --ignored
```

Expected: PASS if the CDN is reachable.

- [ ] **Step 4: Commit**

```bash
git add README.md
git commit -m "docs: describe app fluent localization catalogs"
```

---

## Self-Review

- Spec coverage: The plan separates app UI localization from STFC game-name localization, adds Fluent catalogs for every selectable game language, and explicitly makes Codex responsible for machine-translating those catalogs.
- Placeholder scan: The plan contains concrete file paths, command lines, test snippets, message ids, translation rules, and expected outcomes.
- Type consistency: `Translator`, `GameText`, `Language`, `TextKey`, and Dioxus `Signal<Language>` remain the core public API. `GameText` continues to use STFC localization, while `Translator` becomes the UI Fluent adapter.
