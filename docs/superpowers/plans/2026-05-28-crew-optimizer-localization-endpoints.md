# Crew Optimizer Localization Endpoint Plan

> For agentic workers: implement this plan task by task and update the checkboxes as work lands. Keep this project desktop-only. Do not introduce TypeScript, Node, web, mobile, or fullstack plumbing.

## Goal

Add STFC localization support to `stfc-crew-optimizer-rust` in the shape this repo already uses:

- Rust core modules for parsing, endpoint contracts, and data normalization.
- Rust CLI/bin tools for any network fetch or static-catalog generation.
- Dioxus desktop UI that consumes compiled catalog/i18n data.
- Tests under `tests/` using JSON fixtures.
- Static dump labels for game object names when available.

V1 is only a local build/catalog tool: a developer runs the endpoint/cache fetch locally, writes deterministic JSON artifacts, and then rebuilds the embedded static catalog. The desktop app should not fetch localization data during normal UI rendering.

The eventual goal is to move the same build/catalog refresh into GitHub as a scheduled or otherwise automated task that can regenerate localization artifacts and open a reviewed change. Do not design V1 around GitHub Actions requirements yet, but keep the local tool deterministic and non-interactive so it can be automated later.

## Current Baseline

Already present in `main`:

- `src/i18n.rs`
  - UI chrome translation keys.
  - `Language::English` and `Language::Pseudo`.
  - `Translator` helpers for dashboard labels, diagnostics, objective labels, categories, and plural text.
- `src/main.rs`
  - Provides a `Signal<Language>` through Dioxus context.
- `src/views/dashboard.rs`
  - Renders the language selector and routes visible UI labels through `Translator`.
- `src/bin/build_static_catalog.rs`
  - Reads optional `LocalizationCacheData.json` from the decoded static dump.
  - Uses hull `idRefs.locaId` before internal hull tokens when building target and ship display names.
  - Has fallback names for WOK hijacked hostiles when the current decoded dump lacks localization.
- `src/static_catalog/catalog.compact.json`
  - Regenerated with localized WOK names such as `Hijacked Mayflower`.

This plan is for the remaining endpoint/localization ingestion work, not for redoing the UI i18n plumbing.

## Proven External Evidence

The client stores active language cache files locally:

```text
~/Library/Application Support/com.scopely.startrek/LocaleDB/locale_en.bin
```

The IL2CPP dump identifies the cache format:

```text
Digit.Client.Localization.LocalizationCacheData
LocalizationCacheData.Filename = "locale_{0}.bin"
```

The decoded English cache from the prior investigation contained:

```text
language: en
categories: 130
translations: 50208
```

Known STFC language codes:

```text
en, fr, it, de, es, ru, pt, ja, ko
```

The enum mapping in `dump/1.000.49653/dump.cs` was:

```text
English = 0
French = 1
Italian = 2
German = 3
Spanish = 4
Russian = 5
Portuguese = 6
Japanese = 7
Korean = 8
```

The live client requested dynamic translations through:

```text
https://cdn-nv3-live.startrek.digitgaming.com/gateway/v2/translations/prime?language=en&bundle=30011213,48741293,5926714...
```

Confirmed endpoint shape:

```text
https://cdn-nv3-live.startrek.digitgaming.com/gateway/v2/translations/prime?language=<language>&<category>=<comma-separated ids>
```

Confirmed test:

```bash
curl 'https://cdn-nv3-live.startrek.digitgaming.com/gateway/v2/translations/prime?language=fr&bundle=30011213'
```

Observed response shape:

```json
{
  "code": 200,
  "translations": {
    "bundle": [
      {
        "id": "30011213",
        "key": "popularity",
        "text": "Niveau\u00a0: 11",
        "modified": "2026-05-28 14:27:36"
      }
    ]
  },
  "version": "4.87.1"
}
```

Static-category attempts returned HTTP 200 with empty arrays:

```bash
curl 'https://cdn-nv3-live.startrek.digitgaming.com/gateway/v2/translations/prime?language=fr&research=-709089787'
curl 'https://cdn-nv3-live.startrek.digitgaming.com/gateway/v2/translations/prime?language=de&officers=336887185'
```

