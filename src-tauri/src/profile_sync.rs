use crate::nip_manager::{decode_xml_bytes, parse_nip_xml};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::io::Read;
use std::sync::OnceLock;
use std::time::Duration;

const USER_AGENT: &str = concat!(
    "ngx-inspector/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/ARS-Nova401/ngx-inspector)"
);
const MAX_REMOTE_BYTES: u64 = 2 * 1024 * 1024; // 2 MB hard safety cap for remote JSON / .nip downloads

fn http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(8))
            .timeout_read(Duration::from_secs(20))
            .timeout(Duration::from_secs(30))
            .user_agent(USER_AGENT)
            .build()
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileRegistryManifest {
    pub registry_name: String,
    pub updated_at: String,
    pub profiles: Vec<RemoteProfileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteProfileEntry {
    pub id: String,
    pub title: String,
    pub author: String,
    pub description: String,
    pub executables: Vec<String>,
    pub min_driver: String,
    pub nip_url: String,
    pub sha256: String,
}

const ALLOWED_REMOTE_HOSTS: &[&str] = &[
    "raw.githubusercontent.com",
    "gist.githubusercontent.com",
    "github.com",
    "objects.githubusercontent.com",
];

/// Validates that a remote registry or `.nip` download URL uses HTTPS and targets an allowlisted
/// GitHub content host, blocking loopback, private network, and link-local addresses.
pub fn validate_remote_github_url(raw_url: &str) -> Result<String, String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err("Remote URL cannot be empty.".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Remote URL contains invalid whitespace or control characters.".to_string());
    }
    let Some(rest) = trimmed.strip_prefix("https://") else {
        return Err("Only HTTPS URLs are permitted for remote profile registries and .nip files.".to_string());
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("Invalid host authority in remote URL.".to_string());
    }
    let host_no_port = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    if host_no_port == "localhost"
        || host_no_port.starts_with("127.")
        || host_no_port.starts_with("10.")
        || host_no_port.starts_with("192.168.")
        || host_no_port.starts_with("169.254.")
        || host_no_port.starts_with('[')
    {
        return Err("Blocked loopback or private network URL.".to_string());
    }

    if !ALLOWED_REMOTE_HOSTS.contains(&host_no_port.as_str()) {
        return Err(format!(
            "Host '{host_no_port}' is not in the allowed GitHub registry allowlist (raw.githubusercontent.com, github.com, gist.githubusercontent.com)."
        ));
    }

    Ok(trimmed.to_string())
}

pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn is_valid_sha256_hex(expected: &str) -> bool {
    let clean = expected.trim();
    clean.len() == 64 && clean.bytes().all(|b| b.is_ascii_hexdigit())
}

