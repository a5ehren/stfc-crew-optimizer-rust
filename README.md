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

Before starting the app, create a shared sync receiver config:

```json
{
  "sync_token": "choose-a-long-shared-token"
}
```

Save it at:

```text
data/sync-receiver-config.json
```

Every `stfc-mod` session must send that same value in the `stfc-sync-token` header. The receiver does not mint or rotate per-session tokens; the first session is accepted exactly the same way as later sessions, using the token value you put in this config file.

The app stores one latest raw snapshot at:

```text
data/latest-sync-snapshot.json
```

That file is not a history log. Each accepted sync merges into the current snapshot, and accepted sync rows replace previous rows for the same entity key grouped by sync type.

## Static Catalog Build

The app embeds a compiled static catalog. When rebuilding it from decoded static data, place an optional `OptimizerCatalog.json` file beside the decoded static JSON files to provide optimizer targets, ships, officers, and `game_data_version`.

## STFC Localization

The core localization client fetches STFC CDN translation categories individually for `ships`, `officer_names`, and `officer_short_names`. It writes cache files by language, category, and response version, for example:

```text
fr-ships-4.87.1.json
```

Use the cache-aware load path for startup flows so the app can reuse an existing localization cache instead of hitting the CDN every launch.
