# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```bash
# Run the desktop app in development mode
dx serve --desktop

# Format (CI enforces this)
cargo fmt

# Build and run tests
cargo test

# Run a single test file
cargo test --test <test_file_name>

# Run a specific test by name
cargo test <test_name>

# Lint
cargo clippy

# Build static catalog from decoded static data
cargo run --bin build_static_catalog -- <decoded-static-dir> src/static_catalog/catalog.compact.json

# Build static catalog using STFC CDN localization cache
cargo run --bin build_static_catalog -- <decoded-static-dir> src/static_catalog/catalog.compact.json \
  --stfc-localization-cache-dir data/stfc-localization-cache \
  --stfc-language fr

# Build for macOS universal binary
./scripts/build-macos-universal.sh

# Offline optimizer debugging (reads a snapshot JSON directly)
cargo run --bin optimize_snapshot -- data/latest-sync-snapshot.json <target-id> [objective]

# Audit battle logs from a snapshot (observed-order: replays each captured attack)
cargo run --bin audit_battlelogs -- data/latest-sync-snapshot.json

# Audit using the optimizer's forward-projection path instead (static-order):
# runs project_single_target_with_context (synced-linear mitigation) over each battle and
# compares projected final hull/state to observed. Uses pure static stats + the battle's resolved
# modifiers — the optimizer's real inputs — so it measures the model end-to-end as actually used.
cargo run --bin audit_battlelogs -- data/latest-sync-snapshot.json --static-order

# Synced-input replay audit (the canonical model-accuracy test):
# reconstructs the optimizer's REAL inputs per battle from synced config only — player ship
# (catalog at tier/level/components), the crew that fought (captain/bridge/below-deck officer
# id+rank from the battlelog journal), account research modifiers, hostile from target catalog —
# drives the exact optimizer projection (replay_named_crew_projection) and compares to observed
# results. Reports win/loss outcome accuracy and hull-LOST (damage-taken) percent error. No
# captured runtime stats are used. Add --full for per-battle detail.
cargo run --bin audit_battlelogs -- data/latest-sync-snapshot.json --synced-replay
```

The `dx` CLI is the Dioxus tooling: `curl -sSL http://dioxus.dev/install.sh | sh`.

## Architecture

This is a **Dioxus 0.7 desktop app** (not web/fullstack). The binary runs entirely locally — no server process, no web renderer beyond the embedded webview.

### Startup flow (`src/main.rs`)

On launch, `main()`:
1. Loads or creates `data/sync-receiver-config.json` (generates a shared sync token on first run)
2. Loads the embedded `StaticCatalog` (compiled JSON at `src/static_catalog/catalog.compact.json`)
3. Loads the embedded `CombatStaticCatalog` (`src/static_catalog/combat.compact.json`)
4. Loads the persisted snapshot from `data/latest-sync-snapshot.json`
5. Spawns an Axum HTTP receiver on `127.0.0.1:38571` for incoming `stfc-mod` sync payloads
6. Sets all globals as `OnceLock` statics, then launches the Dioxus desktop window

### Core domain (`src/core/`)

- **`app_state.rs`** — `AppHandle` is the central shared state handle (Arc-wrapped RwLock). It holds the live `RawSnapshot`, both static catalogs, and the revision counter (a `tokio::watch` channel that the UI subscribes to for reactivity). All mutation goes through `AppHandle`.
- **`raw_snapshot.rs`** — `RawSnapshot` is the mutable game state received from `stfc-mod` syncs. Stored as `BTreeMap<type, BTreeMap<key, Value>>` for entity rows. Persisted to disk after each accepted sync.
- **`static_catalog.rs`** — `StaticCatalog` holds compiled, read-only game data: research, modules, officers, ships, targets, and buff effects. Embedded at compile time from `src/static_catalog/catalog.compact.json`.
- **`combat_static_catalog.rs`** — `CombatStaticCatalog` holds combat-specific static data. Embedded from `src/static_catalog/combat.compact.json`.
- **`optimizer.rs`** — Top-level crew optimizer. Takes an `OptimizationRequest` (target + objective), scores all crew combinations against a `PlayerProfile`, and returns an `OptimizationReport`. Delegates combinatorial search to `exact_optimizer.rs`.
- **`projection.rs` / `battle_projection.rs`** — Combat simulation logic. Projects battle outcomes for a given crew assignment against a target.
- **`buff_summary.rs`** — Aggregates active buffs from snapshot data using the static catalog.
- **`receiver.rs`** — Axum HTTP handler for incoming sync POST requests at `/sync`. Validates the `stfc-sync-token` header, parses the payload, and calls `AppHandle::apply_batch_async`.
- **`stfc_localization.rs`** — Client for STFC CDN translation data. Fetches and caches localization by language/category (ships, officers). Cache files land in `data/stfc-localization-cache/`.

### UI (`src/main.rs`, `src/views/`, `src/components/`)

Dioxus 0.7 conventions:
- `use_signal` / `use_memo` / `use_resource` for reactive state — no `cx`, `Scope`, or `use_state`
- `use_context_provider` / `use_context` to share `AppHandle`, `Language`, `LocalizationCacheDir`, and `CommunityPatchSetup` down the tree
- Components use `#[component]` macro; props must implement `PartialEq + Clone`
- Do not hold `GenerationalRef`, `GenerationalRefMut`, or `dioxus_signals::WriteLock` across `.await` points (enforced by `clippy.toml`)

`src/views/dashboard.rs` is the main view. It polls `AppHandle::dashboard()` via `use_resource` whenever the revision watch channel fires.

### Localization (two layers)

1. **App UI strings** — Fluent `.ftl` files in `locales/<locale>/app.ftl`, loaded at compile time via `fluent-templates`. Keys are `TextKey` enum variants in `src/i18n.rs`. The `Translator` struct wraps `Language` → Fluent lookup.
2. **STFC game names** — Runtime CDN fetch + disk cache. `loca_id` fields on catalog entries join against the STFC translation cache for display names. Language selection is a runtime signal.

### Static catalog build pipeline

The embedded catalogs are **not generated from source in this repo** — they are pre-built artifacts committed to `src/static_catalog/`. The `build_static_catalog` and `build_combat_static_catalog` binaries rebuild them from external decoded static data files.

`src/static_catalog/mitigation.synced-linear.json` is a **trained linear regression model** for combat mitigation prediction. Do not hand-edit it; it is updated by fitting against observed battle data.

### Data flow summary

```
stfc-mod POST /sync
  → receiver.rs validates token, parses payload
  → AppHandle::apply_batch_async merges into RawSnapshot, saves to disk, bumps revision
  → Dioxus UI re-reads AppHandle::dashboard() on next revision tick
```

### Debug env vars

- `STFC_DEBUG_READINESS=1` — prints combat readiness gap diagnostics to stderr on each dashboard refresh
- `STFC_DEBUG_STATIC_AUDIT=1` — with `audit_battlelogs --static-order`, prints per-battle per-defender HP reconstruction (static base hull, resolved `hull_hp` modifier, projected vs observed initial hull) to stderr. Useful for diagnosing forward-projection stat reconstruction (e.g. inflated `hull_hp` modifiers).

### Gotchas

- **`data/` is CWD-relative** — `main()` uses `std::env::current_dir()` to locate the `data/` directory. Always run `dx serve --desktop` or `cargo run` from the repo root, or snapshot and config files will be created in unexpected locations.
