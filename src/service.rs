use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use log::{info, warn};
use tokio::sync::watch;

use crate::assets::link_into_steam;
use crate::cdp::{Browser, Page};
use crate::changes::Snapshot;
use crate::inject::{
    PartKind, PreparedPart, VERSION_PROBE, parts_for, prepare, reset_script, run_script, version_of,
};
use crate::qam::{SkinEntry, exchange_script, read_reply};
use crate::settings::Settings;
use crate::skin::{Skin, load_all};
use crate::translate::ClassMap;
use crate::windows::Window;

pub const DEBUGGER: &str = "http://127.0.0.1:8080";
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const RECONNECT_DELAY: Duration = Duration::from_secs(3);
const SHARED_CONTEXT: &str = "SharedJSContext";
const NAV_PATCH: &str = concat!(
    include_str!("steam_modules.js"),
    include_str!("nav_patch.js")
);

pub struct Service {
    pub skins_dir: PathBuf,
    pub settings_path: PathBuf,
    pub steam_ui: PathBuf,
    pub classes: ClassMap,
    pub menu_blur: watch::Sender<bool>,
}

#[derive(Default)]
struct Loaded {
    snapshot: Snapshot,
    settings: Settings,
    entries: Vec<SkinEntry>,
    parts: Vec<PreparedPart>,
    has_skins: bool,
    tab_state: String,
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
            if let Some(shared) = pages.iter().find(|p| p.title == SHARED_CONTEXT)
                && let Err(error) = self
                    .sync_tab(loaded, &mut browser, &mut sessions, shared)
                    .await
            {
                warn!("Skinner tab: {error:#}");
                sessions.remove(&shared.target_id);
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }

    fn reload_if_changed(&self, loaded: Loaded) -> Loaded {
        let snapshot = Snapshot::of(&self.skins_dir);
        let settings = Settings::load(&self.settings_path);
        if snapshot == loaded.snapshot && settings == loaded.settings {
            return loaded;
        }
        let skins = load_all(&self.skins_dir);
        let enabled: Vec<Skin> = skins
            .iter()
            .filter(|s| settings.is_enabled(&s.folder()))
            .map(Skin::clone)
            .collect();
        let entries = skins
            .iter()
            .map(|s| SkinEntry {
                folder: s.folder(),
                name: s.name.clone(),
                enabled: settings.is_enabled(&s.folder()),
            })
            .collect();
        match prepare(&enabled, &self.classes) {
            Ok(parts) => {
                let names: Vec<&str> = enabled.iter().map(|s| s.name.as_str()).collect();
                info!("skins on: {names:?}");
                self.menu_blur
                    .send_replace(enabled.iter().any(|s| s.gamescope_blur));
                Loaded {
                    snapshot,
                    settings,
                    entries,
                    parts,
                    has_skins: !enabled.is_empty(),
                    tab_state: loaded.tab_state,
                }
            }
            Err(error) => {
                warn!("skins not reloaded, keeping the previous ones: {error:#}");
                Loaded {
                    snapshot,
                    settings,
                    ..loaded
                }
            }
        }
    }

    async fn sync_tab(
        &self,
        loaded: &mut Loaded,
        browser: &mut Browser,
        sessions: &mut HashMap<String, String>,
        shared: &Page,
    ) -> Result<()> {
        let session = session_for(browser, sessions, shared).await?;
        let raw = browser
            .evaluate(&session, &exchange_script(&loaded.entries)?)
            .await?;
        let reply = read_reply(&raw, &loaded.entries);
        if reply.tab != loaded.tab_state {
            info!("Skinner tab in the quick access menu: {}", reply.tab);
            loaded.tab_state = reply.tab;
        }
        if reply.toggles.is_empty() {
            return Ok(());
        }
        let settings = reply
            .toggles
            .iter()
            .fold(loaded.settings.clone(), |settings, toggle| {
                info!(
                    "skin {} turned {}",
                    toggle.folder,
                    if toggle.enabled { "on" } else { "off" }
                );
                settings.with_enabled(&toggle.folder, toggle.enabled)
            });
        settings.save(&self.settings_path)
    }
}

async fn session_for(
    browser: &mut Browser,
    sessions: &mut HashMap<String, String>,
    page: &Page,
) -> Result<String> {
    if let Some(session) = sessions.get(&page.target_id) {
        return Ok(session.clone());
    }
    let session = browser.attach(&page.target_id).await?;
    sessions.insert(page.target_id.clone(), session.clone());
    Ok(session)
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
    let session = session_for(browser, sessions, page).await?;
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
