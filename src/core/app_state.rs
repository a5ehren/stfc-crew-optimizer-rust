use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex, RwLock,
};

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::core::buff_summary::{build_buff_summary, BuffSummary};
use crate::core::combat_modifiers::aggregate_supported_modifiers;
use crate::core::combat_static_catalog::CombatStaticCatalog;
use crate::core::optimizer::{optimize_with_combat, OptimizationReport, OptimizationRequest};
use crate::core::player_profile::PlayerProfile;
use crate::core::projection_input::{build_projection_sources, ProjectionGap};
use crate::core::raw_snapshot::RawSnapshot;
use crate::core::snapshot_store::{load_snapshot, save_snapshot, SnapshotStoreError};
use crate::core::static_catalog::{StaticCatalog, TargetFamily, TargetFilterOptions, TargetSpec};
use crate::core::sync_payload::ParsedBatch;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DashboardModel {
    pub receiver_url: String,
    pub last_sync_unix_ms: Option<u128>,
    pub last_error: Option<String>,
    pub snapshot_path: String,
    pub catalog_label: String,
    pub counts: Vec<(String, usize)>,
    pub summary: BuffSummary,
    pub combat_ready_ship_count: usize,
    pub combat_gap_count: usize,
    pub combat_gaps: Vec<String>,
    pub modifier_gap_count: usize,
    pub modifier_gaps: Vec<String>,
}

#[derive(Debug)]
struct AppStateInner {
    snapshot: RawSnapshot,
    last_error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AppHandle {
    inner: Arc<RwLock<AppStateInner>>,
    save_lock: Arc<Mutex<()>>,
    revision: Arc<AtomicU64>,
    revision_tx: Arc<watch::Sender<u64>>,
    snapshot_path: PathBuf,
    catalog: Arc<StaticCatalog>,
    combat_catalog: Arc<CombatStaticCatalog>,
    receiver_url: String,
}

impl AppHandle {
    pub fn load(snapshot_path: PathBuf, catalog: StaticCatalog, receiver_url: String) -> Self {
        Self::load_with_combat_catalog(
            snapshot_path,
            catalog,
            CombatStaticCatalog::embedded().expect("load embedded combat static catalog"),
            receiver_url,
        )
    }

    pub fn load_with_combat_catalog(
        snapshot_path: PathBuf,
        catalog: StaticCatalog,
        combat_catalog: CombatStaticCatalog,
        receiver_url: String,
    ) -> Self {
        let (snapshot, last_error) = match load_snapshot(&snapshot_path) {
            Ok(snapshot) => (snapshot, None),
            Err(error) => (RawSnapshot::default(), Some(error.to_string())),
        };

        let (revision_tx, _) = watch::channel(0);

        Self {
            inner: Arc::new(RwLock::new(AppStateInner {
                snapshot,
                last_error,
            })),
            save_lock: Arc::new(Mutex::new(())),
            revision: Arc::new(AtomicU64::new(0)),
            revision_tx: Arc::new(revision_tx),
            snapshot_path,
            catalog: Arc::new(catalog),
            combat_catalog: Arc::new(combat_catalog),
            receiver_url,
        }
    }

    pub fn apply_batch(
        &self,
        batch: &ParsedBatch,
        prime_sync: Option<bool>,
    ) -> Result<(), SnapshotStoreError> {
        let _save_guard = self.save_lock.lock().expect("snapshot save lock poisoned");
        let candidate = {
            let guard = self.inner.read().expect("app state lock poisoned");
            let mut candidate = guard.snapshot.clone();
            candidate.apply_batch(batch, prime_sync);
            candidate
        };

        if let Err(error) = save_snapshot(&self.snapshot_path, &candidate) {
            self.record_runtime_error(error.to_string());
            return Err(error);
        }

        let mut guard = self.inner.write().expect("app state lock poisoned");
        guard.snapshot = candidate;
        guard.last_error = None;
        self.advance_revision();
        Ok(())
    }

