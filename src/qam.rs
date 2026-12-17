use std::hash::{DefaultHasher, Hash, Hasher};

use anyhow::Result;
use serde::Serialize;
use serde_json::Value;

use crate::translate::ClassMap;

const TAB_SCRIPT: &str = concat!(include_str!("steam_modules.js"), include_str!("qam_tab.js"));

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkinEntry {
    pub folder: String,
    pub name: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toggle {
    pub folder: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub tab: String,
    pub toggles: Vec<Toggle>,
}

fn version_of(script: &str) -> String {
    let mut hasher = DefaultHasher::new();
    script.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

pub fn exchange_script(entries: &[SkinEntry], classes: &ClassMap) -> Result<String> {
    let skins = serde_json::to_string(entries)?;
    let script = classes.translate_script(TAB_SCRIPT);
    let version = version_of(&script);
    Ok(format!(
        "window.skinnerTabVersion = \"{version}\";\n{script}\n\
         window.skinnerUi?.version === \"{version}\" \
         ? window.skinnerUi.exchange({skins}) : {{ tab: \"loading\", toggles: [] }}"
    ))
}

pub fn read_reply(reply: &Value, known: &[SkinEntry]) -> Reply {
    let tab = reply["tab"].as_str().unwrap_or("unknown").to_string();
    let toggles = reply["toggles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|toggle| {
            let folder = toggle["folder"].as_str()?;
            let enabled = toggle["enabled"].as_bool()?;
            known
                .iter()
                .any(|skin| skin.folder == folder)
                .then(|| Toggle {
                    folder: folder.to_string(),
                    enabled,
                })
        })
        .collect();
    Reply { tab, toggles }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn halo(enabled: bool) -> SkinEntry {
        SkinEntry {
            folder: "Halo".into(),
            name: "Halo".into(),
            enabled,
        }
    }

    #[test]
    fn the_script_hands_the_skins_to_the_tab() {
        let script = exchange_script(&[halo(false)], &ClassMap::default()).unwrap();
        assert!(script.contains(
            r#"window.skinnerUi.exchange([{"folder":"Halo","name":"Halo","enabled":false}])"#
        ));
    }

    #[test]
    fn the_script_names_its_version_so_a_new_one_replaces_the_old() {
        let script = exchange_script(&[], &ClassMap::default()).unwrap();
        let version = version_of(&ClassMap::default().translate_script(TAB_SCRIPT));
        assert!(script.starts_with(&format!("window.skinnerTabVersion = \"{version}\";")));
        assert!(script.contains(&format!("window.skinnerUi?.version === \"{version}\"")));
    }

    #[test]
    fn the_tab_gets_steam_class_names_from_the_table() {
        let classes =
            ClassMap::from_json(r#"{"x": ["quickaccessmenu_Title", "ldDpFgRYF7Q-"]}"#).unwrap();
        let script = exchange_script(&[], &classes).unwrap();
        assert!(script.contains(r#"Title: "ldDpFgRYF7Q-""#));
        assert!(!script.contains("steamClass("));
    }

    #[test]
    fn a_reply_carries_the_tab_state_and_the_switches() {
        let reply = json!({ "tab": "ready", "toggles": [{ "folder": "Halo", "enabled": false }] });
        assert_eq!(
            read_reply(&reply, &[halo(true)]),
            Reply {
                tab: "ready".into(),
                toggles: vec![Toggle {
                    folder: "Halo".into(),
                    enabled: false
                }],
            }
        );
    }

    #[test]
    fn switches_for_unknown_skins_or_without_a_state_are_dropped() {
        let reply = json!({ "tab": "ready", "toggles": [
            { "folder": "Gone", "enabled": false },
            { "folder": "Halo", "enabled": "no" },
            { "folder": "Halo" },
            "Halo"
        ] });
        assert!(read_reply(&reply, &[halo(true)]).toggles.is_empty());
    }

    #[test]
    fn a_reply_that_is_not_an_object_means_no_tab() {
        assert_eq!(
            read_reply(&json!("nonsense"), &[halo(true)]),
            Reply {
                tab: "unknown".into(),
                toggles: vec![]
            }
        );
    }
}
