use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use log::{info, warn};

use crate::release::{self, Release};
use crate::skin::SKIN_FILE;

const SKINNER_REPO: &str = "protocolXlll/skinner";
const SKINS_REPO: &str = "protocolXlll/skinner-themes";
const BINARY_ASSET: &str = "skinner-x86_64-linux";
const RELEASE_MARK: &str = ".release";
const CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);
const ELF_MAGIC: &[u8] = b"\x7fELF";

pub async fn run(skins_dir: PathBuf, binary: PathBuf) {
    loop {
        if let Err(error) = update_skins(&skins_dir).await {
            warn!("skins not updated: {error:#}");
        }
        if let Err(error) = update_self(&binary).await {
            warn!("Skinner not updated: {error:#}");
        }
        tokio::time::sleep(CHECK_INTERVAL).await;
    }
}

async fn update_skins(skins_dir: &Path) -> Result<()> {
    let client = release::client()?;
    let release = release::latest(&client, SKINS_REPO).await?;
    if installed_release(skins_dir).as_deref() == Some(release.tag_name.as_str()) {
        return Ok(());
    }
    let archive = release::download(&client, &release.tarball_url).await?;
    let dir = skins_dir.to_path_buf();
    let tag = release.tag_name.clone();
    let names = tokio::task::spawn_blocking(move || install_skins(&archive, &dir, &tag)).await??;
    info!("skins updated to {}: {names:?}", release.tag_name);
    Ok(())
}

async fn update_self(binary: &Path) -> Result<()> {
    let client = release::client()?;
    let release: Release = release::latest(&client, SKINNER_REPO).await?;
    if !release::is_newer(&release.tag_name, env!("CARGO_PKG_VERSION")) {
        return Ok(());
    }
    let url = release
        .asset(BINARY_ASSET)
        .with_context(|| format!("release {} has no {BINARY_ASSET}", release.tag_name))?;
    let bytes = release::download(&client, url).await?;
    replace_binary(binary, &bytes)?;
    info!("Skinner updated to {}, restarting", release.tag_name);
    std::process::exit(0);
}

fn installed_release(skins_dir: &Path) -> Option<String> {
    std::fs::read_to_string(skins_dir.join(RELEASE_MARK))
        .ok()
        .map(|text| text.trim().to_string())
}

pub fn install_skins(archive: &[u8], skins_dir: &Path, tag: &str) -> Result<Vec<String>> {
    std::fs::create_dir_all(skins_dir)?;
    let incoming = skins_dir.join(".incoming");
    remove_if_present(&incoming)?;
    unpack_without_root(archive, &incoming)?;
    let names = skin_folders(&incoming)?;
    let replaced = incoming.join(".replaced");
    std::fs::create_dir_all(&replaced)?;
    for name in &names {
        swap_in(
            &incoming.join(name),
            &skins_dir.join(name),
            &replaced.join(name),
        )?;
    }
    remove_if_present(&incoming)?;
    std::fs::write(skins_dir.join(RELEASE_MARK), tag)?;
    Ok(names)
}

fn unpack_without_root(archive: &[u8], dest: &Path) -> Result<()> {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for entry in tar.entries()? {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        if !kind.is_file() && !kind.is_dir() {
            continue;
        }
        let path = entry.path()?.into_owned();
        let Some(relative) = inside_root(&path)? else {
            continue;
        };
        let target = dest.join(relative);
        if kind.is_dir() {
            std::fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut data = Vec::new();
        entry.read_to_end(&mut data)?;
        std::fs::write(&target, data)?;
    }
    Ok(())
}

fn inside_root(path: &Path) -> Result<Option<PathBuf>> {
    let mut parts = path.components();
    parts.next();
    let mut relative = PathBuf::new();
    for part in parts {
        match part {
            Component::Normal(name) => relative.push(name),
            Component::CurDir => {}
            _ => bail!("archive path {} leaves its folder", path.display()),
        }
    }
    Ok((!relative.as_os_str().is_empty()).then_some(relative))
}

fn skin_folders(dir: &Path) -> Result<Vec<String>> {
    let mut names: Vec<String> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join(SKIN_FILE).is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(names)
}

fn swap_in(new: &Path, current: &Path, old: &Path) -> Result<()> {
    if current.exists() {
        std::fs::rename(current, old)?;
    }
    std::fs::rename(new, current).with_context(|| format!("cannot place {}", current.display()))
}

fn remove_if_present(path: &Path) -> Result<()> {
    match std::fs::remove_dir_all(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

pub fn replace_binary(binary: &Path, bytes: &[u8]) -> Result<()> {
    if !bytes.starts_with(ELF_MAGIC) {
        bail!("the download is not a Linux program");
    }
    let partial = binary.with_extension("new");
    std::fs::write(&partial, bytes)
        .with_context(|| format!("cannot write {}", partial.display()))?;
    std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o755))?;
    std::fs::rename(&partial, binary)
        .with_context(|| format!("cannot replace {}", binary.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        for (path, text) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(text.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, path, text.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn installs_skin_folders_from_a_release_and_keeps_others() {
        let dir = tempfile::tempdir().unwrap();
        let skins = dir.path();
        std::fs::create_dir_all(skins.join("Halo")).unwrap();
        std::fs::write(skins.join("Halo/old.css"), "old").unwrap();
        std::fs::create_dir_all(skins.join("Mine")).unwrap();
        std::fs::write(skins.join("Mine/skin.json"), "{}").unwrap();
        let data = archive(&[
            ("repo-abc/README.md", "readme"),
            ("repo-abc/Halo/skin.json", "{}"),
            ("repo-abc/Halo/fonts/a.woff2", "font"),
        ]);

        let names = install_skins(&data, skins, "v2").unwrap();

        assert_eq!(names, vec!["Halo"]);
        assert!(skins.join("Halo/fonts/a.woff2").is_file());
        assert!(!skins.join("Halo/old.css").exists());
        assert!(skins.join("Mine/skin.json").is_file());
        assert!(!skins.join("README.md").exists());
        assert!(!skins.join(".incoming").exists());
        assert_eq!(installed_release(skins).as_deref(), Some("v2"));
    }

    #[test]
    fn refuses_paths_that_leave_the_archive() {
        assert!(inside_root(Path::new("repo/../../etc/passwd")).is_err());
        assert_eq!(inside_root(Path::new("repo/")).unwrap(), None);
        assert_eq!(
            inside_root(Path::new("repo/Halo/skin.json")).unwrap(),
            Some(PathBuf::from("Halo/skin.json"))
        );
    }

    #[test]
    fn replaces_the_binary_only_with_a_linux_program() {
        let dir = tempfile::tempdir().unwrap();
        let binary = dir.path().join("skinner");
        std::fs::write(&binary, "old").unwrap();

        assert!(replace_binary(&binary, b"<html>").is_err());
        assert_eq!(std::fs::read(&binary).unwrap(), b"old");

        replace_binary(&binary, b"\x7fELFnew").unwrap();
        assert_eq!(std::fs::read(&binary).unwrap(), b"\x7fELFnew");
        let mode = std::fs::metadata(&binary).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
    }
}
