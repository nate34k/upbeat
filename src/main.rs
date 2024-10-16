use crate::album::*;
use crate::api::imgbb::*;
use crate::api::ops::*;
use crate::audio::transcode::*;
use crate::config::AppConfig;
use crate::torrent::create_or_verify_torrent;
use album::Albums;
use api::ops;
use clap::arg;
use clap::command;
use clap::Parser;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use tokio;

mod album;
mod api;
mod audio;
mod config;
mod file;
mod genre_mapping;
mod torrent;
mod util;

// TODO: Add clap arg for forcing a dry run

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Name of the person to greet
    #[arg(long, default_value_t = false)]
    dry_run: bool,

    /// Number of times to greet
    #[arg(long, default_value_t = false)]
    fill_missing: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = AppConfig::new()?;
    let args = Args::parse();

    // Check if tools are installed
    util::check_tools_installed().await?;

    let ops_api = OpsAPI::new(&config.torrent_api_key, "https://orpheus.network");
    let imgbb_api = ImgbbAPI::new(&config.imgbb_key);

    if args.fill_missing {
        ops_api.get_transcode_candidates().await?;
        return Ok(());   
    }

    let mut albums: Albums = Albums::new();
    albums.scan_directory(&config.directory).await?;

    for mut album in albums.albums {
        println!("{}", "-".repeat(80));
        println!("Processing album: {:?}", album.path);

        // Rename the album folder
        match file::operations::rename_to_final_path(&album) {
            Ok(new_path) => {
                println!("Renamed album folder to: {:?}", new_path);
                album.path = new_path;
            }
            Err(e) => {
                eprintln!("Error renaming folder: {}. Skipping this album.", e);
                continue;
            }
        }

        // Check for spectrograms and generate if needed
        if let Err(e) = check_and_generate_spectrograms(&album.path) {
            eprintln!("Error with spectrograms: {}. Skipping this album.", e);
            continue;
        }

        // Check folder structure
        if let Err(e) = check_folder_structure(&album.path) {
            eprintln!("Error in folder structure: {}. Skipping this album.", e);
            continue;
        }

        if !config.dry_run {
            // Upload cover image once for all versions
            album.cover_image_url = match imgbb_api
                .upload(&album.cover_image_buf.clone().unwrap())
                .await
            {
                Ok(url) => Some(url),
                Err(e) => {
                    eprintln!("Error uploading cover image: {}. Skipping this album.", e);
                    continue;
                }
            };
        }

        let mut versions_to_process: Vec<(album::Version, PathBuf)> = vec![];
        // Find the first FLAC file in the album folder
        let first_flac_file = fs::read_dir(&album.path)?
            .filter_map(Result::ok)
            .find(|entry| {
                entry
                    .path()
                    .extension()
                    .map_or(false, |ext| ext.to_str().unwrap_or("") == "flac")
            })
            .ok_or("No FLAC files found in the album folder")?;
        let flac_bit_depth = get_flac_bit_depth(&first_flac_file.path())?;

        if flac_bit_depth == 24 {
            versions_to_process.push((Version::FLAC24, album.path.clone()));

            // Transcode to 16-bit FLAC
            let flac16_folder = transcode_album(&album.path, &Version::FLAC16).await?;

            versions_to_process.push((Version::FLAC16, flac16_folder));
        } else {
            versions_to_process.push((Version::FLAC16, album.path.clone()));
        }

        // Transcode if requested
        if config.transcode_320 {
            match transcode_album(&album.path, &Version::MP3320).await {
                Ok(folder) => versions_to_process.push((Version::MP3320, folder)),
                Err(e) => eprintln!("Error transcoding to 320: {}. Skipping this version.", e),
            }
        }
        if config.transcode_v0 {
            match transcode_album(&album.path, &Version::MP3V0).await {
                Ok(folder) => versions_to_process.push((Version::MP3V0, folder)),
                Err(e) => eprintln!("Error transcoding to V0: {}. Skipping this version.", e),
            }
        }

        for (version, folder) in versions_to_process {
            match version {
                Version::FLAC24 => {
                    album.format = "FLAC".to_string();
                    album.bit_depth = 24;
                    album.bitrate = "24bit Lossless".to_string();
                }
                Version::FLAC16 => {
                    album.format = "FLAC".to_string();
                    album.bit_depth = 16;
                    album.bitrate = "Lossless".to_string();
                }
                Version::MP3320 => {
                    album.format = "MP3".to_string();
                    album.bit_depth = 16;
                    album.bitrate = "320".to_string();
                }
                Version::MP3V0 => {
                    album.format = "MP3".to_string();
                    album.bit_depth = 16;
                    album.bitrate = "V0 (VBR)".to_string();
                }
            }

            println!("Processing {} version", version);
            println!("Folder: {}", folder.display());

            // Create or verify torrent file
            let torrent_file =
                match create_or_verify_torrent(&folder, &config.directory, &config).await {
                    Ok(file) => file,
                    Err(e) => {
                        eprintln!("Error with torrent file: {}. Skipping this version.", e);
                        continue;
                    }
                };

            if config.skip_flac_upload && (version == Version::FLAC24 || version == Version::FLAC16)
            {
                println!("Skipping flac upload");
                continue;
            }
            // Upload torrent
            if let Err(e) = ops_api
                .upload_torrent(&torrent_file, album.clone(), config.dry_run)
                .await
            {
                eprintln!("Error uploading torrent: {}. Skipping this version.", e);
                continue;
            }

            println!("Successfully processed {} version", version);

            // Move files if not a dry run
            if !config.dry_run {
                if let Err(e) =
                    move_processed_files(&folder, &torrent_file, &config.destination).await
                {
                    eprintln!("Error moving processed files: {}", e);
                }
            } else {
                println!("Dry run: Would move files to destination");
            }
        }
    }

    Ok(())
}

