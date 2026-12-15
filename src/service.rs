use std::collections::HashMap;
use std::time::Duration;

use anyhow::Result;
use log::{info, warn};

use crate::cdp::{Browser, Page};
use crate::inject::{PreparedStyle, VERSION_PROBE, apply_script, styles_for, version_of};
use crate::windows::Window;

const DEBUGGER: &str = "http://127.0.0.1:8080";
const POLL_INTERVAL: Duration = Duration::from_secs(1);
const RECONNECT_DELAY: Duration = Duration::from_secs(3);
const SHARED_CONTEXT: &str = "SharedJSContext";
const NAV_PATCH: &str = include_str!("nav_patch.js");

pub struct Service {
    pub styles: Vec<PreparedStyle>,
    pub nav_patch: bool,
}

impl Service {
    pub async fn run(&self) -> ! {
        loop {
            if let Err(error) = self.connected().await {
                warn!("lost Steam: {error:#}");
            }
            tokio::time::sleep(RECONNECT_DELAY).await;
        }
    }

    async fn connected(&self) -> Result<()> {
        let mut browser = Browser::connect(DEBUGGER).await?;
        info!("connected to Steam");
        let mut sessions: HashMap<String, String> = HashMap::new();
        loop {
            let pages = browser.pages().await?;
            sessions.retain(|id, _| pages.iter().any(|p| &p.target_id == id));
            for page in &pages {
                if let Err(error) = self.style_page(&mut browser, &mut sessions, page).await {
                    warn!("window {:?}: {error:#}", page.title);
                    sessions.remove(&page.target_id);
                }
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }

    async fn style_page(
        &self,
        browser: &mut Browser,
        sessions: &mut HashMap<String, String>,
        page: &Page,
    ) -> Result<()> {
        let window = Window {
            title: page.title.clone(),
            url: page.url.clone(),
        };
        let styles = styles_for(&self.styles, &window);
        let needs_nav_patch = self.nav_patch && page.title == SHARED_CONTEXT;
        if styles.is_empty() && !needs_nav_patch {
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
        if styles.is_empty() {
            return Ok(());
        }
        let version = version_of(&styles);
        if browser.evaluate(&session, VERSION_PROBE).await? == version.as_str() {
            return Ok(());
        }
        browser
            .evaluate(&session, &apply_script(&styles, &version)?)
            .await?;
        info!("styled {:?}: {} styles", page.title, styles.len());
        Ok(())
    }
}
