//! gamescope blurs what lies under Steam's own window, frame by frame, while the blur mode is on. Over a game that is
//! the game; a page cannot blur it, and a page's blur cannot follow the menus' native slide.

use std::collections::HashMap;
use std::ffi::OsString;
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use log::warn;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader, Lines};
use tokio::process::{Child, ChildStdout};
use tokio::sync::watch;

use crate::cdp::Browser;
use crate::service::DEBUGGER;
use crate::windows::{Window, WindowKind};

const BINDING: &str = "skinnerOverlayShown";
const SHOWN: &str = "visible";
// Both scripts report changes through the binding and return the state now: an event sent while the script still runs
// comes before its answer and is lost (Browser::call).
const MENU_LISTENER: &str = r#"(() => {
  if (!window.skinnerOverlayListener) {
    window.skinnerOverlayListener = true;
    document.addEventListener("visibilitychange", () => window.skinnerOverlayShown(document.visibilityState));
  }
  return document.visibilityState;
})()"#;
// Steam's main window stays visible over a game, clear and empty, so its dialogs are watched instead: Steam adds the
// dialog's box when it opens and takes it out when it closes.
const DIALOG_LISTENER: &str = r#"(() => {
  const dialogs = document.getElementsByClassName("ModalOverlayContent active");
  const state = () => (dialogs.length > 0 ? "visible" : "hidden");
  if (!window.skinnerOverlayListener) {
    window.skinnerOverlayListener = true;
    let last = state();
    new MutationObserver(() => {
      if (state() === last) return;
      last = state();
      window.skinnerOverlayShown(last);
    }).observe(document, { childList: true, subtree: true, attributes: true, attributeFilter: ["class"] });
  }
  return state();
})()"#;
/// The windows with something to show over a game, and the script that reports when they do.
const OVERLAYS: [(WindowKind, &str); 3] = [
    (WindowKind::QuickAccess, MENU_LISTENER),
    (WindowKind::MainMenu, MENU_LISTENER),
    (WindowKind::Main, DIALOG_LISTENER),
];
const ATOM: &str = "GAMESCOPE_BLUR_MODE";
const RETRY_DELAY: Duration = Duration::from_secs(3);
// Blur only where the windows above are more than 5% opaque: under the menus and dialogs, not the clear rest of Steam's
// window.
const BLUR_UNDER_OVERLAYS: &str = "1";
const BLUR_OFF: &str = "0";

struct Overlay {
    listener: &'static str,
    shown: bool,
}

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
    let mut overlays: HashMap<String, Overlay> = HashMap::new();
    for page in browser.pages().await? {
        let window = Window {
            title: page.title,
            url: page.url,
        };
        let Some((_, listener)) = OVERLAYS.iter().find(|(kind, _)| kind.matches(&window)) else {
            continue;
        };
        let session = browser.attach(&page.target_id).await?;
        browser.send(&session, "Runtime.enable", json!({})).await?;
        browser
            .send(&session, "Runtime.addBinding", json!({ "name": BINDING }))
            .await?;
        let shown = browser.evaluate(&session, listener).await? == SHOWN;
        overlays.insert(session, Overlay { listener, shown });
    }
    if overlays.len() < OVERLAYS.len() {
        bail!("Steam's windows are not open yet");
    }
    let (_spy, mut modes) = spy()?;
    loop {
        blur.set(*wanted.borrow() && overlays.values().any(|o| o.shown));
        tokio::select! {
            event = browser.next_event() => match parse(&event?) {
                Event::Shown { session, shown } => {
                    if let Some(overlay) = overlays.get_mut(&session) {
                        overlay.shown = shown;
                    }
                }
                Event::Reloaded { session } => {
                    if let Some(overlay) = overlays.get_mut(&session) {
                        overlay.shown = browser.evaluate(&session, overlay.listener).await? == SHOWN;
                    }
                }
                Event::Detached => bail!("a Steam window closed"),
                Event::Other => {}
            },
            line = modes.next_line() => match line? {
                Some(line) => blur.seen(&line),
                None => bail!("xprop stopped following the blur mode"),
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
            shown: params["payload"] == SHOWN,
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

/// Prints the blur mode now and after every change, whoever makes it.
fn spy() -> Result<(Child, Lines<BufReader<ChildStdout>>)> {
    let mut child = tokio::process::Command::new("xprop")
        .env("DISPLAY", display())
        .args(["-root", "-spy", ATOM])
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .context("cannot run xprop")?;
    let stdout = child.stdout.take().context("xprop has no output")?;
    Ok((child, BufReader::new(stdout).lines()))
}

fn display() -> OsString {
    std::env::var_os("DISPLAY").unwrap_or_else(|| ":0".into())
}

#[derive(Default)]
struct Blur {
    on: Option<bool>,
}

impl Blur {
    /// Steam writes the mode too and turns the blur off under an open menu: forget it was on, so it is set again.
    fn seen(&mut self, line: &str) {
        if line.rsplit("= ").next() == Some(BLUR_OFF) {
            self.on = Some(false);
        }
    }

    fn set(&mut self, on: bool) {
        if self.on == Some(on) {
            return;
        }
        self.on = Some(on);
        let mode = if on { BLUR_UNDER_OVERLAYS } else { BLUR_OFF };
        let result = Command::new("xprop")
            .env("DISPLAY", display())
            .args(["-root", "-f", ATOM, "32c", "-set", ATOM, mode])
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
    fn reads_overlay_visibility_from_the_binding() {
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
    fn a_blur_turned_off_by_steam_is_set_again() {
        let mut blur = Blur { on: Some(true) };
        blur.seen("GAMESCOPE_BLUR_MODE(CARDINAL) = 1");
        assert_eq!(blur.on, Some(true));
        blur.seen("GAMESCOPE_BLUR_MODE(CARDINAL) = 0");
        assert_eq!(blur.on, Some(false));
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
