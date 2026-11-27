use serde::Deserialize;
use std::fs;

#[derive(Deserialize, Clone)]
pub struct FolderConfig {
    pub path: String,
    pub name: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct Config {
    pub folders: Vec<FolderConfig>,
}

pub fn load_config() -> Config {
    if let Some(mut config_path) = dirs::config_dir() {
        config_path.push("hypr-desktop");
        
        if !config_path.exists() {
            let _ = fs::create_dir_all(&config_path);
        }
        
        config_path.push("config.toml");
        
        let default_config = r#"[[folders]]
path = "~/Desktop"
name = "Desktop"

[[folders]]
path = "~/Downloads"
name = "Downloads"

[[folders]]
path = "~/Documents"
name = "Documents"

[[folders]]
path = "~/Videos"
name = "Videos"

[[folders]]
path = "~/Pictures"
name = "Pictures"

[[folders]]
path = "~/Templates"
name = "Templates"
"#;

        if !config_path.exists() {
            let _ = fs::write(&config_path, default_config);
        }

        if let Ok(content) = fs::read_to_string(&config_path) {
            if let Ok(config) = toml::from_str(&content) {
                return config;
            }
        }
    }

    Config {
        folders: vec![
            FolderConfig { path: "~/Desktop".to_string(), name: Some("Desktop".to_string()) },
        ]
    }
}