Do not assume the dynamic endpoint can fetch complete static categories. Static-category discovery must be a separate investigation before broad static import is enabled.

Latest live CDN probe:

- Positive response coverage is confirmed only for dynamic `bundle` rows.
- `bundle=30011213` returns `popularity`, `summary`, and `title` rows in `en`, `fr`, and `de`.
- Batched `bundle=30011213,48741293,5926714` returns rows for some bundle IDs and no rows for missing IDs without failing the request.
- Ship, officer/crew, research, buff, starbase module, forbidden tech, forbidden tech buff, and generic localization category guesses all returned HTTP 200 with empty arrays for the tested IDs.
- The decoded local `locale_en.bin` cache still contains useful static categories including `ships`, `officers`, `officer_names`, `officer_buffs`, `ship_buffs`, `research`, `forbidden_tech`, `starbase_modules`, and `ship_components`.

V1 should therefore treat `translations/prime` as useful for dynamic category experiments only. For ships, crew, buffs, research, forbidden tech, and module names, prefer decoded `LocalizationCacheData` or `locale_<lang>.bin` ingestion until a clean static-category request shape is proven.

## Target Project Shape

Use these Rust project locations:

- `src/core/localization.rs`
  - Supported STFC language codes.
  - Endpoint URL construction.
  - Endpoint response structs.
  - Normalized localization row structs.
  - In-memory localization store.
  - Optional `LocalizationCacheData.json` compatible export shape.
- `src/bin/fetch_stfc_localization.rs`
  - Explicit local CLI for endpoint fetches.
  - Writes normalized rows and optional cache-compatible JSON.
- `src/bin/build_static_catalog.rs`
  - Continues to own static dump ingestion.
  - Can optionally consume generated localization cache JSON or normalized localization rows.
- `src/i18n.rs`
  - Stays focused on app UI chrome.
  - Can grow from `English`/`Pseudo` to real STFC languages after enough localized catalog data exists.
- `src/static_catalog/catalog.compact.json`
  - Remains the embedded runtime catalog consumed by the desktop UI.
- `tests/fixtures/localization/`
  - Endpoint response and cache JSON fixtures.
- `tests/localization_tests.rs`
  - Unit/integration tests for URL building, normalization, store lookup, and cache export.
- `docs/localization/static-category-discovery.md`
  - Human-readable discovery notes for static category request shape.

Avoid adding runtime network fetches to `src/views/dashboard.rs` or `src/main.rs`. The desktop app should stay deterministic from local sync data plus embedded static/catalog data. Automation belongs around the build/catalog refresh path, first as a local command and later as a GitHub scheduled job.

## Task 1: Add Rust Localization Core Contract

**Files:**

- Create `src/core/localization.rs`
- Update `src/core/mod.rs`
- Create `tests/fixtures/localization/dynamic-bundle-fr.json`
- Create `tests/localization_tests.rs`

- [ ] **Step 1: Add the endpoint fixture**

Create `tests/fixtures/localization/dynamic-bundle-fr.json`:

```json
{
  "code": 200,
  "translations": {
    "bundle": [
      {
        "id": "30011213",
        "key": "popularity",
        "text": "Niveau\u00a0: 11",
        "modified": "2026-05-28 14:27:36"
      },
      {
        "id": "30011213",
        "key": "summary",
        "text": "S\u00e9rie de missions Discovery -\u00a0Partie\u00a02",
        "modified": "2026-05-28 14:27:36"
      }
    ]
  },
  "version": "4.87.1"
}
```

- [ ] **Step 2: Add failing Rust tests first**

Create tests for:

- `build_translation_url("fr", "bundle", ["30011213"])`
- `normalize_translation_response("fr", fixture)`
- rejection of unsupported language codes
- stable string IDs even when the endpoint payload contains numeric-looking values

Expected focused command:

```bash
cargo test --test localization_tests
```

Expected initial result: failure because `src/core/localization.rs` does not exist yet.

- [ ] **Step 3: Implement types and normalization**