    pub async fn apply_batch_async(
        &self,
        batch: ParsedBatch,
        prime_sync: Option<bool>,
    ) -> Result<(), SnapshotStoreError> {
        let app = self.clone();
        tokio::task::spawn_blocking(move || app.apply_batch(&batch, prime_sync))
            .await
            .map_err(|source| SnapshotStoreError::TaskJoin(source.to_string()))?
    }

    pub fn record_runtime_error(&self, error: impl Into<String>) {
        let mut guard = self.inner.write().expect("app state lock poisoned");
        guard.last_error = Some(error.into());
        self.advance_revision();
    }

    pub fn reload_snapshot_from_disk(&self) -> Result<(), SnapshotStoreError> {
        let _save_guard = self.save_lock.lock().expect("snapshot save lock poisoned");
        let snapshot = match load_snapshot(&self.snapshot_path) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.record_runtime_error(error.to_string());
                return Err(error);
            }
        };

        let mut guard = self.inner.write().expect("app state lock poisoned");
        guard.snapshot = snapshot;
        guard.last_error = None;
        self.advance_revision();
        Ok(())
    }

    pub fn snapshot_revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    pub fn subscribe_revision(&self) -> watch::Receiver<u64> {
        self.revision_tx.subscribe()
    }

    pub fn dashboard(&self) -> DashboardModel {
        let (snapshot, last_error) = {
            let guard = self.inner.read().expect("app state lock poisoned");
            (guard.snapshot.clone(), guard.last_error.clone())
        };
        let mut counts = snapshot
            .by_type
            .iter()
            .map(|(row_type, rows)| (row_type.clone(), rows.len()))
            .collect::<Vec<_>>();
        counts.sort_by(|a, b| a.0.cmp(&b.0));
        let readiness = build_projection_sources(&snapshot, &self.combat_catalog);
        let modifier_aggregation = aggregate_supported_modifiers(&snapshot, &self.combat_catalog);
        maybe_log_combat_readiness_debug(
            &counts,
            readiness.player_ships.len(),
            &readiness.gaps,
            &modifier_aggregation.gaps,
        );
        let combat_ready_ship_count = readiness.player_ships.len();
        let combat_gaps = readiness
            .gaps
            .into_iter()
            .map(|gap| format!("{}: {} ({})", gap.code, gap.subject, gap.detail))
            .collect::<Vec<_>>();
        let modifier_gaps = modifier_aggregation
            .gaps
            .into_iter()
            .map(|gap| format!("{}: {} ({})", gap.code, gap.subject, gap.detail))
            .collect::<Vec<_>>();

        DashboardModel {
            receiver_url: self.receiver_url.clone(),
            last_sync_unix_ms: snapshot.last_sync_unix_ms,
            last_error,
            snapshot_path: self.snapshot_path.display().to_string(),
            catalog_label: catalog_label(&self.catalog),
            counts,
            summary: build_buff_summary(&snapshot, &self.catalog),
            combat_ready_ship_count,
            combat_gap_count: combat_gaps.len(),
            combat_gaps,
            modifier_gap_count: modifier_gaps.len(),
            modifier_gaps,
        }
    }

    pub fn search_targets(&self, query: &str) -> Vec<TargetSpec> {
        self.catalog.search_targets(query)
    }

    pub fn search_target_families(&self, query: &str) -> Vec<TargetFamily> {
        self.catalog.search_target_families(query)
    }

    pub fn search_target_families_filtered(
        &self,
        query: &str,
        faction_filter_id: &str,
        target_type_filter_id: &str,
    ) -> Vec<TargetFamily> {
        self.catalog.search_target_families_filtered(
            query,
            faction_filter_id,
            target_type_filter_id,
        )
    }

    pub fn target_filter_options(&self) -> TargetFilterOptions {
        self.catalog.target_filter_options()
    }

    pub fn optimize_target(&self, request: OptimizationRequest) -> OptimizationReport {
        let snapshot = {
            let guard = self.inner.read().expect("app state lock poisoned");
            guard.snapshot.clone()
        };
        let profile = PlayerProfile::from_snapshot(&snapshot, &self.catalog);
        let projection_sources = build_projection_sources(&snapshot, &self.combat_catalog);
        let report = optimize_with_combat(
            &self.catalog,
            &self.combat_catalog,
            &projection_sources,
            &snapshot,
            &profile,
            request,
        );
        self.record_optimizer_warnings(&report.warnings);
        report
    }

    pub fn player_level(&self) -> Option<u32> {
        let snapshot = {
            let guard = self.inner.read().expect("app state lock poisoned");
            guard.snapshot.clone()
        };
        // Operations building (bid=0) level == player ops level
        snapshot
            .rows("module")
            .into_iter()
            .find(|row| row.get("bid").and_then(|v| v.as_i64()) == Some(0))
            .and_then(|row| row.get("level").and_then(|v| v.as_i64()))
            .map(|level| level as u32)
    }

    pub fn record_optimizer_warnings(&self, warnings: &[String]) {
        let catalog_warnings = warnings
            .iter()
            .filter(|warning| is_catalog_issue_warning(warning))
            .collect::<Vec<_>>();
        if catalog_warnings.is_empty() {
            return;
        }

        let log_path = self.optimizer_log_path();
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let mut file = match OpenOptions::new().create(true).append(true).open(&log_path) {
            Ok(file) => file,
            Err(error) => {
                self.record_runtime_error(format!(
                    "write optimizer log at {}: {error}",
                    log_path.display()
                ));
                return;
            }
        };

        for warning in catalog_warnings {
            let _ = writeln!(file, "{warning}");
        }
    }

    fn advance_revision(&self) {
        let next_revision = self.revision.fetch_add(1, Ordering::AcqRel) + 1;
        let _ = self.revision_tx.send(next_revision);
    }

    fn optimizer_log_path(&self) -> PathBuf {
        self.snapshot_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("optimizer.log")
    }
}

