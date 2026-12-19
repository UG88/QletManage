use chrono::{DateTime, Utc};
use qletmanage_core::{QletError, Result, ScanStatus, VirusTotalVerdict};
use reqwest::header::{HeaderMap, HeaderValue};
use reqwest::{multipart, Client, StatusCode};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone)]
pub struct VirusTotalClient {
    http: Client,
    base_url: String,
}

#[derive(Debug, Deserialize)]
struct VtFileResponse {
    data: VtFileData,
}

#[derive(Debug, Deserialize)]
struct VtFileData {
    id: String,
    attributes: VtFileAttributes,
}

#[derive(Debug, Deserialize)]
struct VtFileAttributes {
    last_analysis_date: Option<i64>,
    last_analysis_stats: Option<VtStats>,
    last_analysis_results: Option<HashMap<String, VtEngineResult>>,
}

#[derive(Debug, Deserialize)]
struct VtStats {
    malicious: Option<u32>,
    suspicious: Option<u32>,
    harmless: Option<u32>,
    undetected: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct VtEngineResult {
    engine_name: Option<String>,
    category: Option<String>,
    result: Option<String>,
}

#[derive(Debug, Deserialize)]
struct VtUploadResponse {
    data: VtUploadData,
}

#[derive(Debug, Deserialize)]
struct VtUploadData {
    id: String,
}

impl VirusTotalClient {
    pub fn new(api_key: &str) -> Result<Self> {
        Self::with_base_url("https://www.virustotal.com/api/v3", api_key)
    }

    pub fn with_base_url(base_url: impl Into<String>, api_key: &str) -> Result<Self> {
        let mut headers = HeaderMap::new();
        let key_header = HeaderValue::from_str(api_key.trim())
            .map_err(|_| QletError::Auth("Invalid VirusTotal API key format".to_string()))?;
        headers.insert("x-apikey", key_header);

        let http = Client::builder()
            .default_headers(headers)
            .build()
            .map_err(|e| QletError::Network(e.to_string()))?;

        Ok(Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
        })
    }

    /// Hash-first lookup: checks VirusTotal reputation by SHA-256 without uploading file bytes.
    pub async fn lookup_hash(&self, sha256: &str) -> Result<VirusTotalVerdict> {
        let url = format!("{}/files/{}", self.base_url, sha256.trim());
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;

        match resp.status() {
            StatusCode::OK => {
                let parsed: VtFileResponse = resp
                    .json()
                    .await
                    .map_err(|e| QletError::Network(e.to_string()))?;
                Ok(build_verdict(sha256, parsed))
            }
            StatusCode::NOT_FOUND => Ok(VirusTotalVerdict {
                sha256: sha256.to_string(),
                status: ScanStatus::Unknown,
                malicious: 0,
                suspicious: 0,
                harmless: 0,
                undetected: 0,
                total_engines: 0,
                analysis_date: None,
                permalink: None,
                engine_highlights: Vec::new(),
                message: "Hash not found in VirusTotal database (Unknown).".to_string(),
            }),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Err(QletError::Auth(
                "VirusTotal API key rejected or lacks entitlement".to_string(),
            )),
            StatusCode::TOO_MANY_REQUESTS => Err(QletError::RateLimited(
                "VirusTotal API rate limit exceeded (429)".to_string(),
            )),
            status => {
                let body = resp.text().await.unwrap_or_default();
                Err(QletError::Network(format!(
                    "VirusTotal returned {status}: {body}"
                )))
            }
        }
    }

    /// Explicit-consent file submission. Callers MUST obtain user consent and verify no secrets
    /// are present before calling this method.
    pub async fn submit_file_with_consent(
        &self,
        path: &Path,
        user_consented: bool,
    ) -> Result<String> {
        if !user_consented {
            return Err(QletError::SecurityBlocked(
                "VirusTotal file upload requires explicit user consent".to_string(),
            ));
        }

        let bytes = std::fs::read(path)?;
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file.bin")
            .to_string();

        let part = multipart::Part::bytes(bytes).file_name(filename);
        let form = multipart::Form::new().part("file", part);
        let url = format!("{}/files", self.base_url);

        let resp = self
            .http
            .post(&url)
            .multipart(form)
            .send()
            .await
            .map_err(|e| QletError::Network(e.to_string()))?;

        match resp.status() {
            StatusCode::OK => {
                let parsed: VtUploadResponse = resp
                    .json()
                    .await
                    .map_err(|e| QletError::Network(e.to_string()))?;
                Ok(parsed.data.id)
            }
            StatusCode::TOO_MANY_REQUESTS => Err(QletError::RateLimited(
                "VirusTotal upload rate limit exceeded".to_string(),
            )),
            status => {
                let body = resp.text().await.unwrap_or_default();
                Err(QletError::Network(format!(
                    "VirusTotal upload failed ({status}): {body}"
                )))
            }
        }
    }
}

