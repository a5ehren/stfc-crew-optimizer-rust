# Hostile Search Filters Design

## Goal

Add faction and type filters to the target search pane so users can narrow hostile families before selecting a target for optimization.

## Behavior

Typing or changing either filter clears the selected target family and target level. The optimizer must not run again until the user affirmatively selects a target row.

The faction filter has an all option, a Generic option, and direct-counter groups derived from catalog targets with specialty counter ships. Swarm targets are grouped under Swarm because Franklin and Franklin-A counter them. Targets without a direct counter ship, such as Independent Marauders, are grouped under Generic.

The type filter has an all option plus Armada, Battleship, Explorer, Interceptor, and Survey. Armada is treated as its own type.

## Architecture

`src/core/static_catalog.rs` owns target filter classification and filtered target-family searches. `src/core/app_state.rs` exposes the catalog helpers through `AppHandle`. `src/views/dashboard.rs` owns UI state and renders the filter controls near the search box.

## Testing

Add static catalog tests for Swarm and Generic faction grouping and type filtering. Add dashboard wiring tests that require filter controls and selection clearing on filter changes.
