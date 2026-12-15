use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowKind {
    Main,
    QuickAccess,
    MainMenu,
    Toasts,
}

const MAIN_WINDOW_AGENT: &str = "useragent=Valve%20Steam%20Gamepad";

impl WindowKind {
    pub fn matches(self, window: &Window) -> bool {
        match self {
            WindowKind::Main => window.url.contains(MAIN_WINDOW_AGENT),
            WindowKind::QuickAccess => window.title.starts_with("QuickAccess"),
            WindowKind::MainMenu => window.title.starts_with("MainMenu"),
            WindowKind::Toasts => window.title.starts_with("notificationtoasts"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(title: &str, url: &str) -> Window {
        Window {
            title: title.into(),
            url: url.into(),
        }
    }

    const MAIN_URL: &str =
        "about:blank?createflags=6292738&browserType=4&useragent=Valve%20Steam%20Gamepad";

    #[test]
    fn main_window_is_found_by_url_in_any_language() {
        assert!(WindowKind::Main.matches(&window("Steam Big Picture Mode", MAIN_URL)));
        assert!(WindowKind::Main.matches(&window("Режим Big Picture", MAIN_URL)));
        assert!(!WindowKind::Main.matches(&window("QuickAccess_uid2", "about:blank?requestid=2")));
    }

    #[test]
    fn popups_are_found_by_title() {
        assert!(WindowKind::QuickAccess.matches(&window("QuickAccess_uid2", "")));
        assert!(WindowKind::MainMenu.matches(&window("MainMenu_uid2", "")));
        assert!(WindowKind::Toasts.matches(&window("notificationtoasts_uid2", "")));
        assert!(!WindowKind::MainMenu.matches(&window("QuickAccess_uid2", "")));
        assert!(!WindowKind::Toasts.matches(&window("SharedJSContext", "")));
    }

    #[test]
    fn window_names_in_skin_files_are_kebab_case() {
        let kind: WindowKind = serde_json::from_str(r#""quick-access""#).unwrap();
        assert_eq!(kind, WindowKind::QuickAccess);
        assert!(serde_json::from_str::<WindowKind>(r#""SP""#).is_err());
    }
}
