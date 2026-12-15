use std::borrow::Cow;
use std::path::Path;
use std::sync::LazyLock;

use anyhow::{Context, Result, bail};
use regex::{Captures, Regex};

pub const URL_ROOT: &str = "/skinner";

static URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"url\(\s*(?:"([^"]*)"|'([^']*)'|([^)"'\s]*))\s*\)"#).unwrap());

pub fn resolve_urls<'a>(css: &'a str, skin_folder: &str) -> Cow<'a, str> {
    let base = format!("{URL_ROOT}/{}/", encode(skin_folder));
    URL.replace_all(css, |c: &Captures| {
        let path = c
            .get(1)
            .or(c.get(2))
            .or(c.get(3))
            .map_or("", |m| m.as_str());
        if is_relative(path) {
            format!(r#"url("{base}{}")"#, path.trim_start_matches("./"))
        } else {
            c[0].to_string()
        }
    })
}

pub fn link_into_steam(steam_ui: &Path, skins: &Path) -> Result<()> {
    let link = steam_ui.join(URL_ROOT.trim_start_matches('/'));
    match std::fs::symlink_metadata(&link) {
        Ok(meta) if meta.file_type().is_symlink() => {
            if std::fs::read_link(&link)? == skins {
                return Ok(());
            }
            std::fs::remove_file(&link)?;
        }
        Ok(_) => bail!("{} exists and is not a link", link.display()),
        Err(_) if !steam_ui.is_dir() => bail!("no Steam UI folder at {}", steam_ui.display()),
        Err(_) => {}
    }
    std::os::unix::fs::symlink(skins, &link)
        .with_context(|| format!("cannot create {}", link.display()))
}

fn is_relative(path: &str) -> bool {
    !path.is_empty() && !path.starts_with(['/', '#']) && !path.contains(':')
}

fn encode(segment: &str) -> String {
    segment
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_point_into_the_skin_folder() {
        assert_eq!(
            resolve_urls(r#"a { background: url("glyphs/r3.svg?v=1") }"#, "Halo"),
            r#"a { background: url("/skinner/Halo/glyphs/r3.svg?v=1") }"#
        );
        assert_eq!(
            resolve_urls("a { mask: url(icons/x.svg) }", "Halo"),
            r#"a { mask: url("/skinner/Halo/icons/x.svg") }"#
        );
        assert_eq!(
            resolve_urls("a { mask: url('./icons/x.svg') }", "My Skin"),
            r#"a { mask: url("/skinner/My%20Skin/icons/x.svg") }"#
        );
    }

    #[test]
    fn links_skins_into_steam_once_and_repairs_a_stale_link() {
        let root = tempfile::tempdir().unwrap();
        let (steam_ui, skins, old) = (
            root.path().join("steamui"),
            root.path().join("skins"),
            root.path().join("old"),
        );
        std::fs::create_dir(&steam_ui).unwrap();
        let link = steam_ui.join("skinner");

        link_into_steam(&steam_ui, &skins).unwrap();
        link_into_steam(&steam_ui, &skins).unwrap();
        assert_eq!(std::fs::read_link(&link).unwrap(), skins);

        std::fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink(&old, &link).unwrap();
        link_into_steam(&steam_ui, &skins).unwrap();
        assert_eq!(std::fs::read_link(&link).unwrap(), skins);
    }

    #[test]
    fn never_replaces_a_real_folder_or_guesses_the_steam_path() {
        let root = tempfile::tempdir().unwrap();
        let steam_ui = root.path().join("steamui");
        assert!(link_into_steam(&steam_ui, root.path()).is_err());
        std::fs::create_dir_all(steam_ui.join("skinner")).unwrap();
        assert!(link_into_steam(&steam_ui, root.path()).is_err());
        assert!(steam_ui.join("skinner").is_dir());
    }

    #[test]
    fn other_urls_are_left_alone() {
        let css = r#"a { b: url("data:image/svg+xml,<svg/>"); c: url(https://x/y.png); d: url("/abs.svg"); e: url(#g) }"#;
        assert_eq!(resolve_urls(css, "Halo"), css);
    }
}
