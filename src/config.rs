use config::{Config, ConfigError};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct AppConfig {
    pub directory: PathBuf,
    pub destination: PathBuf,
    pub ops_api_key: String,
    pub ops_passkey: String,
    pub red_api_key: String,
    pub red_passkey: String,
    pub imgbb_key: Option<String>,
    pub ptpimg_key: Option<String>,
    pub transcode_16bit_flac: bool,
    pub transcode_320: bool,
    pub transcode_v0: bool,
    pub dry_run: bool,
    pub skip_flac16_upload: bool,
    pub skip_flac24_upload: bool,
}

impl AppConfig {
    pub fn new() -> Result<Self, ConfigError> {
        let proj_dirs = ProjectDirs::from("io", "Pulsarr", "upbeat")
            .expect("Failed to get project directories");

        let config_dir = proj_dirs.config_dir();
        fs::create_dir_all(config_dir).expect("Failed to create config directory");

        let config_path = config_dir.join("config.toml");

        if !config_path.exists() {
            let default_config = AppConfig {
                directory: PathBuf::from("/path/to/your/album/directory"),
                destination: PathBuf::from("/path/to/destination/directory"),
                ops_api_key: "your_torrent_api_key".to_string(),
                ops_passkey: "your_torrent_passkey".to_string(),
                red_api_key: "your_torrent_api_key".to_string(),
                red_passkey: "your_torrent_passkey".to_string(),
                imgbb_key: None,
                ptpimg_key: None,
                transcode_16bit_flac: true,
                transcode_320: true,
                transcode_v0: true,
                dry_run: true,
                skip_flac16_upload: false,
                skip_flac24_upload: false,
            };

            let toml = toml::to_string_pretty(&default_config)
                .expect("Failed to serialize default config");
            fs::write(&config_path, toml).expect("Failed to write default config file");

            println!("A new configuration file has been created at:");
            println!("{}", config_path.display());
            println!("Please edit this file with your settings and run the program again.");
            std::process::exit(0);
        }

        // If the config file exists, load it
        let config = Config::builder()
            .add_source(config::File::from(config_path))
            .add_source(
                config::Environment::with_prefix("APP")
                    .separator("_")
                    .try_parsing(true),
            )
            .build()?;

        config.try_deserialize()
    }
}
