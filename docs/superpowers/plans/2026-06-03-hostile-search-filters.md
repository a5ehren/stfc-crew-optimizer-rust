# Hostile Search Filters Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add faction and type filters to the target search pane without allowing optimization to run from typed or filtered search state alone.

**Architecture:** Catalog code classifies each target family into a faction filter and a type filter. `AppHandle` forwards these helpers to the dashboard. The dashboard stores selected filter values in signals and clears target selection whenever search/filter state changes.

**Tech Stack:** Rust 2021, Dioxus 0.7, existing select primitives, Cargo tests.

---

### Task 1: Catalog Filter Metadata

**Files:**
- Modify: `src/core/static_catalog.rs`
- Test: `tests/static_catalog_tests.rs`

- [ ] **Step 1: Write failing catalog tests**

Add tests that build a fixture with Swarm, Independent Marauder, and armada targets. Assert that `target_filter_options` includes Swarm, Generic, and Armada, and that `search_target_families_filtered` filters correctly.

- [ ] **Step 2: Run focused tests**

Run: `cargo test --test static_catalog_tests target_filter`

Expected: tests fail because the helper types and methods do not exist yet.

- [ ] **Step 3: Implement metadata helpers**

Add `TargetFilterOption`, `TargetFilterOptions`, `search_target_families_filtered`, and `target_filter_options`. Reuse `search_target_families` family construction and keep sorting deterministic.

- [ ] **Step 4: Run focused tests**

Run: `cargo test --test static_catalog_tests target_filter`

Expected: tests pass.

### Task 2: Dashboard Filter Wiring

**Files:**
- Modify: `src/core/app_state.rs`
- Modify: `src/views/dashboard.rs`
- Modify: `src/i18n.rs`
- Modify: `locales/*/app.ftl`
- Test: `tests/dashboard_layout_tests.rs`

- [ ] **Step 1: Write failing dashboard wiring test**

Add assertions that the dashboard renders faction/type select controls, passes selected filters to the app search helper, and clears target selection when either filter changes.

- [ ] **Step 2: Run focused test**

Run: `cargo test --test dashboard_layout_tests dashboard_renders_target_filter_controls`

Expected: test fails because the dashboard controls are absent.

- [ ] **Step 3: Implement UI state and controls**

Add filter signals to `Dashboard`, pass options and selected values into `OptimizerPanel`, render two `Select<String>` controls, and clear `selected_family_id_signal` plus `selected_target_id_signal` on filter changes.

- [ ] **Step 4: Run focused dashboard tests**

Run: `cargo test --test dashboard_layout_tests`

Expected: tests pass.

### Task 3: Verification

**Files:**
- All changed files

- [ ] **Step 1: Check formatting and compilation**

Run: `cargo fmt -- --check`

Expected: exit 0.

Run: `cargo check`

Expected: exit 0.

- [ ] **Step 2: Run available tests**

Run: `cargo test --test static_catalog_tests target_filter`

Expected: filter tests pass.

Run: `cargo test --test dashboard_layout_tests`

Expected: dashboard tests pass.

Run: `cargo test`

Expected: may still stop at the pre-existing `tests/combat_modifiers_tests.rs` `CombatStaticCatalog` initializer error until that unrelated fixture is updated.
