# Sync Receiver And Buff Summary Design

## Context

The project is a Dioxus 0.7 desktop app. Before combat formulas are complete, it can still provide value by receiving the existing `stfc-mod` sync stream, preserving the latest account state, resolving known static metadata, and showing a top-level buff summary with drilldown.

The first slice is intentionally end to end:

- accept the current `stfc-mod` sync payloads as-is
- run as a local desktop app with an embedded localhost receiver
- persist only the most recent complete raw capture by sync type
- compile the static catalog into the app from decoded statics provided during development
- show overview totals plus expandable source rows

Combat formula work is out of scope.

## Decisions

- The app remains a local Dioxus desktop app.
- The receiver accepts the existing `stfc-mod` sync target format unchanged.
- The receiver does not require `stfc-sync-token` or any other authentication token.
- Runtime users do not provide a decoded-static directory. Static data is transformed during development/build into a compact embedded catalog shipped with the app.
- The app does not keep a sync event history. Disk persistence is one latest raw snapshot, grouped by sync type.
- Startup state is rebuilt by loading that latest snapshot.
- Unknown rows and unresolved static IDs are retained and surfaced instead of guessed.

## Architecture

The desktop process owns both UI and local sync receiver. On launch it starts a loopback HTTP listener on a configured address and port, then launches the Dioxus UI. The mod posts JSON arrays to that listener using its current sync target behavior.

The core modules should be separated as follows:

- `receiver`: loopback bind address, POST endpoint, request metadata, and parse/merge handoff.
- `sync_payload`: serde models for recognized row shapes plus fallback handling for unknown row types.
- `raw_snapshot`: latest-by-sync-type in-memory state keyed by stable entity IDs.
- `snapshot_store`: atomic load/save of the single latest snapshot file.
- `static_catalog`: embedded lookup data generated from decoded static data.
- `buff_summary`: derived grouped totals and source rows from `raw_snapshot` plus `static_catalog`.
- `views/dashboard`: Dioxus UI for receiver status, sync counts, summary totals, and drilldowns.

This keeps Dioxus components thin. Sync parsing, state merging, persistence, and summary derivation should be testable without running the desktop UI.

## Data Flow

On startup:

1. Load app configuration.
2. Load the embedded static catalog.
3. Load the latest raw snapshot from disk if present.
4. Derive in-memory state and buff summary from that snapshot.
5. Start the local receiver and render the dashboard.

When a sync POST arrives:

1. Accept the body as the current `stfc-mod` JSON array format.
2. Reject malformed JSON with `400` and leave state unchanged.
3. Merge recognized rows into the latest raw snapshot.
4. Keep unrecognized valid rows in an `unknown` bucket for inspection.
5. Atomically overwrite the snapshot file.
6. Notify the UI to refresh counts, status, and summary output.

The saved snapshot is raw latest data, not normalized business state and not an append-only log. It should contain the latest known rows for each accepted sync type: `research`, `module`, `ship`, `officer`, `inventory`, `buff`, `ft`, `trait`, `slot`, and any other current sync rows that are accepted by the receiver.

Rows are merged by stable keys. For example, research rows replace by research ID, modules by building/module ID, ships by player ship ID, officers by officer ID, inventory by item type plus ref ID, and active buffs by buff ID. `expired_buff` rows remove matching active buffs.

`X-PRIME-SYNC: 2` may be recorded as metadata when present, but correctness must not depend on it.

## Static Catalog

Decoded statics are transformed into a compact catalog that is compiled into the app. The first implementation should prefer an inspectable generated artifact, such as compact JSON embedded with `include_str!`, plus a repeatable generator path for regenerating it from the decoded statics.

The catalog should include only the data needed for the first summary:

- display names for known buildings/modules, research, buffs, officers, traits, tech, and ships where available
- modifier/stat identifiers and labels
- static effect values needed to turn a synced source row into summary rows
- catalog build/version metadata visible in the UI

If a synced row cannot be resolved through the catalog, the summary should render the raw ID, level, and source type as unresolved.

## Buff Summary

The summary is derived from the latest raw snapshot and embedded static catalog. It should not attempt combat math or hidden ordering semantics.

The overview groups resolved effects by modifier/stat and shows:

- display label
- combined known value
- number of contributing sources
- unresolved contribution count, if any

The drilldown expands each grouped stat into source rows:

- source category, such as building, research, global buff, officer/trait, tech, ship, or unknown
- source display name or raw ID
- level/rank/tier where applicable
- effect value when resolved
- unresolved reason when not resolved

The output should make partial knowledge obvious. Unknown or unsupported sources must remain visible instead of being silently dropped.

## UI

The starter Dioxus template UI should be replaced with a work-focused dashboard. The first screen should show the actual tool, not a landing page.

The dashboard should include:

- receiver status, bind URL, and last POST result
- last sync time
- snapshot save/load status
- counts by sync type
- static catalog build label/version
- buff overview table
- expandable drilldown rows grouped by source

The UI should use Dioxus 0.7 APIs: components return `Element`, local state uses signals/resources, and there should be no `cx`, `Scope`, or `use_state` usage.

## Error Handling

Malformed JSON returns `400` and does not update memory or disk.

Valid arrays with unknown row types return success, merge recognized rows, and retain unknown rows in the snapshot for inspection.

Snapshot writes must be atomic: write a temporary file, flush it, then rename it over the previous snapshot. If saving fails, the in-memory state may update for the session, but the UI must show the persistence error.

Missing snapshot files on startup are normal and produce an empty state. Corrupt snapshot files should not panic the app. The app should report the path and start empty, with a preference for preserving the corrupt file for later inspection.

Static catalog misses never block sync. They become unresolved summary rows.

## Testing

Core behavior should be covered with Rust tests before UI polish:

- merge tests for each accepted sync type
- `expired_buff` removal tests
- unknown-row retention tests
- snapshot save/load tests, including missing and corrupt files
- static catalog fixture tests for known and unresolved IDs
- buff summary tests for grouped totals and source drilldown
- receiver tests that POST current `stfc-mod` JSON arrays without a token

After core tests pass, run a desktop smoke check with the repo-supported Dioxus command, such as `dx serve --platform desktop`, and verify that the dashboard renders receiver status, counts, and summary output.

## Out Of Scope

- combat formula implementation
- changing `stfc-mod` sync payloads or headers
- requiring authentication tokens
- retaining historical sync payloads
- runtime decoded-static directory selection
- hosted server deployment
- perfect resolution of every buff source in the first pass
