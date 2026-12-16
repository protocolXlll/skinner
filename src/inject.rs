use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::assets::resolve_urls;
use crate::skin::Skin;
use crate::translate::ClassMap;
use crate::windows::{Window, WindowKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PartKind {
    Style,
    Script,
}

#[derive(Debug, Serialize, Hash)]
pub struct Part {
    pub id: String,
    pub kind: PartKind,
    pub code: String,
}

#[derive(Debug)]
pub struct PreparedPart {
    window: WindowKind,
    part: Part,
}

pub fn prepare(skins: &[Skin], classes: &ClassMap) -> Result<Vec<PreparedPart>> {
    skins
        .iter()
        .flat_map(|skin| {
            skin.windows.iter().flat_map(move |(window, files)| {
                files.iter().map(move |file| (skin, *window, file))
            })
        })
        .map(|(skin, window, file)| {
            let path = skin.dir.join(file);
            let kind = kind_of(&path)?;
            let source = std::fs::read_to_string(&path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            let code = match kind {
                PartKind::Style => {
                    resolve_urls(&classes.translate(&source), &skin.folder()).into_owned()
                }
                PartKind::Script => classes.translate_script(&source),
            };
            Ok(PreparedPart {
                window,
                part: Part {
                    id: format!("{}/{file}", skin.name),
                    kind,
                    code,
                },
            })
        })
        .collect()
}

fn kind_of(path: &Path) -> Result<PartKind> {
    match path.extension().and_then(|e| e.to_str()) {
        Some("css") => Ok(PartKind::Style),
        Some("js") => Ok(PartKind::Script),
        _ => bail!("{}: only .css and .js files can be listed", path.display()),
    }
}

pub fn parts_for<'a>(prepared: &'a [PreparedPart], window: &Window) -> Vec<&'a Part> {
    prepared
        .iter()
        .filter(|p| p.window.matches(window))
        .map(|p| &p.part)
        .collect()
}

pub fn version_of(parts: &[&Part]) -> String {
    if parts.is_empty() {
        return String::new();
    }
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

pub const VERSION_PROBE: &str = "document.documentElement.dataset.skinner ?? ''";

pub fn reset_script(parts: &[&Part], version: &str) -> Result<String> {
    let styles: Vec<&&Part> = parts.iter().filter(|p| p.kind == PartKind::Style).collect();
    Ok(format!(
        "({})({}, {})",
        include_str!("reset.js").trim(),
        serde_json::to_string(&styles)?,
        serde_json::to_string(version)?
    ))
}

pub fn run_script(part: &Part) -> String {
    format!(
        "(() => {{\n  const cleanup = (() => {{\n{}\n  }})();\n  if (typeof cleanup === \"function\") (window.skinnerCleanups ??= []).push(cleanup);\n}})()",
        part.code
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use indexmap::IndexMap;
    use std::fs;

    fn halo_like(dir: &std::path::Path) -> Skin {
        fs::write(dir.join("shared.css"), ".Tab { color: red }").unwrap();
        fs::write(dir.join("qam.css"), ".qam {}").unwrap();
        fs::write(dir.join("focus.js"), r#"x.Tab = steamClass("Tab");"#).unwrap();
        let files = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
        Skin {
            name: "Halo".into(),
            dir: dir.to_path_buf(),
            windows: IndexMap::from([
                (WindowKind::Main, files(&["shared.css"])),
                (
                    WindowKind::QuickAccess,
                    files(&["shared.css", "qam.css", "focus.js"]),
                ),
            ]),
            gamescope_blur: false,
        }
    }

    fn window(title: &str) -> Window {
        Window {
            title: title.into(),
            url: String::new(),
        }
    }

    fn part(kind: PartKind, code: &str) -> Part {
        Part {
            id: "Halo/x".into(),
            kind,
            code: code.into(),
        }
    }

    #[test]
    fn window_gets_its_parts_in_order_and_only_css_is_translated() {
        let dir = tempfile::tempdir().unwrap();
        let classes = ClassMap::from_json(r#"{"u": ["Tab", "_T"]}"#).unwrap();
        let prepared = prepare(&[halo_like(dir.path())], &classes).unwrap();

        let parts = parts_for(&prepared, &window("QuickAccess_uid2"));
        let ids: Vec<&str> = parts.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["Halo/shared.css", "Halo/qam.css", "Halo/focus.js"]);
        assert_eq!(parts[0].code, "._T { color: red }");
        assert_eq!(parts[2].kind, PartKind::Script);
        assert_eq!(parts[2].code, r#"x.Tab = "_T";"#);
        assert!(parts_for(&prepared, &window("notificationtoasts_uid2")).is_empty());
    }

    #[test]
    fn unknown_file_types_and_missing_files_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        let mut skin = halo_like(dir.path());
        skin.windows[0].push("notes.txt".into());
        assert!(prepare(&[skin], &ClassMap::default()).is_err());

        let skin = halo_like(dir.path());
        fs::remove_file(dir.path().join("qam.css")).unwrap();
        assert!(prepare(&[skin], &ClassMap::default()).is_err());
    }

    #[test]
    fn version_changes_with_content_and_is_empty_for_nothing() {
        let a = part(PartKind::Style, "x");
        let b = part(PartKind::Style, "y");
        assert_eq!(version_of(&[&a]), version_of(&[&a]));
        assert_ne!(version_of(&[&a]), version_of(&[&b]));
        assert_eq!(version_of(&[]), "");
    }

    #[test]
    fn reset_script_carries_only_styles() {
        let style = part(PartKind::Style, "a::after { content: \"`\" }");
        let script = part(PartKind::Script, "secret()");
        let reset = reset_script(&[&style, &script], "v1").unwrap();
        assert!(reset.contains(r#""code":"a::after { content: \"`\" }""#));
        assert!(!reset.contains("secret()"));
        assert!(reset.ends_with(r#", "v1")"#));
    }

    #[test]
    fn run_script_keeps_the_returned_cleanup() {
        let script = run_script(&part(PartKind::Script, "return () => {}; // end"));
        assert!(script.contains("return () => {}; // end\n"));
        assert!(script.contains("window.skinnerCleanups ??= []"));
    }
}
