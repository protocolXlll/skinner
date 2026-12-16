mod assets;
mod blur;
mod cdp;
mod changes;
mod class_table;
mod inject;
mod qam;
mod release;
mod service;
mod settings;
mod skin;
mod translate;
mod updates;
mod windows;

use std::path::PathBuf;

use anyhow::{Context, Result};
use tokio::sync::watch;

use crate::service::Service;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let user_home = PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?);
    let home = std::env::var_os("SKINNER_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| user_home.join(".local/share/skinner"));
    let binary = std::env::current_exe().context("cannot find the Skinner program")?;
    tokio::spawn(updates::run(home.join("skins"), binary));
    let (menu_blur, blur_wanted) = watch::channel(false);
    tokio::spawn(blur::run(blur_wanted));
    let service = Service {
        classes: class_table::load(&home.join("css_translations.json")).await?,
        skins_dir: home.join("skins"),
        settings_path: home.join("settings.json"),
        steam_ui: user_home.join(".steam/steam/steamui"),
        menu_blur,
    };
    service.run().await
}
