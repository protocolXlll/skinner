use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::assets::resolve_urls;
use crate::skin::Skin;
use crate::translate::ClassMap;
use crate::windows::{Window, WindowKind};

#[derive(Debug, Serialize, Hash)]
pub struct Style {
    pub id: String,
    pub css: String,
}

#[derive(Debug)]
pub struct PreparedStyle {
    window: WindowKind,
    style: Style,
}

pub fn prepare(skins: &[Skin], classes: &ClassMap) -> Result<Vec<PreparedStyle>> {
    skins
        .iter()
        .flat_map(|skin| {
            skin.windows.iter().flat_map(move |(window, files)| {
                files.iter().map(move |file| (skin, *window, file))
            })
        })
        .map(|(skin, window, file)| {
            let path = skin.dir.join(file);
            let css = std::fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            Ok(PreparedStyle {
                window,
                style: Style {
                    id: format!("{}/{file}", skin.name),
                    css: resolve_urls(&classes.translate(&css), &skin.folder()).into_owned(),
                },
            })
        })
        .collect()
}

pub fn styles_for<'a>(prepared: &'a [PreparedStyle], window: &Window) -> Vec<&'a Style> {
    prepared
        .iter()
        .filter(|p| p.window.matches(window))
        .map(|p| &p.style)
        .collect()
}

pub fn version_of(styles: &[&Style]) -> String {
    let mut hasher = DefaultHasher::new();
    styles.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

pub const VERSION_PROBE: &str = "document.documentElement.dataset.skinner ?? ''";

pub fn apply_script(styles: &[&Style], version: &str) -> Result<String> {
    Ok(format!(
        "({})({}, {})",
        include_str!("apply_styles.js").trim(),
        serde_json::to_string(styles)?,
        serde_json::to_string(version)?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use indexmap::IndexMap;
    use std::fs;

    fn halo_like(dir: &std::path::Path) -> Skin {
        fs::write(dir.join("shared.css"), ".Tab { color: red }").unwrap();
        fs::write(dir.join("qam.css"), ".qam {}").unwrap();
        let files = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        Skin {
            name: "Halo".into(),
            dir: dir.to_path_buf(),
            windows: IndexMap::from([
                (WindowKind::Main, files(&["shared.css"])),
                (WindowKind::QuickAccess, files(&["shared.css", "qam.css"])),
            ]),
        }
    }

    fn window(title: &str) -> Window {
        Window {
            title: title.into(),
            url: String::new(),
        }
    }

    #[test]
    fn window_gets_its_translated_styles_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let classes = ClassMap::from_json(r#"{"u": ["Tab", "_T"]}"#).unwrap();
        let prepared = prepare(&[halo_like(dir.path())], &classes).unwrap();

        let styles = styles_for(&prepared, &window("QuickAccess_uid2"));
        let ids: Vec<&str> = styles.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["Halo/shared.css", "Halo/qam.css"]);
        assert_eq!(styles[0].css, "._T { color: red }");
        assert!(styles_for(&prepared, &window("notificationtoasts_uid2")).is_empty());
    }

    #[test]
    fn version_changes_only_when_styles_change() {
        let a = Style {
            id: "a".into(),
            css: "x".into(),
        };
        let b = Style {
            id: "a".into(),
            css: "y".into(),
        };
        assert_eq!(version_of(&[&a]), version_of(&[&a]));
        assert_ne!(version_of(&[&a]), version_of(&[&b]));
    }

    #[test]
    fn missing_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let skin = halo_like(dir.path());
        fs::remove_file(dir.path().join("qam.css")).unwrap();
        assert!(prepare(&[skin], &ClassMap::default()).is_err());
    }

    #[test]
    fn apply_script_embeds_styles_as_json() {
        let style = Style {
            id: "Halo/a.css".into(),
            css: "a::after { content: \"`\\\\\" }".into(),
        };
        let script = apply_script(&[&style], "v1").unwrap();
        assert!(
            script.ends_with(
                r#"([{"id":"Halo/a.css","css":"a::after { content: \"`\\\\\" }"}], "v1")"#
            )
        );
    }
}
