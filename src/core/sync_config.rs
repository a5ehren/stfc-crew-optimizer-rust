use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncReceiverConfig {
    pub sync_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedSyncReceiverConfig {
    pub config: SyncReceiverConfig,
    pub community_patch_setup: Option<CommunityPatchSetup>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommunityPatchSetup {
    pub token: String,
    pub url: String,
}

#[derive(Debug, Deserialize, Serialize)]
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
    #[error("encode sync receiver config {path}: {source}")]
    Encode {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("create sync receiver config directory {path}: {source}")]
    CreateDir {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("write sync receiver config {path}: {source}")]
    Write {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("generate sync token: {source}")]
    GenerateToken { source: getrandom::Error },
    #[error("sync token must not be empty")]
    EmptySyncToken,
}

impl CommunityPatchSetup {
    pub fn snippet(&self) -> String {
        format!(
            "[sync.targets.crewoptimizer]\n\
             ### Token for crew-optimizer endpoint. this must match the token in the crew-optimizer config\n\
             token = '{}'\n\
             url = '{}'\n",
            self.token, self.url
        )
    }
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

pub fn load_or_create_sync_receiver_config(
    path: &Path,
    receiver_url: &str,
) -> Result<LoadedSyncReceiverConfig, SyncReceiverConfigError> {
    match load_sync_receiver_config(path) {
        Ok(config) => Ok(LoadedSyncReceiverConfig {
            config,
            community_patch_setup: None,
        }),
        Err(error @ SyncReceiverConfigError::Read { .. }) if is_not_found(&error) => {
            create_sync_receiver_config(path, receiver_url)
        }
        Err(SyncReceiverConfigError::EmptySyncToken) => {
            create_sync_receiver_config(path, receiver_url)
        }
        Err(error) => Err(error),
    }
}

fn create_sync_receiver_config(
    path: &Path,
    receiver_url: &str,
) -> Result<LoadedSyncReceiverConfig, SyncReceiverConfigError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| SyncReceiverConfigError::CreateDir {
            path: parent.display().to_string(),
            source,
        })?;
    }

    let token = generate_sync_token()?;
    let bytes = serde_json::to_vec_pretty(&SyncReceiverConfigFile {
        sync_token: token.clone(),
    })
    .map_err(|source| SyncReceiverConfigError::Encode {
        path: path.display().to_string(),
        source,
    })?;
    std::fs::write(path, bytes).map_err(|source| SyncReceiverConfigError::Write {
        path: path.display().to_string(),
        source,
    })?;

    Ok(LoadedSyncReceiverConfig {
        config: SyncReceiverConfig {
            sync_token: token.clone(),
        },
        community_patch_setup: Some(CommunityPatchSetup {
            token,
            url: receiver_url.to_string(),
        }),
    })
}

fn generate_sync_token() -> Result<String, SyncReceiverConfigError> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|source| SyncReceiverConfigError::GenerateToken { source })?;

    let mut token = String::with_capacity("crewopt_".len() + bytes.len() * 2);
    token.push_str("crewopt_");
    for byte in bytes {
        use std::fmt::Write as _;
        write!(&mut token, "{byte:02x}").expect("write generated token");
    }

    Ok(token)
}

fn is_not_found(error: &SyncReceiverConfigError) -> bool {
    matches!(
        error,
        SyncReceiverConfigError::Read { source, .. }
            if source.kind() == std::io::ErrorKind::NotFound
    )
}