Implement:

```rust
pub const STFC_LANGUAGE_CODES: &[&str] = &["en", "fr", "it", "de", "es", "ru", "pt", "ja", "ko"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslationRow {
    pub language: String,
    pub category: String,
    pub id: String,
    pub key: String,
    pub text: String,
    pub modified: Option<String>,
}
```

Use `serde` structs for the raw endpoint response and normalize into `Vec<TranslationRow>`.

Keep URL building pure and testable. If using URL parsing requires a new dependency, prefer a small owned string builder with explicit percent/argument validation unless the dependency is clearly worth it.

## Task 2: Add Localization Store And Cache-Compatible Export

**Files:**

- Update `src/core/localization.rs`
- Update `tests/localization_tests.rs`

- [ ] **Step 1: Add store behavior tests**

Test that rows can be inserted and looked up by:

```text
language, category, id, key
```

Test that duplicate rows overwrite older rows with the same lookup key.

- [ ] **Step 2: Add cache-compatible JSON export tests**

Export shape should match the subset consumed by `build_static_catalog.rs`:

```json
{
  "language": "fr",
  "categories": {
    "bundle": {
      "translations": {
        "30011213:title": {
          "id": "30011213",
          "key": "title",
          "text": "Discovery"
        }
      }
    }
  }
}
```

The exporter does not need to model every game cache field unless the builder actually consumes it.

- [ ] **Step 3: Implement the store**

Keep it simple:

- `LocalizationStore::new()`
- `LocalizationStore::add_rows(Vec<TranslationRow>)`
- `LocalizationStore::lookup(language, category, id, key) -> Option<&str>`
- `build_localization_cache_data(language, rows) -> serde_json::Value` or a typed serializable struct

Run:

```bash
cargo test --test localization_tests
```

## Task 3: Add Local Build Fetch CLI

**Files:**

- Create `src/bin/fetch_stfc_localization.rs`
- Update `Cargo.toml` only if a small argument parser or URL helper is truly needed
- Create tests only for pure parsing/building helpers, not live network calls

- [ ] **Step 1: Define local V1 CLI contract**

Support:

```text
--language fr
--category bundle
--ids 30011213,48741293,5926714
--out data/stfc/localization/fr.bundle.rows.json
--cache-out data/stfc/localization/LocalizationCacheData.fr.json
```

- [ ] **Step 2: Implement fetch path**

The command should:

1. Validate `--language` against supported STFC codes.
2. Split IDs into batches that keep URLs comfortably under 2000 characters.
3. Fetch each batch with `tokio` plus the repo's existing async stack.
4. Normalize endpoint responses into `TranslationRow`.
5. Write normalized row JSON.
6. Optionally write cache-compatible JSON for `build_static_catalog.rs`.

Do not wire this into normal desktop app startup. V1 is a local build tool only.

- [ ] **Step 3: Add manual live verification command**

Manual endpoint verification:

```bash
cargo run --bin fetch_stfc_localization -- \
  --language fr \
  --category bundle \
  --ids 30011213 \
  --out /tmp/fr.bundle.rows.json \
  --cache-out /tmp/LocalizationCacheData.fr.json
```

Expected:

```text
fetched rows for language=fr category=bundle
```

Then inspect the JSON files for `language`, `category`, `id`, `key`, `text`, and `modified`.

Do not make live endpoint tests part of `cargo test`.

## Task 4: Feed Static Catalog Builder

**Files:**

- Update `src/bin/build_static_catalog.rs`
- Update `tests/static_catalog_builder_tests.rs`

- [ ] **Step 1: Keep existing `LocalizationCacheData.json` behavior**

The builder already checks the decoded static directory for:

```text
LocalizationCacheData.json
```

Keep that path working.

- [ ] **Step 2: Add optional CLI argument for generated localization cache**

Extend the builder carefully, for example:

```bash
cargo run --bin build_static_catalog -- \
  <decoded-static-dir> \
  src/static_catalog/catalog.compact.json \
  --localization-cache data/stfc/localization/LocalizationCacheData.fr.json
```

