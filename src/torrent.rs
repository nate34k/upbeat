use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

use crate::config::AppConfig;

fn create_torrent(
    album_path: &Path,
    output_dir: &Path,
    config: &AppConfig,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let album_name = album_path.file_name().unwrap().to_str().unwrap();
    let torrent_name = format!("{}.torrent", album_name);
    let torrent_path = output_dir.join(&torrent_name);

    for attempt in 1..=3 {
        println!("Attempt {} to create torrent file", attempt);

        // Check if the torrent file already exists
        if torrent_path.exists() {
            println!("Torrent file already exists. Removing it before creating a new one.");
            fs::remove_file(&torrent_path)?;
        }

        let announce_url = match config.torrent_host.as_str() {
            "OPS" => format!("https://home.opsfet.ch/{}/announce", config.torrent_passkey),
            "RED" => format!("https://redacted.ch/{}/announce", config.torrent_passkey),
            _ => return Err("Invalid site specified")?,
        };

        let output = Command::new("imdl")
            .arg("torrent")
            .arg("create")
            .arg("--source")
            .arg("OPS")
            .arg("--private")
            .arg("--announce")
            .arg(&announce_url)
            .arg("--output")
            .arg(&torrent_path)
            .arg(album_path)
            .output()?;

        if output.status.success() {
            println!("Successfully created torrent file on attempt {}", attempt);
            return Ok(torrent_path);
        } else {
            let error_message = String::from_utf8_lossy(&output.stderr);
            eprintln!(
                "Failed to create torrent on attempt {}: {}",
                attempt, error_message
            );

            if attempt < 3 {
                println!("Retrying in 5 seconds...");
                thread::sleep(Duration::from_secs(5));
            }
        }
    }

    Err("Failed to create torrent after 3 attempts".into())
}

async fn verify_torrent_file(
    album_folder: &Path,
    album_name: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let torrent_name = format!("{}.torrent", album_name);
    // Pop one level up
    let torrent_path = album_folder.parent().unwrap().join(&torrent_name);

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

pub async fn create_or_verify_torrent(
    album_folder: &Path,
    output_dir: &Path,
    config: &AppConfig,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let album_name = album_folder.file_name().unwrap().to_str().unwrap();
    let torrent_name = format!("{}.torrent", album_name);
    let torrent_path = output_dir.join(&torrent_name);

    if torrent_path.exists() {
        verify_torrent_file(album_folder, album_name).await?;
        println!("Verified existing torrent file.");
    } else {
        create_torrent(album_folder, output_dir, &config)?;
        println!("Created new torrent file.");
    }

    Ok(torrent_path)
}
