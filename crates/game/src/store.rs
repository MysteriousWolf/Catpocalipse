//! Keeps small texts between visits: files on a computer, the browser's storage on the web.

/// The game with a cat of the player's own. Saves from before the story are here too.
pub const SAVE: &str = "save";
pub const STORY: &str = "story";
pub const SETTINGS: &str = "settings";

#[cfg(not(target_arch = "wasm32"))]
mod place {
    use std::path::PathBuf;

    /// `CATPOCALYPSE_HOME` wins, then the usual folder of the system.
    fn folder() -> Option<PathBuf> {
        let var = |name| std::env::var_os(name).filter(|v| !v.is_empty());
        if let Some(own) = var("CATPOCALYPSE_HOME") {
            return Some(own.into());
        }
        let base = if cfg!(windows) {
            PathBuf::from(var("APPDATA")?)
        } else if cfg!(target_os = "macos") {
            PathBuf::from(var("HOME")?).join("Library/Application Support")
        } else {
            var("XDG_DATA_HOME")
                .map(PathBuf::from)
                .or_else(|| Some(PathBuf::from(var("HOME")?).join(".local/share")))?
        };
        Some(base.join("catpocalypse"))
    }
    fn file(name: &str) -> Option<PathBuf> {
        Some(folder()?.join(format!("{name}.json")))
    }

    pub fn read(name: &str) -> Option<String> {
        std::fs::read_to_string(file(name)?).ok()
    }
    pub fn write(name: &str, text: &str) -> Result<(), String> {
        let file = file(name).ok_or("no folder for saves")?;
        let fail = |e: std::io::Error| e.to_string();
        std::fs::create_dir_all(file.parent().ok_or("no folder for saves")?).map_err(fail)?;
        // Write next to it and swap, so that a crash halfway cannot eat the old save.
        let fresh = file.with_extension("new");
        std::fs::write(&fresh, text).map_err(fail)?;
        std::fs::rename(&fresh, &file).map_err(fail)
    }
}

#[cfg(target_arch = "wasm32")]
mod place {
    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }
    fn key(name: &str) -> String {
        format!("catpocalypse.{name}")
    }

    pub fn read(name: &str) -> Option<String> {
        storage()?.get_item(&key(name)).ok()?
    }
    pub fn write(name: &str, text: &str) -> Result<(), String> {
        let storage = storage().ok_or("the browser allows no storage")?;
        storage
            .set_item(&key(name), text)
            .map_err(|_| "the browser's storage is full".to_owned())
    }
}

pub use place::{read, write};
