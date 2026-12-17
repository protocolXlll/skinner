use std::path::Path;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use log::{info, warn};

use crate::translate::ClassMap;

const SOURCE: &str = "https://raw.githubusercontent.com/protocolXlll/skinner/master/classes.json";
const MAX_AGE: Duration = Duration::from_secs(60 * 60);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(20);

pub async fn load(cache: &Path) -> Result<ClassMap> {
    if is_stale(cache) {
        match download().await {
            Ok((text, classes)) => {
                save(cache, &text).await?;
                info!("class table updated: {} names", classes.len());
                return Ok(classes);
            }
            Err(error) => warn!("class table not updated, using the saved one: {error:#}"),
        }
    }
    let text = tokio::fs::read_to_string(cache)
        .await
        .with_context(|| format!("no class table at {}", cache.display()))?;
    ClassMap::from_json(&text)
}

fn is_stale(cache: &Path) -> bool {
    let age = std::fs::metadata(cache)
        .and_then(|m| m.modified())
        .map(|modified| {
            SystemTime::now()
                .duration_since(modified)
                .unwrap_or_default()
        });
    age.map_or(true, |age| age > MAX_AGE)
}

async fn download() -> Result<(String, ClassMap)> {
    let client = reqwest::Client::builder()
        .timeout(DOWNLOAD_TIMEOUT)
        .build()?;
    let text = client
        .get(SOURCE)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let classes = ClassMap::from_json(&text)?;
    Ok((text, classes))
}

async fn save(cache: &Path, text: &str) -> Result<()> {
    let partial = cache.with_extension("partial");
    tokio::fs::write(&partial, text)
        .await
        .with_context(|| format!("cannot write {}", partial.display()))?;
    tokio::fs::rename(&partial, cache)
        .await
        .with_context(|| format!("cannot replace {}", cache.display()))
}
