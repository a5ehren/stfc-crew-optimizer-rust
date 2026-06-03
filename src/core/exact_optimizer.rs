use crate::core::combat_modifiers::ModifierTotals;
use crate::core::combat_static_catalog::CombatStaticCatalog;
use crate::core::optimizer::{OptimizationReport, OptimizationRequest};
use crate::core::player_profile::PlayerProfile;
use crate::core::projection_input::ProjectionSources;
use crate::core::static_catalog::StaticCatalog;

pub fn optimize_exact_with_combat(
    _catalog: &StaticCatalog,
    _combat_catalog: &CombatStaticCatalog,
    _projection_sources: &ProjectionSources,
    _base_modifiers: ModifierTotals,
    _profile: &PlayerProfile,
    request: OptimizationRequest,
) -> OptimizationReport {
    OptimizationReport {
        request,
        target: None,
        results: Vec::new(),
        warnings: Vec::new(),
        missing_inputs: vec!["exact optimizer skeleton is not wired yet".to_string()],
        audit: None,
    }
}
