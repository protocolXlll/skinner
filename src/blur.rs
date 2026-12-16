//! gamescope blurs what lies under Steam's own window, frame by frame, while the blur mode is on. Over a game that is
//! the game; a page cannot blur it, and a page's blur cannot follow the menus' native slide.

use std::collections::HashMap;
use std::process::Command;
use std::time::Duration;

use anyhow::{Result, bail};
use log::warn;
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::cdp::Browser;
use crate::service::DEBUGGER;
use crate::windows::{Window, WindowKind};

const MENUS: [WindowKind; 2] = [WindowKind::QuickAccess, WindowKind::MainMenu];
const BINDING: &str = "skinnerMenuShown";
const LISTENER: &str = r#"(() => {
  const report = () => window.skinnerMenuShown(document.visibilityState);
  if (!window.skinnerMenuListener) {
    window.skinnerMenuListener = true;
    document.addEventListener("visibilitychange", report);
  }
  report();
})()"#;
const RETRY_DELAY: Duration = Duration::from_secs(3);
// Blur only where the windows above are more than 5% opaque: under the menus, not the clear rest of Steam's window.
const BLUR_UNDER_OVERLAYS: &str = "1";
const BLUR_OFF: &str = "0";

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Shown { session: String, shown: bool },
    Reloaded { session: String },
    Detached,
    Other,
}

pub async fn run(mut wanted: watch::Receiver<bool>) {
    let mut blur = Blur::default();
    loop {
        if let Err(error) = follow(&mut wanted, &mut blur).await
            && *wanted.borrow()
        {
            warn!("menu blur: {error:#}");
        }
        blur.set(false);
        tokio::time::sleep(RETRY_DELAY).await;
    }
}

async fn follow(wanted: &mut watch::Receiver<bool>, blur: &mut Blur) -> Result<()> {
    let mut browser = Browser::connect(DEBUGGER).await?;
    let mut shown: HashMap<String, bool> = HashMap::new();
    for page in browser.pages().await? {
        let window = Window {
            title: page.title,
            url: page.url,
        };
        if !MENUS.iter().any(|kind| kind.matches(&window)) {
            continue;
        }
        let session = browser.attach(&page.target_id).await?;
        browser.send(&session, "Runtime.enable", json!({})).await?;
        browser
            .send(&session, "Runtime.addBinding", json!({ "name": BINDING }))
            .await?;
        browser.evaluate(&session, LISTENER).await?;
        shown.insert(session, false);
    }
    if shown.len() < MENUS.len() {
        bail!("Steam's menu windows are not open yet");
    }
    loop {
        blur.set(*wanted.borrow() && shown.values().any(|s| *s));
        tokio::select! {
            event = browser.next_event() => match parse(&event?) {
                Event::Shown { session, shown: now } => {
                    if let Some(state) = shown.get_mut(&session) {
                        *state = now;
                    }
                }
                Event::Reloaded { session } => {
                    if shown.contains_key(&session) {
                        browser.evaluate(&session, LISTENER).await?;
                    }
                }
                Event::Detached => bail!("a menu window closed"),
                Event::Other => {}
            },
            changed = wanted.changed() => changed?,
        }
    }
}

fn parse(event: &Value) -> Event {
    let session = || event["sessionId"].as_str().unwrap_or_default().to_owned();
    let params = &event["params"];
    match event["method"].as_str() {
        Some("Runtime.bindingCalled") if params["name"] == BINDING => Event::Shown {
            session: session(),
            shown: params["payload"] == "visible",
        },
        Some("Runtime.executionContextCreated")
            if params["context"]["auxData"]["isDefault"] == true =>
        {
            Event::Reloaded { session: session() }
        }
        Some("Target.detachedFromTarget") => Event::Detached,
        _ => Event::Other,
    }
}

#[derive(Default)]
struct Blur {
    on: Option<bool>,
}

impl Blur {
    fn set(&mut self, on: bool) {
        if self.on == Some(on) {
            return;
        }
        self.on = Some(on);
        let mode = if on { BLUR_UNDER_OVERLAYS } else { BLUR_OFF };
        let display = std::env::var_os("DISPLAY").unwrap_or_else(|| ":0".into());
        let result = Command::new("xprop")
            .env("DISPLAY", display)
            .args([
                "-root",
                "-f",
                "GAMESCOPE_BLUR_MODE",
                "32c",
                "-set",
                "GAMESCOPE_BLUR_MODE",
                mode,
            ])
            .status();
        match result {
            Ok(status) if status.success() => {}
            Ok(status) => warn!("gamescope blur not set: xprop {status}"),
            Err(error) => warn!("gamescope blur not set: cannot run xprop: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_menu_visibility_from_the_binding() {
        let event = json!({"method": "Runtime.bindingCalled", "sessionId": "S1",
            "params": {"name": BINDING, "payload": "visible"}});
        assert_eq!(
            parse(&event),
            Event::Shown {
                session: "S1".into(),
                shown: true
            }
        );
        let hidden = json!({"method": "Runtime.bindingCalled", "sessionId": "S1",
            "params": {"name": BINDING, "payload": "hidden"}});
        assert_eq!(
            parse(&hidden),
            Event::Shown {
                session: "S1".into(),
                shown: false
            }
        );
    }

    #[test]
    fn ignores_other_bindings_and_side_contexts() {
        let other = json!({"method": "Runtime.bindingCalled", "params": {"name": "x", "payload": "visible"}});
        assert_eq!(parse(&other), Event::Other);
        let isolated = json!({"method": "Runtime.executionContextCreated", "sessionId": "S1",
            "params": {"context": {"auxData": {"isDefault": false}}}});
        assert_eq!(parse(&isolated), Event::Other);
    }

    #[test]
    fn a_new_page_and_a_closed_window_are_noticed() {
        let page = json!({"method": "Runtime.executionContextCreated", "sessionId": "S2",
            "params": {"context": {"auxData": {"isDefault": true}}}});
        assert_eq!(
            parse(&page),
            Event::Reloaded {
                session: "S2".into()
            }
        );
        assert_eq!(
            parse(&json!({"method": "Target.detachedFromTarget"})),
            Event::Detached
        );
    }
}