async fn move_processed_files(
    album_folder: &Path,
    torrent_file: &Path,
    destination: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let dest_album_path = destination.join(album_folder.file_name().unwrap());
    let dest_torrent_path = destination.join(torrent_file.file_name().unwrap());

    move_file_with_retry(album_folder, &dest_album_path, 5, Duration::from_secs(1)).await?;
    move_file_with_retry(torrent_file, &dest_torrent_path, 5, Duration::from_secs(1)).await?;

    println!("Moved album to: {:?}", dest_album_path);
    println!("Moved torrent to: {:?}", dest_torrent_path);

    Ok(())
}

fn check_folder_structure(album_folder: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let entries: Vec<_> = fs::read_dir(album_folder)?.collect::<Result<_, _>>()?;

    let cover_file = find_cover_file(&entries)?;
    let flac_files = find_flac_files(&entries);
    let unexpected_files: Vec<_> = find_unexpected_files(&entries, &cover_file, &flac_files);

    if flac_files.is_empty() {
        return Err("No FLAC files found in the album folder".into());
    }

    if !unexpected_files.is_empty() {
        let unexpected_files_str = unexpected_files.join(", ");
        return Err(format!("Unexpected files found: {}", unexpected_files_str).into());
    }

    Ok(())
}

fn find_cover_file(entries: &[fs::DirEntry]) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let cover_files: Vec<_> = entries
        .iter()
        .filter(|entry| {
            let path = entry.path();
            let is_file = path.is_file();
            let is_cover_name = path.file_stem().map_or(false, |name| name == "cover");
            let is_image_ext = path.extension().map_or(false, |ext| {
                let ext = ext.to_str().unwrap_or("").to_lowercase();
                ext == "jpg" || ext == "jpeg" || ext == "png"
            });
            is_file && is_cover_name && is_image_ext
        })
        .map(|entry| entry.path())
        .collect();

    match cover_files.len() {
        0 => Err("No cover image found".into()),
        1 => Ok(cover_files[0].clone()),
        _ => Err("Multiple cover images found".into()),
    }
}

fn find_flac_files(entries: &[fs::DirEntry]) -> Vec<PathBuf> {
    entries
        .iter()
        .filter(|entry| {
            entry.path().is_file() && entry.path().extension().map_or(false, |ext| ext == "flac")
        })
        .map(|entry| entry.path())
        .collect()
}

fn find_unexpected_files(
    entries: &[fs::DirEntry],
    cover_file: &Path,
    flac_files: &[PathBuf],
) -> Vec<String> {
    entries
        .iter()
        .filter_map(|entry| {
            let path = entry.path();
            if path != *cover_file && !flac_files.contains(&path) {
                Some(path.file_name().unwrap().to_string_lossy().into_owned())
            } else {
                None
            }
        })
        .collect()
}

async fn move_file_with_retry(
    src: &Path,
    dst: &Path,
    max_retries: u32,
    delay: Duration,
) -> std::io::Result<()> {
    for attempt in 1..=max_retries {
        match fs::rename(src, dst) {
            Ok(_) => {
                println!("Moved file to destination: {:?}", dst);
                return Ok(());
            }
            Err(e) if attempt < max_retries => {
                eprintln!(
                    "Error moving file (attempt {}): {}. Retrying...",
                    attempt, e
                );
                tokio::time::sleep(delay).await;
            }
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::Other,
        "Failed to move file after maximum retries",
    ))
}

fn check_and_generate_spectrograms(album_folder: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let album_name = album_folder.file_name().unwrap().to_str().unwrap();
    let spectrograms_dir = album_folder
        .parent()
        .unwrap()
        .join(format!("{}-spectrograms", album_name));

    let mut spectrograms_generated = false;

    if !spectrograms_dir.exists() {
        println!("Spectrograms directory not found. Generating spectrograms...");

        // Create spectrograms directory
        fs::create_dir(&spectrograms_dir)?;

        // Find all audio files in the album folder
        let audio_files: Vec<_> = fs::read_dir(album_folder)?
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let path = entry.path();
                if path.is_file()
                    && matches!(
                        path.extension()?.to_str()?,
                        "wav" | "mp3" | "flac" | "ogg" | "m4a"
                    )
                {
                    Some(path)
                } else {
                    None
                }
            })
            .collect();

        if audio_files.is_empty() {
            return Err("No audio files found in the album folder".into());
        }

        // Generate spectrograms for each audio file
        for file in audio_files {
            let output_file = spectrograms_dir
                .join(file.file_stem().unwrap())
                .with_extension("png");
            let status = Command::new("sox")
                .arg(&file)
                .arg("-n")
                .arg("spectrogram")
                .arg("-o")
                .arg(&output_file)
                .status()?;

            if !status.success() {
                return Err(format!("Failed to generate spectrogram for {:?}", file).into());
            }
        }

        println!("Spectrograms generated in {:?}", spectrograms_dir);
        spectrograms_generated = true;
    } else {
        println!("Spectrograms directory found: {:?}", spectrograms_dir);
    }

    loop {
        if spectrograms_generated {
            println!("New spectrograms have been generated.");
        }
        println!("Please check the spectrograms before proceeding with the upload.");
        println!("Press Enter to confirm you've checked the spectrograms and continue, or 's' to skip this album.");

        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;

        match input.trim() {
            "" => {
                println!("Confirmed. Proceeding with the upload.");
                break;
            }
            "s" | "S" => {
                println!("Skipping this album.");
                return Err("Album skipped by user".into());
            }
            _ => {
                println!("Invalid input. Please try again.");
            }
        }
    }

    Ok(())
}