fn build_verdict(sha256: &str, parsed: VtFileResponse) -> VirusTotalVerdict {
    let attrs = parsed.data.attributes;
    let stats = attrs.last_analysis_stats.unwrap_or(VtStats {
        malicious: Some(0),
        suspicious: Some(0),
        harmless: Some(0),
        undetected: Some(0),
    });

    let malicious = stats.malicious.unwrap_or(0);
    let suspicious = stats.suspicious.unwrap_or(0);
    let harmless = stats.harmless.unwrap_or(0);
    let undetected = stats.undetected.unwrap_or(0);
    let total_engines = malicious + suspicious + harmless + undetected;

    let status = if malicious > 0 {
        ScanStatus::Malicious
    } else if suspicious > 0 {
        ScanStatus::Suspicious
    } else if total_engines > 0 {
        ScanStatus::Clean
    } else {
        ScanStatus::Unknown
    };

    let mut engine_highlights = Vec::new();
    if let Some(results) = attrs.last_analysis_results {
        for (key, res) in results {
            let cat = res.category.as_deref().unwrap_or("");
            if cat == "malicious" || cat == "suspicious" {
                let name = res.engine_name.unwrap_or(key);
                let label = res.result.unwrap_or_else(|| cat.to_string());
                engine_highlights.push(format!("{name}: {label}"));
            }
        }
    }
    engine_highlights.sort();

    let analysis_date = attrs
        .last_analysis_date
        .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0));

    VirusTotalVerdict {
        sha256: parsed.data.id,
        status,
        malicious,
        suspicious,
        harmless,
        undetected,
        total_engines,
        analysis_date,
        permalink: Some(format!("https://www.virustotal.com/gui/file/{sha256}")),
        engine_highlights,
        message: format!(
            "{} ({} malicious, {} suspicious, {} total engines)",
            status.label(),
            malicious,
            suspicious,
            total_engines
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn hash_lookup_clean_and_unknown() {
        let server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/files/abc123"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {
                    "id": "abc123",
                    "attributes": {
                        "last_analysis_date": 1766100000,
                        "last_analysis_stats": {
                            "malicious": 0,
                            "suspicious": 0,
                            "harmless": 5,
                            "undetected": 60
                        }
                    }
                }
            })))
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/files/missing"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let client = VirusTotalClient::with_base_url(server.uri(), "vt_key").unwrap();
        let clean = client.lookup_hash("abc123").await.unwrap();
        assert_eq!(clean.status, ScanStatus::Clean);
        assert_eq!(clean.total_engines, 65);

        let unknown = client.lookup_hash("missing").await.unwrap();
        assert_eq!(unknown.status, ScanStatus::Unknown);
    }

    #[tokio::test]
    async fn file_upload_requires_consent() {
        let client = VirusTotalClient::with_base_url("http://127.0.0.1:9", "vt_key").unwrap();
        let err = client
            .submit_file_with_consent(Path::new("nonexistent.bin"), false)
            .await
            .expect_err("must block without consent");
        assert!(matches!(err, QletError::SecurityBlocked(_)));
    }

    #[tokio::test]
    async fn handles_malicious_auth_ratelimit_and_consented_upload() {
        let server = MockServer::start().await;

        Mock::given(method("GET"))
            .and(path("/files/badhash"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {
                    "id": "badhash",
                    "attributes": {
                        "last_analysis_stats": { "malicious": 3, "suspicious": 1, "harmless": 10, "undetected": 50 },
                        "last_analysis_results": {
                            "EngineA": { "engine_name": "EngineA", "category": "malicious", "result": "Trojan.Test" }
                        }
                    }
                }
            })))
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/files/unauth"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;

        Mock::given(method("GET"))
            .and(path("/files/limited"))
            .respond_with(ResponseTemplate::new(429))
            .mount(&server)
            .await;

        Mock::given(method("POST"))
            .and(path("/files"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": { "id": "analysis-123" }
            })))
            .mount(&server)
            .await;

        let client = VirusTotalClient::with_base_url(server.uri(), "vt_key").unwrap();
        let bad = client.lookup_hash("badhash").await.unwrap();
        assert_eq!(bad.status, ScanStatus::Malicious);
        assert_eq!(bad.malicious, 3);
        assert!(bad.engine_highlights.iter().any(|h| h.contains("EngineA")));

        assert!(matches!(
            client.lookup_hash("unauth").await.unwrap_err(),
            QletError::Auth(_)
        ));
        assert!(matches!(
            client.lookup_hash("limited").await.unwrap_err(),
            QletError::RateLimited(_)
        ));

        let tmp = std::env::temp_dir().join("qlet_vt_test_sample.txt");
        std::fs::write(&tmp, b"safe sample").unwrap();
        let id = client.submit_file_with_consent(&tmp, true).await.unwrap();
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(id, "analysis-123");
    }
}