fn fetch_bytes_capped(url: &str) -> Result<Vec<u8>, String> {
    let resp = http_agent()
        .get(url)
        .set("Accept", "application/json, application/xml, text/plain, */*")
        .call()
        .map_err(|e| format!("Failed downloading {url}: {e}"))?;

    let mut bytes = Vec::new();
    resp.into_reader()
        .take(MAX_REMOTE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Failed reading remote payload from {url}: {e}"))?;

    if (bytes.len() as u64) > MAX_REMOTE_BYTES {
        return Err(format!(
            "Remote payload exceeded the {} MB safety limit.",
            MAX_REMOTE_BYTES / (1024 * 1024)
        ));
    }
    Ok(bytes)
}

pub fn validate_registry_manifest(manifest: &ProfileRegistryManifest) -> Result<(), String> {
    if manifest.registry_name.trim().is_empty() {
        return Err("Registry manifest is missing a non-empty 'registry_name'.".to_string());
    }
    for entry in &manifest.profiles {
        if entry.id.trim().is_empty() || entry.title.trim().is_empty() {
            return Err("Registry contains a profile entry missing 'id' or 'title'.".to_string());
        }
        if entry.executables.is_empty() {
            return Err(format!(
                "Profile '{}' must declare at least one target executable.",
                entry.title
            ));
        }
        validate_remote_github_url(&entry.nip_url)?;
        if !is_valid_sha256_hex(&entry.sha256) {
            return Err(format!(
                "Profile '{}' has an invalid SHA-256 digest (expected 64 hex characters).",
                entry.title
            ));
        }
    }
    Ok(())
}

/// Fetches and strictly validates a GitHub-hosted `profiles-index.json` registry manifest.
pub fn fetch_profile_registry(url: &str) -> Result<ProfileRegistryManifest, String> {
    let validated_url = validate_remote_github_url(url)?;
    let bytes = fetch_bytes_capped(&validated_url)?;
    let manifest: ProfileRegistryManifest = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Invalid profiles-index.json schema from {validated_url}: {e}"))?;
    validate_registry_manifest(&manifest)?;
    Ok(manifest)
}

/// Downloads a remote `.nip` file over HTTPS, verifies its SHA-256 hash against `expected_sha256`,
/// and ensures it parses cleanly as NVIDIA Profile Inspector XML before returning it.
pub fn download_and_verify_nip(nip_url: &str, expected_sha256: &str) -> Result<String, String> {
    let validated_url = validate_remote_github_url(nip_url)?;
    if !is_valid_sha256_hex(expected_sha256) {
        return Err(
            "Refused download: expected_sha256 must be a valid 64-character hex SHA-256 digest."
                .to_string(),
        );
    }

    let bytes = fetch_bytes_capped(&validated_url)?;
    let actual_sha = compute_sha256_hex(&bytes);
    let expected_lower = expected_sha256.trim().to_ascii_lowercase();

    if actual_sha != expected_lower {
        return Err(format!(
            "SHA-256 verification failed for {validated_url}: expected {expected_lower}, got {actual_sha}."
        ));
    }

    let xml = decode_xml_bytes(&bytes)?;
    let _ = parse_nip_xml(&xml)?;
    Ok(xml)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_validator_allows_github_raw_and_blocks_private_or_http_urls() {
        assert!(validate_remote_github_url(
            "https://raw.githubusercontent.com/ARS-Nova401/ngx-profiles/main/profiles-index.json"
        )
        .is_ok());
        assert!(validate_remote_github_url("http://raw.githubusercontent.com/test.json").is_err());
        assert!(validate_remote_github_url("https://127.0.0.1/profiles-index.json").is_err());
        assert!(validate_remote_github_url("https://localhost/profiles-index.json").is_err());
        assert!(validate_remote_github_url("https://169.254.169.254/latest/meta-data").is_err());
        assert!(validate_remote_github_url("https://evil.example.com/profiles.json").is_err());
    }

    #[test]
    fn validates_strict_registry_schema_and_sha256_computation() {
        let sample_nip = b"<ArrayOfProfile><Profile><ProfileName>Test</ProfileName><Executeables><string>game.exe</string></Executeables><Settings/></Profile></ArrayOfProfile>";
        let digest = compute_sha256_hex(sample_nip);
        assert!(is_valid_sha256_hex(&digest));

        let json = format!(
            r#"{{
              "registry_name": "Community Test Registry",
              "updated_at": "2026-12-03T00:00:00Z",
              "profiles": [
                {{
                  "id": "cp2077_clarity",
                  "title": "Cyberpunk 2077 DLAA Clarity",
                  "author": "ARS-Nova401",
                  "description": "Low latency + crisp AF/LOD preset.",
                  "executables": ["Cyberpunk2077.exe"],
                  "min_driver": "560.00",
                  "nip_url": "https://raw.githubusercontent.com/ARS-Nova401/ngx-profiles/main/cp2077.nip",
                  "sha256": "{digest}"
                }}
              ]
            }}"#
        );

        let parsed: ProfileRegistryManifest = serde_json::from_str(&json).unwrap();
        assert!(validate_registry_manifest(&parsed).is_ok());
        assert_eq!(parsed.profiles[0].executables[0], "Cyberpunk2077.exe");
    }
}
