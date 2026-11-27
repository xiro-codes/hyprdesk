use std::path::{Path, PathBuf};

pub fn expand_path(path_str: &str) -> PathBuf {
    if path_str.starts_with("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(&path_str[2..]);
        }
    }
    PathBuf::from(path_str)
}

pub fn get_unique_path(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let mut count = 0;
    loop {
        let name = if count == 0 {
            format!("{}{}", base, ext)
        } else {
            format!("{} ({}){}", base, count, ext)
        };
        let p = dir.join(&name);
        if !p.exists() {
            return p;
        }
        count += 1;
    }
}
