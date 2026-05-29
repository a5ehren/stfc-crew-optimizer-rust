# STFC Crew Optimizer

Local desktop tooling for inspecting STFC account state and derived buff summaries.

## Development

Run the desktop app from the repository root:

```bash
dx serve --desktop
```

## Local STFC Mod Sync

When the app starts, it runs a local receiver for `stfc-mod` sync data:

```text
http://127.0.0.1:38571/sync
```

Point the `stfc-mod` sync target URL at that endpoint. The receiver accepts the existing `stfc-mod` JSON array payloads as-is, but each request must include the configured `stfc-sync-token`.

On first launch, if no sync receiver config exists, the app generates a shared token, saves it in:

```text
data/sync-receiver-config.json
```

It also shows a startup message with the `community_patch_settings.toml` block to add to the STFC community mod:

```toml
[sync.targets.crewoptimizer]
### Token for crew-optimizer endpoint. this must match the token in the crew-optimizer config
token = '<generated token>'
url = 'http://127.0.0.1:38571/sync'
```

Install or update the STFC community mod from <https://github.com/netniV/stfc-mod/releases> before syncing.

Every `stfc-mod` session must send that same value in the `stfc-sync-token` header. The receiver does not mint or rotate per-session tokens; the first session is accepted exactly the same way as later sessions, using the token value you put in this config file.

The app stores one latest raw snapshot at:

```text
data/latest-sync-snapshot.json
```

That file is not a history log. Each accepted sync merges into the current snapshot, and accepted sync rows replace previous rows for the same entity key grouped by sync type.

## Static Catalog Build

The app embeds a compiled static catalog. When rebuilding it from decoded static data, place an optional `OptimizerCatalog.json` file beside the decoded static JSON files to provide optimizer targets, ships, officers, and `game_data_version`.

The builder still reads decoded `LocalizationCacheData.json` when it is present. To use the STFC CDN localization cache files instead, pass the cache directory and language:

```bash
cargo run --bin build_static_catalog -- \
  <decoded-static-dir> \
  src/static_catalog/catalog.compact.json \
  --stfc-localization-cache-dir data/stfc-localization-cache \
  --stfc-language fr
```

The cache-aware path uses the STFC ship and officer lookup rules for `idRefs.locaId`, including ship fallback keys such as `marauder_name_only_{locaId}` and officer keys such as `officer_name_{locaId}`.

Generated target, ship, and officer catalog entries retain the source `idRefs.locaId` as `loca_id` so runtime language changes can localize display names against the STFC translation cache.

## STFC Localization

The core localization client fetches STFC CDN translation categories individually for `ships`, `officer_names`, and `officer_short_names`. It writes cache files by language, category, and response version, for example:

```text
fr-ships-4.87.1.json
```

Use the cache-aware load path for startup flows so the app can reuse an existing localization cache instead of hitting the CDN every launch.

App UI chrome is localized separately from STFC game data. UI strings live in embedded Fluent catalogs under `locales/<locale>/app.ftl`; game names still come from the STFC translation cache and join through catalog `loca_id` values.

Codex generated the initial non-English UI catalogs by machine translation from `locales/en/app.ftl`. Preserve Fluent ids and variables exactly when editing translations.

## Attributions

- LCARS Inspired Website Template by [www.TheLCARS.com](https://www.thelcars.com). The template attribution is retained in the app About screen.
- Antonio font by Vernon Adams and the Antonio Project Authors, licensed under the SIL Open Font License 1.1.
- UI Framework is Dioxus: https://dioxuslabs.com/
- Star Trek, Star Trek Fleet Command, LCARS, and related names or assets are property of their respective owners. This project is unofficial and unaffiliated.
