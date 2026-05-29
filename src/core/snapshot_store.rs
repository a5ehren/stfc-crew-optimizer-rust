use std::io::Write;
use std::path::Path;

use thiserror::Error;

use crate::core::raw_snapshot::RawSnapshot;

#[derive(Debug, Error)]
pub enum SnapshotStoreError {
    #[error("create snapshot directory {path}: {source}")]
    CreateDir {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("read snapshot {path}: {source}")]
    Read {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("read snapshot {path}: {source}")]
    Decode {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("write snapshot {path}: {source}")]
    Write {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("snapshot persistence task failed: {0}")]
    TaskJoin(String),
}

pub fn load_snapshot(path: &Path) -> Result<RawSnapshot, SnapshotStoreError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => {
            return Ok(RawSnapshot::default());
        }
        Err(source) => {
            return Err(SnapshotStoreError::Read {
                path: path.display().to_string(),
                source,
            });
        }
    };

    serde_json::from_slice(&bytes).map_err(|source| SnapshotStoreError::Decode {
        path: path.display().to_string(),
        source,
    })
}

pub fn save_snapshot(path: &Path, snapshot: &RawSnapshot) -> Result<(), SnapshotStoreError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| SnapshotStoreError::CreateDir {
            path: parent.display().to_string(),
            source,
        })?;
    }

    let tmp_path = path.with_extension("json.tmp");
    let bytes =
        serde_json::to_vec_pretty(snapshot).map_err(|source| SnapshotStoreError::Decode {
            path: path.display().to_string(),
            source,
        })?;

    {
        let mut file =
            std::fs::File::create(&tmp_path).map_err(|source| SnapshotStoreError::Write {
                path: tmp_path.display().to_string(),
                source,
            })?;
        file.write_all(&bytes)
            .map_err(|source| SnapshotStoreError::Write {
                path: tmp_path.display().to_string(),
                source,
            })?;
        file.sync_all()
            .map_err(|source| SnapshotStoreError::Write {
                path: tmp_path.display().to_string(),
                source,
            })?;
    }

    std::fs::rename(&tmp_path, path).map_err(|source| SnapshotStoreError::Write {
        path: path.display().to_string(),
        source,
    })
}
