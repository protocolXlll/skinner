use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use log::{info, warn};

use crate::assets::link_into_steam;
use crate::cdp::{Browser, Page};
use crate::changes::Snapshot;
use crate::inject::{
    PartKind, PreparedPart, VERSION_PROBE, parts_for, prepare, reset_script, run_script, version_of,
};
use crate::skin::load_all;
use crate::translate::ClassMap;
use crate::windows::Window;

const DEBUGGER: &str = "http://127.0.0.1:8080";
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const RECONNECT_DELAY: Duration = Duration::from_secs(3);
const SHARED_CONTEXT: &str = "SharedJSContext";
const NAV_PATCH: &str = include_str!("nav_patch.js");

pub struct Service {
    pub skins_dir: PathBuf,
    pub steam_ui: PathBuf,
    pub classes: ClassMap,
}

#[derive(Default)]
struct Loaded {
    snapshot: Snapshot,
    parts: Vec<PreparedPart>,
    has_skins: bool,
}

impl Service {
    pub async fn run(&self) -> ! {
        let mut loaded = Loaded::default();
        loop {
            if let Err(error) = self.connected(&mut loaded).await {
                warn!("lost Steam: {error:#}");
            }
            tokio::time::sleep(RECONNECT_DELAY).await;
        }
    }

    async fn connected(&self, loaded: &mut Loaded) -> Result<()> {
        let mut browser = Browser::connect(DEBUGGER).await?;
        info!("connected to Steam");
        if let Err(error) = link_into_steam(&self.steam_ui, &self.skins_dir) {
            warn!("skin images will not load: {error:#}");
        }
        let mut sessions: HashMap<String, String> = HashMap::new();
        loop {
            *loaded = self.reload_if_changed(std::mem::take(loaded));
            let pages = browser.pages().await?;
            sessions.retain(|id, _| pages.iter().any(|p| &p.target_id == id));
            for page in &pages {
                if let Err(error) = style_page(loaded, &mut browser, &mut sessions, page).await {
                    warn!("window {:?}: {error:#}", page.title);
                    sessions.remove(&page.target_id);
                }
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }

    fn reload_if_changed(&self, loaded: Loaded) -> Loaded {
        let snapshot = Snapshot::of(&self.skins_dir);
        if snapshot == loaded.snapshot {
            return loaded;
        }
        let skins = load_all(&self.skins_dir);
        match prepare(&skins, &self.classes) {
            Ok(parts) => {
                let names: Vec<&str> = skins.iter().map(|s| s.name.as_str()).collect();
                info!("skins loaded: {names:?}");
                Loaded {
                    snapshot,
                    parts,
                    has_skins: !skins.is_empty(),
                }
            }
            Err(error) => {
                warn!("skins not reloaded, keeping the previous ones: {error:#}");
                Loaded { snapshot, ..loaded }
            }
        }
    }
}

async fn style_page(
    loaded: &Loaded,
    browser: &mut Browser,
    sessions: &mut HashMap<String, String>,
    page: &Page,
) -> Result<()> {
    let window = Window {
        title: page.title.clone(),
        url: page.url.clone(),
    };
    let parts = parts_for(&loaded.parts, &window);
    let needs_nav_patch = loaded.has_skins && page.title == SHARED_CONTEXT;
    let touched_before = sessions.contains_key(&page.target_id);
    if parts.is_empty() && !needs_nav_patch && !touched_before {
        return Ok(());
    }
    let session = match sessions.get(&page.target_id) {
        Some(session) => session.clone(),
        None => {
            let session = browser.attach(&page.target_id).await?;
            sessions.insert(page.target_id.clone(), session.clone());
            session
        }
    };
    if needs_nav_patch {
        let result = browser.evaluate(&session, NAV_PATCH).await?;
        if result != "already" {
            info!("navigation patch: {result}");
        }
    }
    let version = version_of(&parts);
    if browser.evaluate(&session, VERSION_PROBE).await? == version.as_str() {
        return Ok(());
    }
    let failed_cleanups = browser
        .evaluate(&session, &reset_script(&parts, &version)?)
        .await?;
    for failure in failed_cleanups.as_array().into_iter().flatten() {
        warn!(
            "window {:?}: a skin script failed to undo itself: {failure}",
            page.title
        );
    }
    let scripts: Vec<_> = parts
        .iter()
        .filter(|p| p.kind == PartKind::Script)
        .collect();
    for script in &scripts {
        if let Err(error) = browser.evaluate(&session, &run_script(script)).await {
            warn!("script {}: {error:#}", script.id);
        }
    }
    info!(
        "styled {:?}: {} styles, {} scripts",
        page.title,
        parts.len() - scripts.len(),
        scripts.len()
    );
    Ok(())
}
