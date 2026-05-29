use std::path::Path;

use serde::Deserialize;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncReceiverConfig {
    pub sync_token: String,
}

#[derive(Debug, Deserialize)]
struct SyncReceiverConfigFile {
    sync_token: String,
}

#[derive(Debug, Error)]
pub enum SyncReceiverConfigError {
    #[error("read sync receiver config {path}: {source}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("decode sync receiver config {path}: {source}")]
    Decode {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("sync token must not be empty")]
    EmptySyncToken,
}

pub fn load_sync_receiver_config(
    path: &Path,
) -> Result<SyncReceiverConfig, SyncReceiverConfigError> {
    let bytes = std::fs::read(path).map_err(|source| SyncReceiverConfigError::Read {
        path: path.display().to_string(),
        source,
    })?;
    let config = serde_json::from_slice::<SyncReceiverConfigFile>(&bytes).map_err(|source| {
        SyncReceiverConfigError::Decode {
            path: path.display().to_string(),
            source,
        }
    })?;
    let sync_token = config.sync_token.trim().to_string();
    if sync_token.is_empty() {
        return Err(SyncReceiverConfigError::EmptySyncToken);
    }

    Ok(SyncReceiverConfig { sync_token })
}
