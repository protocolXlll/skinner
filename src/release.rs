use std::time::Duration;

use anyhow::{Context, Result};
use serde::Deserialize;

const API: &str = "https://api.github.com/repos";
const TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
    pub tarball_url: String,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

impl Release {
    pub fn asset(&self, name: &str) -> Option<&str> {
        self.assets
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.browser_download_url.as_str())
    }
}

pub fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent("skinner")
        .timeout(TIMEOUT)
        .build()?)
}

pub async fn latest(client: &reqwest::Client, repo: &str) -> Result<Release> {
    client
        .get(format!("{API}/{repo}/releases/latest"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
        .with_context(|| format!("{repo} has an unreadable release"))
}

pub async fn download(client: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let bytes = client
        .get(url)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    Ok(bytes.to_vec())
}

pub fn is_newer(tag: &str, current: &str) -> bool {
    match (parse_version(tag), parse_version(current)) {
        (Some(tag), Some(current)) => tag > current,
        _ => false,
    }
}

fn parse_version(text: &str) -> Option<Vec<u64>> {
    text.trim_start_matches('v')
        .split('.')
        .map(|part| part.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_version_is_newer() {
        assert!(is_newer("v0.2.0", "0.1.9"));
        assert!(is_newer("v0.10.0", "0.9.0"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v0.0.9", "0.1.0"));
        assert!(!is_newer("nightly", "0.1.0"));
    }

    #[test]
    fn finds_an_asset_by_name() {
        let release: Release = serde_json::from_str(
            r#"{"tag_name":"v1","tarball_url":"t","assets":[{"name":"a","browser_download_url":"u"}]}"#,
        )
        .unwrap();
        assert_eq!(release.asset("a"), Some("u"));
        assert_eq!(release.asset("b"), None);
    }
}
