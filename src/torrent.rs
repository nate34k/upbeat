use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::config::AppConfig;

pub enum Source {
    OPS,
    RED,
    Both,
}

#[derive(Debug)]
struct AnnounceInfo {
    url: String,
    source: &'static str,
}

pub struct Torrent {
    album_path: PathBuf,
    source: Source,
    config: AppConfig,
}

impl Torrent {
    pub fn new(album_path: PathBuf, source: Source, config: AppConfig) -> Self {
        Self {
            album_path,
            source,
            config,
        }
    }

    fn get_announce_urls(&self) -> Vec<AnnounceInfo> {
        let ops_url = format!("https://home.opsfet.ch/{}/announce", self.config.ops_passkey);
        let red_url = format!("https://flacsfor.me/{}/announce", self.config.red_passkey);

        match self.source {
            Source::OPS => vec![AnnounceInfo {
                url: ops_url,
                source: "OPS",
            }],
            Source::RED => vec![AnnounceInfo {
                url: red_url,
                source: "RED",
            }],
            Source::Both => vec![
                AnnounceInfo {
                    url: ops_url,
                    source: "OPS",
                },
                AnnounceInfo {
                    url: red_url,
                    source: "RED",
                },
            ],
        }
    }

    pub fn create(&self) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
        let album_name = self.album_path.file_name().unwrap().to_str().unwrap();
        let mut created_torrents = Vec::new();

        for announce_info in self.get_announce_urls() {
            let torrent_name = format!("{}_{}.torrent", album_name, announce_info.source.to_uppercase());
            let torrent_path = self.album_path.parent().unwrap().join(&torrent_name);

            if torrent_path.exists() {
                println!("Removing existing torrent file for {}", announce_info.source);
                fs::remove_file(&torrent_path)?;
            }

            let output = Command::new("imdl")
                .arg("torrent")
                .arg("create")
                .arg("--source")
                .arg(announce_info.source)
                .arg("--private")
                .arg("--announce")
                .arg(&announce_info.url)
                .arg("--output")
                .arg(&torrent_path)
                .arg(&self.album_path)
                .output()?;

            if output.status.success() {
                println!("Successfully created torrent file for {}", announce_info.source);
                created_torrents.push(torrent_path);
            } else {
                let error_message = String::from_utf8_lossy(&output.stderr);
                eprintln!(
                    "Failed to create torrent file for {}: {}",
                    announce_info.source, error_message
                );
                return Err(error_message.into());
            }
        }

        Ok(created_torrents)
    }

    pub async fn verify(&self, torrent_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let output = Command::new("imdl")
            .arg("torrent")
            .arg("verify")
            .arg(torrent_path)
            .output()?;

        if !output.status.success() {
            return Err(format!(
                "Failed to verify torrent: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }

        Ok(())
    }

    pub async fn create_or_verify(&self) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
        let album_name = self.album_path.file_name().unwrap().to_str().unwrap();
        let mut verified_torrents = Vec::new();

        for announce_info in self.get_announce_urls() {
            let torrent_name = format!("{}_{}.torrent", album_name, announce_info.source.to_lowercase());
            let torrent_path = self.album_path.parent().unwrap().join(&torrent_name);

            if torrent_path.exists() {
                self.verify(&torrent_path).await?;
                println!("Verified existing torrent file for {}.\n", announce_info.source);
                verified_torrents.push(torrent_path);
            }
        }

        if verified_torrents.is_empty() {
            return self.create();
        }

        Ok(verified_torrents)
    }
}