use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use thiserror::Error;

const DEFAULT_BASE_URL: &str =
    "https://cdn-nv3-live.startrek.digitgaming.com/gateway/v2/translations/prime";

pub const SUPPORTED_LANGUAGES: [StfcLanguage; 12] = [
    StfcLanguage::En,
    StfcLanguage::Fr,
    StfcLanguage::De,
    StfcLanguage::It,
    StfcLanguage::Es,
    StfcLanguage::Pt,
    StfcLanguage::Tr,
    StfcLanguage::Ru,
    StfcLanguage::Ja,
    StfcLanguage::Ko,
    StfcLanguage::Cn,
    StfcLanguage::Hk,
];

pub const LOCALIZATION_CATEGORIES: [LocalizationCategory; 3] = [
    LocalizationCategory::Ships,
    LocalizationCategory::OfficerNames,
    LocalizationCategory::OfficerShortNames,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StfcLanguage {
    En,
    Fr,
    De,
    It,
    Es,
    Pt,
    Tr,
    Ru,
    Ja,
    Ko,
    Cn,
    Hk,
}

impl StfcLanguage {
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
            Self::De => "de",
            Self::It => "it",
            Self::Es => "es",
            Self::Pt => "pt",
            Self::Tr => "tr",
            Self::Ru => "ru",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Cn => "cn",
            Self::Hk => "hk",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_ascii_lowercase().as_str() {
            "en" => Some(Self::En),
            "fr" => Some(Self::Fr),
            "de" => Some(Self::De),
            "it" => Some(Self::It),
            "es" => Some(Self::Es),
            "pt" => Some(Self::Pt),
            "tr" => Some(Self::Tr),
            "ru" => Some(Self::Ru),
            "ja" => Some(Self::Ja),
            "ko" => Some(Self::Ko),
            "cn" => Some(Self::Cn),
            "hk" => Some(Self::Hk),
            _ => None,
        }
    }
}

impl fmt::Display for StfcLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalizationCategory {
    Ships,
    OfficerNames,
    OfficerShortNames,
}

impl LocalizationCategory {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Ships => "ships",
            Self::OfficerNames => "officer_names",
            Self::OfficerShortNames => "officer_short_names",
        }
    }
}

impl fmt::Display for LocalizationCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalizationCategoryMap {
    pub version: String,
    pub language: StfcLanguage,
    pub category: LocalizationCategory,
    pub entries: HashMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StfcLocalization {
    maps: HashMap<(StfcLanguage, LocalizationCategory), LocalizationCategoryMap>,
}

impl StfcLocalization {
    pub fn from_maps<I>(maps: I) -> Self
    where
        I: IntoIterator<Item = LocalizationCategoryMap>,
    {
        let maps = maps
            .into_iter()
            .map(|map| ((map.language, map.category), map))
            .collect();
        Self { maps }
    }

    pub fn ship_name(&self, language: StfcLanguage, loca_id: &str) -> Option<&str> {
        let entries = self.entries(language, LocalizationCategory::Ships)?;
        if let Some(name) = lookup_trimmed(entries, loca_id) {
            return Some(name);
        }

        let candidate = format!("ship_name_{loca_id}");
        if let Some(name) = lookup_trimmed(entries, &candidate) {
            return Some(name);
        }

        let candidate = format!("ship_{loca_id}");
        if let Some(name) = lookup_trimmed(entries, &candidate) {
            return Some(name);
        }

        let candidate = format!("marauder_name_only_{loca_id}");
        lookup_trimmed(entries, &candidate)
    }

    pub fn officer_name(&self, language: StfcLanguage, loca_id: &str) -> Option<&str> {
        let entries = self.entries(language, LocalizationCategory::OfficerNames)?;
        let candidate = format!("officer_name_{loca_id}");
        lookup_trimmed(entries, &candidate).or_else(|| lookup_trimmed(entries, loca_id))
    }

    pub fn officer_short_name(&self, language: StfcLanguage, loca_id: &str) -> Option<&str> {
        let entries = self.entries(language, LocalizationCategory::OfficerShortNames)?;
        let short_candidate = format!("officer_name_short_{loca_id}");
        if let Some(name) = lookup_trimmed(entries, &short_candidate) {
            return Some(name);
        }

        let full_candidate = format!("officer_name_{loca_id}");
        lookup_trimmed(entries, &full_candidate).or_else(|| lookup_trimmed(entries, loca_id))
    }

    pub fn category_map(
        &self,
        language: StfcLanguage,
        category: LocalizationCategory,
    ) -> Option<&LocalizationCategoryMap> {
        self.maps.get(&(language, category))
    }