fn is_catalog_issue_warning(warning: &str) -> bool {
    warning.contains("unsupported officer effect:")
}

fn maybe_log_combat_readiness_debug(
    counts: &[(String, usize)],
    ready_ship_count: usize,
    ship_gaps: &[ProjectionGap],
    modifier_gaps: &[ProjectionGap],
) {
    if std::env::var_os("STFC_DEBUG_READINESS").is_none() {
        return;
    }

    eprintln!(
        "[readiness-debug] ready_ship_count={} ship_gaps={} modifier_gaps={} snapshot_counts={:?}",
        ready_ship_count,
        ship_gaps.len(),
        modifier_gaps.len(),
        counts
    );
    eprintln!(
        "[readiness-debug] ship_gap_codes={:?}",
        gap_code_counts(ship_gaps)
    );
    eprintln!(
        "[readiness-debug] modifier_gap_codes={:?}",
        gap_code_counts(modifier_gaps)
    );
    for gap in ship_gaps.iter().take(12) {
        eprintln!(
            "[readiness-debug] ship_gap_sample code={} subject={} detail={}",
            gap.code, gap.subject, gap.detail
        );
    }
    for gap in modifier_gaps.iter().take(24) {
        eprintln!(
            "[readiness-debug] modifier_gap_sample code={} subject={} detail={}",
            gap.code, gap.subject, gap.detail
        );
    }
}

fn gap_code_counts(gaps: &[ProjectionGap]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for gap in gaps {
        *counts.entry(gap.code.clone()).or_insert(0) += 1;
    }
    counts
}

fn catalog_label(catalog: &StaticCatalog) -> String {
    if catalog.game_data_version.is_empty() {
        catalog.build_label.clone()
    } else {
        format!("{} ({})", catalog.build_label, catalog.game_data_version)
    }
}
