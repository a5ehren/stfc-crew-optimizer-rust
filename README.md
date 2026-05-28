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

Point the `stfc-mod` sync target URL at that endpoint. The receiver accepts the existing `stfc-mod` JSON array payloads as-is, and it does not require `stfc-sync-token`.

The app stores one latest raw snapshot at:

```text
data/latest-sync-snapshot.json
```

That file is not a history log. Each accepted sync merges into the current snapshot, and accepted sync rows replace previous rows for the same entity key grouped by sync type.

## Static Catalog Build

The app embeds a compiled static catalog. When rebuilding it from decoded static data, place an optional `OptimizerCatalog.json` file beside the decoded static JSON files to provide optimizer targets, ships, officers, and `game_data_version`.