    fn entries(
        &self,
        language: StfcLanguage,
        category: LocalizationCategory,
    ) -> Option<&HashMap<String, String>> {
        self.category_map(language, category)
            .map(|category| &category.entries)
    }
}

#[derive(Debug, Clone)]
pub struct StfcLocalizationClient {
    http: reqwest::Client,
    base_url: String,
    cache_dir: PathBuf,
}

impl StfcLocalizationClient {
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self::with_base_url(DEFAULT_BASE_URL, cache_dir)
    }

    pub fn with_base_url(base_url: impl Into<String>, cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url: base_url.into(),
            cache_dir: cache_dir.into(),
        }
    }

    pub async fn fetch_category(
        &self,
        language: StfcLanguage,
        category: LocalizationCategory,
    ) -> Result<LocalizationCategoryMap, StfcLocalizationError> {
        let url = format!(
            "{}/{}?language={}",
            self.base_url.trim_end_matches('/'),
            category.key(),
            language.code()
        );
        let body = self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;

        parse_localization_response(language, category, &body)
    }

    pub async fn fetch_language(
        &self,
        language: StfcLanguage,
    ) -> Result<StfcLocalization, StfcLocalizationError> {
        let mut maps = Vec::with_capacity(LOCALIZATION_CATEGORIES.len());
        for category in LOCALIZATION_CATEGORIES {
            maps.push(self.fetch_category(language, category).await?);
        }
        Ok(StfcLocalization::from_maps(maps))
    }

    pub async fn load_or_fetch_category(
        &self,
        language: StfcLanguage,
        category: LocalizationCategory,
    ) -> Result<LocalizationCategoryMap, StfcLocalizationError> {
        if let Some(cached) = self.load_cached_category(language, category).await? {
            return Ok(cached);
        }

        let fetched = self.fetch_category(language, category).await?;
        self.save_category(&fetched).await?;
        Ok(fetched)
    }

    pub async fn load_or_fetch_language(
        &self,
        language: StfcLanguage,
    ) -> Result<StfcLocalization, StfcLocalizationError> {
        let mut maps = Vec::with_capacity(LOCALIZATION_CATEGORIES.len());
        for category in LOCALIZATION_CATEGORIES {
            maps.push(self.load_or_fetch_category(language, category).await?);
        }
        Ok(StfcLocalization::from_maps(maps))
    }

    pub async fn load_cached_category(
        &self,
        language: StfcLanguage,
        category: LocalizationCategory,
    ) -> Result<Option<LocalizationCategoryMap>, StfcLocalizationError> {
        let Some(path) = self.latest_cache_path(language, category).await? else {
            return Ok(None);
        };

        let bytes =
            tokio::fs::read(&path)
                .await
                .map_err(|source| StfcLocalizationError::ReadCache {
                    path: path.display().to_string(),
                    source,
                })?;
        let map = serde_json::from_slice::<LocalizationCategoryMap>(&bytes).map_err(|source| {
            StfcLocalizationError::DecodeCache {
                path: path.display().to_string(),
                source,
            }
        })?;
        if map.language != language || map.category != category {
            return Err(StfcLocalizationError::CacheMismatch {
                path: path.display().to_string(),
                expected_language: language,
                expected_category: category,
                found_language: map.language,
                found_category: map.category,
            });
        }

        Ok(Some(map))
    }

    pub async fn save_category(
        &self,
        map: &LocalizationCategoryMap,
    ) -> Result<PathBuf, StfcLocalizationError> {
        tokio::fs::create_dir_all(&self.cache_dir)
            .await
            .map_err(|source| StfcLocalizationError::WriteCache {
                path: self.cache_dir.display().to_string(),
                source,
            })?;

        let path = self.cache_path(map.language, map.category, &map.version);
        let tmp_path = path.with_extension("json.tmp");
        let bytes = serde_json::to_vec_pretty(map)
            .map_err(|source| StfcLocalizationError::EncodeCache { source })?;
        tokio::fs::write(&tmp_path, bytes).await.map_err(|source| {
            StfcLocalizationError::WriteCache {
                path: tmp_path.display().to_string(),
                source,
            }
        })?;
        tokio::fs::rename(&tmp_path, &path)
            .await
            .map_err(|source| StfcLocalizationError::WriteCache {
                path: path.display().to_string(),
                source,
            })?;

        Ok(path)
    }

    fn cache_path(
        &self,
        language: StfcLanguage,
        category: LocalizationCategory,
        version: &str,
    ) -> PathBuf {
        self.cache_dir
            .join(cache_file_name(language, category, version))
    }

    async fn latest_cache_path(
        &self,
        language: StfcLanguage,
        category: LocalizationCategory,
    ) -> Result<Option<PathBuf>, StfcLocalizationError> {
        let mut entries = match tokio::fs::read_dir(&self.cache_dir).await {
            Ok(entries) => entries,
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(StfcLocalizationError::ReadCacheDir {
                    path: self.cache_dir.display().to_string(),
                    source,
                });
            }
        };
        let prefix = cache_file_prefix(language, category);
        let mut latest: Option<(SystemTime, PathBuf)> = None;

        while let Some(entry) =
            entries
                .next_entry()
                .await
                .map_err(|source| StfcLocalizationError::ReadCacheDir {
                    path: self.cache_dir.display().to_string(),
                    source,
                })?
        {
            let path = entry.path();
            let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !file_name.starts_with(&prefix) || !file_name.ends_with(".json") {
                continue;
            }

            let modified = entry
                .metadata()
                .await
                .ok()
                .and_then(|metadata| metadata.modified().ok())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            let is_newer = latest
                .as_ref()
                .map(|(latest_modified, latest_path)| {
                    modified > *latest_modified
                        || (modified == *latest_modified && path > *latest_path)
                })
                .unwrap_or(true);
            if is_newer {
                latest = Some((modified, path));
            }
        }

        Ok(latest.map(|(_, path)| path))
    }
}

