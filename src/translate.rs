use std::collections::HashMap;
use std::sync::LazyLock;

use anyhow::{Context, Result};
use indexmap::IndexMap;
use regex::{Captures, Regex};

static CLASS_SELECTOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\.([_a-zA-Z]+[_a-zA-Z0-9-]*)").unwrap());
static CLASS_ATTRIBUTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\[class([*^|~])="([_a-zA-Z0-9-]*)"\]"#).unwrap());
static SCRIPT_CLASS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\bsteamClass\(\s*["']([_a-zA-Z0-9-]+)["']\s*\)"#).unwrap());

#[derive(Debug, Default)]
pub struct ClassMap {
    current: HashMap<String, String>,
}

impl ClassMap {
    pub fn from_json(text: &str) -> Result<Self> {
        let history: IndexMap<String, Vec<String>> =
            serde_json::from_str(text).context("class table is not valid JSON")?;
        let current = history
            .into_values()
            .filter_map(|mut names| {
                let newest = names.pop()?;
                Some(names.into_iter().map(move |old| (old, newest.clone())))
            })
            .flatten()
            .collect();
        Ok(Self { current })
    }

    pub fn len(&self) -> usize {
        self.current.len()
    }

    pub fn translate(&self, css: &str) -> String {
        let selectors =
            CLASS_SELECTOR.replace_all(css, |c: &Captures| match self.current.get(&c[1]) {
                Some(newest) => format!(".{newest}"),
                None => c[0].to_string(),
            });
        CLASS_ATTRIBUTE
            .replace_all(&selectors, |c: &Captures| match self.current.get(&c[2]) {
                Some(newest) => format!(r#"[class{}="{newest}"]"#, &c[1]),
                None => c[0].to_string(),
            })
            .into_owned()
    }

    pub fn translate_script(&self, js: &str) -> String {
        SCRIPT_CLASS
            .replace_all(js, |c: &Captures| {
                format!(
                    "{:?}",
                    self.current.get(&c[1]).map_or(&c[1], String::as_str)
                )
            })
            .into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = r#"{
        "uid1": ["quickaccessmenu_Tab", "quickaccessmenu_Tab_3xyz", "_NEW1"],
        "uid2": ["Tab", "_OLD2", "_NEW2"]
    }"#;

    fn map() -> ClassMap {
        ClassMap::from_json(TABLE).unwrap()
    }

    #[test]
    fn every_old_name_points_to_the_newest_one() {
        let map = map();
        assert_eq!(map.len(), 4);
        assert_eq!(map.translate(".quickaccessmenu_Tab_3xyz{}"), "._NEW1{}");
        assert_eq!(map.translate("._OLD2{}"), "._NEW2{}");
    }

    #[test]
    fn translates_class_selectors_and_keeps_the_rest() {
        let css = ".quickaccessmenu_Tab:hover > .Tab, .unknown { color: red }";
        assert_eq!(
            map().translate(css),
            "._NEW1:hover > ._NEW2, .unknown { color: red }"
        );
    }

    #[test]
    fn translates_class_attribute_selectors() {
        let css = r#"[class*="quickaccessmenu_Tab"], [class^="Tab"], [class*='Tab']"#;
        assert_eq!(
            map().translate(css),
            r#"[class*="_NEW1"], [class^="_NEW2"], [class*='Tab']"#
        );
    }

    #[test]
    fn later_entries_win_when_names_collide() {
        let table = r#"{"a": ["Shared", "_A"], "b": ["Shared", "_B"]}"#;
        let map = ClassMap::from_json(table).unwrap();
        assert_eq!(map.translate(".Shared"), "._B");
    }

    #[test]
    fn scripts_translate_only_steam_class_calls() {
        let js =
            r#"x.Tab; q(steamClass("Tab"), steamClass('quickaccessmenu_Tab'), steamClass("Mine"))"#;
        assert_eq!(
            map().translate_script(js),
            r#"x.Tab; q("_NEW2", "_NEW1", "Mine")"#
        );
    }

    #[test]
    fn rejects_broken_tables() {
        assert!(ClassMap::from_json("not json").is_err());
    }
}