If the extra cache is provided, it should override fallback names just like a decoded `LocalizationCacheData.json` would.

- [ ] **Step 3: Test precedence**

Add tests proving:

- decoded `LocalizationCacheData.json` is used when present
- explicit `--localization-cache` is used when provided
- real localized names win over fallback WOK names
- fallback WOK names still work when no localization file exists

Run:

```bash
cargo test --test static_catalog_builder_tests
```

## Task 5: Prepare For Later GitHub Automation

**Files:**

- Create or update documentation only in V1, unless adding a small helper makes the local command more deterministic.

- [ ] **Step 1: Document the future automation contract**

Add a short note to the fetch CLI docs or `README.md` with the exact local command sequence that a future GitHub job should run:

```bash
cargo run --bin fetch_stfc_localization -- ...
cargo run --bin build_static_catalog -- ...
cargo fmt --check
cargo test
```

- [ ] **Step 2: Keep the local tool automation-ready**

The local tool should:

- exit non-zero on endpoint or parse failures
- avoid prompts
- write all output paths explicitly
- make generated artifacts stable across repeated runs with the same input
- avoid machine-specific absolute paths in generated files

- [ ] **Step 3: Do not add GitHub workflow YAML in V1**

GitHub scheduled automation is the eventual goal, but the first implementation should stop at a reliable local build tool. Add workflow YAML only after the local tool has fixtures, tests, and one successful manual refresh path.

## Task 6: Expand UI Language Model Only After Data Exists

**Files:**

- Update `src/i18n.rs`
- Update `src/views/dashboard.rs`
- Update `tests/dashboard_layout_tests.rs`

- [ ] **Step 1: Do not add fake real locales**

Keep `Pseudo` for UI coverage until real translated app chrome and catalog data exist.

- [ ] **Step 2: Add real language options only when runtime data is available**

When compiled localized catalog data exists, expand `Language` to include:

```text
English, French, Italian, German, Spanish, Russian, Portuguese, Japanese, Korean
```

Add a mapping from UI `Language` to STFC language code.

- [ ] **Step 3: Decide catalog language packaging**

Choose one of these before implementation:

- one embedded catalog per language
- one base catalog plus name override tables
- English embedded catalog plus optional user-selected external localization cache

Prefer the smallest deterministic runtime package that still supports target and ship names correctly.

## Task 7: Static Category Discovery

**Files:**

- Create `docs/localization/static-category-discovery.md`

- [ ] **Step 1: Record known empty dynamic endpoint results**

Include:

```bash
curl 'https://cdn-nv3-live.startrek.digitgaming.com/gateway/v2/translations/prime?language=fr&research=-709089787'
curl 'https://cdn-nv3-live.startrek.digitgaming.com/gateway/v2/translations/prime?language=de&officers=336887185'
```

Record that both returned HTTP 200 with empty category arrays.

- [ ] **Step 2: Record dump symbols to trace**

Include:

```text
Digit.Prime.GameSettings.LanguageLoader.RequestAllStaleStaticCategories
Digit.PrimePlatform.Content.TranslationService.RequestStaticCategory
Digit.PrimePlatform.Content.TranslationDataContainer.StaticTranslations
Digit.PrimePlatform.Models.CacheHints
Digit.PrimePlatform.Models.TranslationCacheUpdate
```

- [ ] **Step 3: Keep broad static import blocked**

Do not claim full static localization coverage until the static request shape is proven by a clean first-run language switch, Player.log capture, or targeted dump/source trace.

## Acceptance

This plan is complete when:

- Dynamic endpoint responses can be normalized in Rust from fixtures.
- Optional manual endpoint fetch writes deterministic local JSON artifacts.
- `build_static_catalog` can consume a generated localization cache file.
- The desktop UI still launches without network access.
- UI i18n remains typed and tested.
- The plan and local CLI shape are ready to be moved into a future GitHub scheduled or automated refresh job.
- No GitHub workflow is required for V1.
- No TypeScript, Node, web, mobile, or fullstack code is introduced.
- Verification remains standard Rust checks:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
git diff --check
```