#[derive(Debug, Error)]
pub enum StfcLocalizationError {
    #[error("request STFC localization: {0}")]
    Request(#[from] reqwest::Error),
    #[error("decode STFC localization response: {0}")]
    Decode(serde_json::Error),
    #[error("STFC localization response code {code} for {language}/{category}")]
    ResponseCode {
        language: StfcLanguage,
        category: LocalizationCategory,
        code: u16,
    },
    #[error("missing STFC localization category {category} for {language}")]
    MissingCategory {
        language: StfcLanguage,
        category: LocalizationCategory,
    },
    #[error("read STFC localization cache directory {path}: {source}")]
    ReadCacheDir {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("read STFC localization cache {path}: {source}")]
    ReadCache {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("decode STFC localization cache {path}: {source}")]
    DecodeCache {
        path: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("encode STFC localization cache: {source}")]
    EncodeCache {
        #[source]
        source: serde_json::Error,
    },
    #[error("write STFC localization cache {path}: {source}")]
    WriteCache {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "STFC localization cache {path} is for {found_language}/{found_category}, expected {expected_language}/{expected_category}"
    )]
    CacheMismatch {
        path: String,
        expected_language: StfcLanguage,
        expected_category: LocalizationCategory,
        found_language: StfcLanguage,
        found_category: LocalizationCategory,
    },
}

pub fn parse_localization_response(
    language: StfcLanguage,
    category: LocalizationCategory,
    json: &str,
) -> Result<LocalizationCategoryMap, StfcLocalizationError> {
    let response = serde_json::from_str::<LocalizationResponse>(json)
        .map_err(StfcLocalizationError::Decode)?;
    if response.code != 200 {
        return Err(StfcLocalizationError::ResponseCode {
            language,
            category,
            code: response.code,
        });
    }

    let rows = response
        .translations
        .get(category.key())
        .ok_or(StfcLocalizationError::MissingCategory { language, category })?;
    let entries = rows
        .iter()
        .filter_map(|row| {
            let key = row.key.trim();
            let text = row.text.trim();
            if key.is_empty() || text.is_empty() {
                None
            } else {
                Some((key.to_string(), text.to_string()))
            }
        })
        .collect();

    Ok(LocalizationCategoryMap {
        version: response.version,
        language,
        category,
        entries,
    })
}

fn lookup_trimmed<'a>(entries: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    entries
        .get(key)
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
}

fn cache_file_prefix(language: StfcLanguage, category: LocalizationCategory) -> String {
    format!("{}-{}-", language.code(), category.key())
}

fn cache_file_name(
    language: StfcLanguage,
    category: LocalizationCategory,
    version: &str,
) -> String {
    format!(
        "{}{}.json",
        cache_file_prefix(language, category),
        sanitize_cache_fragment(version)
    )
}

fn sanitize_cache_fragment(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

#[derive(Debug, Deserialize)]
struct LocalizationResponse {
    code: u16,
    translations: HashMap<String, Vec<LocalizationRow>>,
    version: String,
}

#[derive(Debug, Deserialize)]
struct LocalizationRow {
    key: String,
    text: String,
}
