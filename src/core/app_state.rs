use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use serde::{Deserialize, Serialize};

use crate::core::buff_summary::{build_buff_summary, BuffSummary};
use crate::core::combat_modifiers::aggregate_supported_modifiers;
use crate::core::combat_static_catalog::CombatStaticCatalog;
use crate::core::optimizer::{optimize, OptimizationReport, OptimizationRequest};
use crate::core::player_profile::PlayerProfile;
use crate::core::projection_input::build_projection_sources;
use crate::core::raw_snapshot::RawSnapshot;
use crate::core::snapshot_store::{load_snapshot, save_snapshot, SnapshotStoreError};
use crate::core::static_catalog::{StaticCatalog, TargetFamily, TargetSpec};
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
}

#[derive(Debug)]
struct AppStateInner {
    snapshot: RawSnapshot,
    last_error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct AppHandle {
    inner: Arc<RwLock<AppStateInner>>,
    snapshot_path: PathBuf,
    catalog: Arc<StaticCatalog>,
    combat_catalog: Option<Arc<CombatStaticCatalog>>,
    receiver_url: String,
}

impl AppHandle {
    pub fn load(snapshot_path: PathBuf, catalog: StaticCatalog, receiver_url: String) -> Self {
        let (snapshot, last_error) = match load_snapshot(&snapshot_path) {
            Ok(snapshot) => (snapshot, None),
            Err(error) => (RawSnapshot::default(), Some(error.to_string())),
        };

        Self {
            inner: Arc::new(RwLock::new(AppStateInner {
                snapshot,
                last_error,
            })),
            snapshot_path,
            catalog: Arc::new(catalog),
            combat_catalog: CombatStaticCatalog::embedded().ok().map(Arc::new),
            receiver_url,
        }
    }

    pub fn apply_batch(
        &self,
        batch: &ParsedBatch,
        prime_sync: Option<bool>,
    ) -> Result<(), SnapshotStoreError> {
        let mut guard = self.inner.write().expect("app state lock poisoned");
        let mut candidate = guard.snapshot.clone();
        candidate.apply_batch(batch, prime_sync);

        if let Err(error) = save_snapshot(&self.snapshot_path, &candidate) {
            guard.last_error = Some(error.to_string());
            return Err(error);
        }

        guard.snapshot = candidate;
        guard.last_error = None;
        Ok(())
    }

    pub fn record_runtime_error(&self, error: impl Into<String>) {
        let mut guard = self.inner.write().expect("app state lock poisoned");
        guard.last_error = Some(error.into());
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
        let (combat_ready_ship_count, combat_gaps) = self
            .combat_catalog
            .as_deref()
            .map(|catalog| {
                let readiness = build_projection_sources(&snapshot, catalog);
                let modifier_aggregation = aggregate_supported_modifiers(&snapshot, catalog);
                let has_modifier_gaps = !modifier_aggregation.gaps.is_empty();
                let ready_ship_count = if has_modifier_gaps {
                    0
                } else {
                    readiness.player_ships.len()
                };
                let gaps = readiness
                    .gaps
                    .into_iter()
                    .chain(modifier_aggregation.gaps)
                    .map(|gap| format!("{}: {} ({})", gap.code, gap.subject, gap.detail))
                    .collect::<Vec<_>>();
                (ready_ship_count, gaps)
            })
            .unwrap_or_default();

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
        }
    }

    pub fn search_targets(&self, query: &str) -> Vec<TargetSpec> {
        self.catalog.search_targets(query)
    }

    pub fn search_target_families(&self, query: &str) -> Vec<TargetFamily> {
        self.catalog.search_target_families(query)
    }

    pub fn optimize_target(&self, request: OptimizationRequest) -> OptimizationReport {
        let snapshot = {
            let guard = self.inner.read().expect("app state lock poisoned");
            guard.snapshot.clone()
        };
        let profile = PlayerProfile::from_snapshot(&snapshot, &self.catalog);
        optimize(&self.catalog, &profile, request)
    }
}

fn catalog_label(catalog: &StaticCatalog) -> String {
    if catalog.game_data_version.is_empty() {
        catalog.build_label.clone()
    } else {
        format!("{} ({})", catalog.build_label, catalog.game_data_version)
    }
}
