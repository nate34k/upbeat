use clap::Parser;
use image::ImageFormat;
use image::ImageReader;
use musicbrainz_rs::entity::relations::RelationContent;
use musicbrainz_rs::entity::release;
use musicbrainz_rs::entity::release::Release;
use musicbrainz_rs::prelude::*;
use reqwest;
use serde_json::Value;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::meta::StandardTagKey;
use symphonia::core::probe::Hint;
use tokio;
use dialoguer::Select;

mod genre_mapping;
mod ops_api;

use genre_mapping::map_genre_to_ops_tag;
use ops_api::{AlbumInfo, OpsAPI};

/// Uploads to Ops
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Directory of the .torrent and album
    #[arg(short, long)]
    directory: PathBuf,

    /// OPS API key
    #[arg(short, long)]
    ops_key: String,

    /// Dry Run (Does not upload file)
    #[arg(long, default_value_t = false)]
    dry_run: bool,

    /// Destination directory for processed albums
    #[arg(long)]
    destination: PathBuf,

    /// Announce URL for the torrent
    #[arg(short, long)]
    announce_url: String,

    /// Imgur client ID
    #[arg(long)]
    imgbb_key: String,

    /// Transcode to 320 kbps MP3
    #[arg(long, default_value_t = false)]
    transcode_320: bool,

    /// Transcode to V0 MP3
    #[arg(long, default_value_t = false)]
    transcode_v0: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();

    if !check_imdl_installed() {
        return Err("imdl is not installed. Please install it and try again.".into());
    }

    let api = OpsAPI::new(&args.ops_key, "https://orpheus.network");
    let album_folders = scan_directory(&args.directory)?;

    for album_folder in album_folders {
        println!("{}", "-".repeat(80));
        println!("Processing album: {:?}", album_folder);

        // Check for spectrograms and generate if needed
        if let Err(e) = check_and_generate_spectrograms(&album_folder) {
            eprintln!("Error with spectrograms: {}. Skipping this album.", e);
            continue;
        }

        // Check folder structure
        if let Err(e) = check_folder_structure(&album_folder) {
            eprintln!("Error in folder structure: {}. Skipping this album.", e);
            continue;
        }

        // Extract album info from FLAC
        let mut album_info = match extract_album_info(&album_folder).await {
            Ok(info) => info,
            Err(e) => {
                eprintln!("Error extracting album info: {}. Skipping this album.", e);
                continue;
            }
        };

        // Upload cover image once for all versions
        let image_url = match upload_cover_to_imgbb(&album_folder, args.imgbb_key.clone(), args.dry_run).await {
            Ok(url) => url,
            Err(e) => {
                eprintln!("Error uploading cover image: {}. Skipping this album.", e);
                continue;
            }
        };

        let mut versions_to_process = vec![];
        // Find the first FLAC file in the album folder
        let first_flac_file = fs::read_dir(album_folder.clone())?
            .filter_map(Result::ok)
            .find(|entry| {
                entry.path().extension()
                    .map_or(false, |ext| ext.to_str().unwrap_or("") == "flac")
            })
            .ok_or("No FLAC files found in the album folder")?;
        let flac_bit_depth = get_flac_bit_depth(&first_flac_file.path())?;

        if flac_bit_depth == 24 {
            versions_to_process.push(("FLAC24", album_folder.clone()));

            // Transcode to 16-bit FLAC
            let flac16_folder = transcode_album(&album_folder, "FLAC").await?;

            versions_to_process.push(("FLAC", flac16_folder));
        } else {
            versions_to_process.push(("FLAC", album_folder.clone()));
        }

        // Transcode if requested
        if args.transcode_320 {
            match transcode_album(&album_folder, "320").await {
                Ok(folder) => versions_to_process.push(("320", folder)),
                Err(e) => eprintln!("Error transcoding to 320: {}. Skipping this version.", e),
            }
        }
        if args.transcode_v0 {
            match transcode_album(&album_folder, "V0").await {
                Ok(folder) => versions_to_process.push(("V0", folder)),
                Err(e) => eprintln!("Error transcoding to V0: {}. Skipping this version.", e),
            }
        }

        for (version, folder) in versions_to_process {
            match version {
                "FLAC24" => {
                    album_info.format = "FLAC".to_string();
                    album_info.bit_depth = 24;
                    album_info.bitrate = "24bit Lossless".to_string();

                }
                "FLAC" => {
                    album_info.format = "FLAC".to_string();
                    album_info.bit_depth = 16;
                    album_info.bitrate = "Lossless".to_string();
                }
                "320" => {
                    album_info.format = "MP3".to_string();
                    album_info.bit_depth = 16;
                    album_info.bitrate = "320".to_string();

                }
                "V0" => {
                    album_info.format = "MP3".to_string();
                    album_info.bit_depth = 16;
                    album_info.bitrate = "V0 (VBR)".to_string();
                }
                _ => {}
            }

            println!("Processing {} version", version);

            // Rename album folder
            let new_folder_name = format!(
                "{} - {} ({}) {{Web}} [{} {}-{}]",
                album_info.artist, album_info.album, album_info.year, version, album_info.bit_depth, album_info.sample_rate
            ).replace("FLAC24", "FLAC");
            let new_folder_path = folder.parent().unwrap().join(&new_folder_name);
            if let Err(e) = fs::rename(&folder, &new_folder_path) {
                eprintln!("Error renaming album folder: {}. Skipping this version.", e);
                continue;
            }

            // Create or verify torrent file
            let torrent_file = match create_or_verify_torrent(&new_folder_path, &args.directory, &args.announce_url).await {
                Ok(file) => file,
                Err(e) => {
                    eprintln!("Error with torrent file: {}. Skipping this version.", e);
                    continue;
                }
            };

            // Upload torrent
            if let Err(e) = api.upload_torrent(&torrent_file, album_info.clone(), image_url.clone(), args.dry_run).await {
                eprintln!("Error uploading torrent: {}. Skipping this version.", e);
                continue;
            }

            println!("Successfully processed {} version", version);

            // Move files if not a dry run
            if !args.dry_run {
                if let Err(e) = move_processed_files(&new_folder_path, &torrent_file, &args.destination).await {
                    eprintln!("Error moving processed files: {}", e);
                }
            } else {
                println!("Dry run: Would move files to destination");
            }
        }
    }

    Ok(())
}

async fn create_or_verify_torrent(album_folder: &Path, output_dir: &Path, announce_url: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let album_name = album_folder.file_name().unwrap().to_str().unwrap();
    let torrent_name = format!("{}.torrent", album_name);
    let torrent_path = output_dir.join(&torrent_name);

    if torrent_path.exists() {
        verify_torrent_file(album_folder, album_name).await?;
        println!("Verified existing torrent file.");
    } else {
        create_torrent(album_folder, output_dir, announce_url.to_string()).await?;
        println!("Created new torrent file.");
    }

    Ok(torrent_path)
}

async fn move_processed_files(album_folder: &Path, torrent_file: &Path, destination: &Path) -> Result<(), Box<dyn std::error::Error>> {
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

fn scan_directory(dir: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut album_folders = Vec::new();

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            // Check if the directory name ends with "-spectrograms"
            if let Some(dir_name) = path.file_name() {
                if !dir_name.to_str().unwrap_or("").ends_with("-spectrograms") {
                    album_folders.push(path);
                }
            }
        }
    }

    if album_folders.is_empty() {
        Err("No album folders found in directory".into())
    } else {
        Ok(album_folders)
    }
}

async fn extract_album_info(album_folder: &Path) -> Result<AlbumInfo, Box<dyn std::error::Error>> {
    let mut audio_files = Vec::new();
    for entry in fs::read_dir(album_folder)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && (path.extension().map_or(false, |ext| ext == "flac" || ext == "mp3")) {
            audio_files.push(path);
        }
    }

    if audio_files.is_empty() {
        return Err("No FLAC or MP3 files found in album folder".into());
    }

    let src = std::fs::File::open(&audio_files[0])?;
    let mss = MediaSourceStream::new(Box::new(src), Default::default());

    let hint = Hint::new();
    let format_opts: FormatOptions = Default::default();
    let metadata_opts: MetadataOptions = Default::default();

    let probed =
        symphonia::default::get_probe().format(&hint, mss, &format_opts, &metadata_opts)?;
    let mut format = probed.format;
    let metadata = format.metadata();

    let mut album_artist = String::new();
    let mut album_title = String::new();
    let mut year = None;
    let mut record_label = None;
    let mut genres = String::new();
    let mut musicbrainz_id = String::new();

    if let Some(metadata) = metadata.current() {
        for tag in metadata.tags() {
            match tag.std_key {
                Some(StandardTagKey::AlbumArtist) => album_artist = tag.value.to_string(),
                Some(StandardTagKey::Album) => album_title = tag.value.to_string(),
                Some(StandardTagKey::Date) => year = tag.value.to_string().split('-').next().and_then(|y| y.parse().ok()),
                Some(StandardTagKey::Label) => record_label = Some(tag.value.to_string()),
                Some(StandardTagKey::Genre) => match &tag.value {
                    symphonia::core::meta::Value::String(genre_str) => {
                        let mapped_genres = map_genre_to_ops_tag(genre_str);
                        if !mapped_genres.is_empty() {
                            if !genres.is_empty() {
                                genres.push_str(", ");
                            }
                            genres.push_str(&mapped_genres);
                        }
                    }
                    _ => {}
                },
                Some(StandardTagKey::MusicBrainzAlbumId) => musicbrainz_id = tag.value.to_string(),
                _ => {}
            }
        }
    }

    if musicbrainz_id.is_empty() {
        return Err(
            "No MusicBrainz ID found in metadata. Perhaps you need to process it with Picard"
                .into(),
        );
    }

    if album_artist.is_empty() || album_title.is_empty() || year.is_none() {
        return Err("Missing essential metadata (album artist, album title, or year)".into());
    }

    // Handle multiple artists
    let artists: Vec<String> = album_artist.split(" & ").map(|s| s.trim().to_string()).collect();

    // Determine bitrate
    let bitrate_string = if format.default_track().ok_or("No default track")?.codec_params.bits_per_sample.map_or(false, |b| b > 16) {
        "24bit Lossless"
    } else {
        "Lossless"
    };

    // Set bitrate_int to 16 or 24
    let bitrate_int = if bitrate_string == "24bit Lossless" { 24 } else { 16 };

    // Determine sample rate
    let sample_rate = format.default_track()
        .ok_or("No default track")?
        .codec_params
        .sample_rate
        .map(|s| {
            let khz = s as f32 / 1000.0;
            if (khz - khz.round()).abs() < 0.05 {
                format!("{:.0}", khz)
            } else {
                format!("{:.1}", khz).trim_end_matches(".0").to_string()
            }
        })
        .unwrap_or_else(|| "Unknown".to_string());

    // Ask for release type (Album, EP, Single, etc.)
    let release_type_choices = vec![
        "Album",
        "Soundtrack",
        "EP",
        "Anthology",
        "Compilation",
        "Sampler",
        "Single",
    ];

    let release_type = Select::new()
        .with_prompt("Select release type")
        .items(&release_type_choices)
        .interact()?;

    let release_type = match release_type {
        0 => "1", // Album
        1 => "3", // Soundtrack
        2 => "5", // EP
        3 => "6", // Anthology
        4 => "7", // Compilation
        5 => "8", // Sampler
        6 => "9", // Single
        _ => unreachable!(),
    };

    Ok(AlbumInfo {
        artist: artists.join(", "),
        album: album_title,
        year: year.unwrap(),
        record_label,
        media: "WEB".to_string(),
        format: "FLAC".to_string(),
        bitrate: bitrate_string.to_string(),
        bit_depth: bitrate_int,
        sample_rate: sample_rate.to_string(),
        genres: genres.trim().to_string(),
        description: generate_album_description(artists, musicbrainz_id).await?,
        release_type: release_type.to_string(),
    })
}

async fn generate_album_description(
    artists: Vec<String>,
    musicbrainz_id: String,
) -> Result<String, Box<dyn std::error::Error>> {
    let release: Release = match Release::fetch()
        .with_url_relations()
        .with_genres()
        .with_recordings()
        .with_artists()
        .id(&musicbrainz_id)
        .execute()
        .await
    {
        Ok(release) => release,
        Err(e) => {
            eprintln!("Failed to fetch release from MusicBrainz: {}", e);
            println!("Release probably needs to be added to MusicBrainz or processed with Picard.");
            return Err(e.into());
        }
    };

    let mut description = String::new();

    // Title
    description.push_str(&format!(
        "[size=2][b]{} - {}[/b][/size]\n",
        artists.join(" & "), release.title
    ));

    // Year
    if let Some(date) = release.clone().date {
        // Convert date to full month name, day, year
        let date = date.format("%B %e, %Y").to_string();
        description.push_str(&format!("{}\n\n", date));
    }

    // Tracklist
    description.push_str("[size=2][b]Tracklist[/b][/size]\n");
    let mut total_length = 0;
    for (_, medium) in release.media.iter().enumerate() {
        for (_, media) in medium.iter().enumerate() {
            for (_, tracks) in media.tracks.iter().enumerate() {
                for (l, track) in tracks.iter().enumerate() {
                    let length = track.length.unwrap_or(0) / 1000; // Convert to seconds
                    let minutes = length / 60;
                    let seconds = length % 60;
                    description.push_str(&format!(
                        "[b]{}.[/b] {} [i]({:02}:{:02})[/i]\n",
                        l + 1,
                        track.title,
                        minutes,
                        seconds
                    ));
                    total_length += length;
                }
            }
        }
    }

    // Total length
    let total_minutes = total_length / 60;
    let total_seconds = total_length % 60;
    description.push_str(&format!(
        "\n[b]Total length:[/b] {:02}:{:02}\n",
        total_minutes, total_seconds
    ));

    // External links
    description.push_str("\nMore information: ");
    let mut links = vec![format!(
        "[url=https://musicbrainz.org/release/{}]Musicbrainz[/url]",
        musicbrainz_id
    )];

    if let Some(relations) = release.relations {
        let mut seen_links = std::collections::HashSet::new();
        
        for relation in relations {
            match relation.content {
                RelationContent::Url(url) => {
                    let link = match url.resource {
                        s if s.contains("deezer.com") => Some(("Deezer", s)),
                        s if s.contains("music.apple.com") => Some(("Apple Music", s)),
                        s if s.contains("tidal.com") => Some(("Tidal", s)),
                        s if s.contains("spotify.com") => Some(("Spotify", s)),
                        s if s.contains("youtube.com") => Some(("YouTube", s)),
                        s if s.contains("bandcamp.com") => Some(("Bandcamp", s)),
                        s if s.contains("discogs.com") => Some(("Discogs", s)),
                        _ => None,
                    };
    
                    if let Some((name, url)) = link {
                        // Check if we've already seen this link
                        if !seen_links.contains(&name) {
                            links.push(format!("[url={}]{}[/url]", url, name));
                            seen_links.insert(name);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    description.push_str(&links.join(" | "));

    Ok(description)
}

use thiserror::Error;

#[derive(Error, Debug)]
enum ImgurError {
    #[error("Failed to upload image: {0}")]
    UploadFailed(String),
    #[error("Unexpected response format")]
    UnexpectedResponse,
}

async fn upload_cover_to_imgbb(
    album_folder: &Path,
    imgbb_api_key: String,
    dry_run: bool,
) -> Result<String, Box<dyn std::error::Error>> {
    if dry_run {
        return Ok("https://i.ibb.co/w04Prt6/c1f64245afb2.jpg".to_string());
    }

    let cover_path = album_folder.join("cover.jpg");
    let img_data = tokio::fs::read(&cover_path).await?;
    let img = ImageReader::new(Cursor::new(img_data))
        .with_guessed_format()?
        .decode()?;

    let mut buf = Vec::new();
    img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Jpeg)?;

    let client = reqwest::Client::new();
    let form = reqwest::multipart::Form::new()
        .part(
            "image",
            reqwest::multipart::Part::bytes(buf)
                .file_name("cover.jpg")
                .mime_str("image/jpeg")?,
        );

    let response = client
        .post(&format!("https://api.imgbb.com/1/upload?key={}", imgbb_api_key))
        .multipart(form)
        .send()
        .await?
        .json::<Value>()
        .await?;

    if let Some(true) = response.get("success").and_then(|s| s.as_bool()) {
        if let Some(data) = response.get("data") {
            if let Some(url) = data.get("url").and_then(|u| u.as_str()) {
                println!("Uploaded cover image to Imgbb: {}", url);
                return Ok(url.to_string());
            }
        }
    }

    if let Some(error) = response
        .get("data")
        .and_then(|d| d.get("error"))
        .and_then(|e| e.as_str())
    {
        Err(Box::new(ImgurError::UploadFailed(error.to_string())))
    } else {
        Err(Box::new(ImgurError::UnexpectedResponse))
    }
}

fn check_imdl_installed() -> bool {
    Command::new("imdl")
        .arg("--version")
        .output()
        .is_ok()
}

async fn check_if_torrent_file_exists(album_folder: &Path, album_name: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let torrent_name = format!("{}.torrent", album_name);
    // Pop one level up to check if the torrent file exists
    let torrent_path = album_folder.parent().unwrap().join(&torrent_name);

    println!("Checking if torrent file exists: {:?}", torrent_path);

    Ok(torrent_path.exists())
}

async fn verify_torrent_file(album_folder: &Path, album_name: &str) -> Result<(), Box<dyn std::error::Error>> {
    let torrent_name = format!("{}.torrent", album_name);
    // Pop one level up
    let torrent_path = album_folder.parent().unwrap().join(&torrent_name);

    let output = Command::new("imdl")
        .arg("torrent")
        .arg("verify")
        .arg(torrent_path)
        .output()?;

    if !output.status.success() {
        return Err(format!("Failed to verify torrent: {}", String::from_utf8_lossy(&output.stderr)).into());
    }

    Ok(())
}

use std::thread;

async fn create_torrent(album_path: &Path, output_dir: &Path, announce_url: String) -> Result<PathBuf, Box<dyn std::error::Error>> {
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
            eprintln!("Failed to create torrent on attempt {}: {}", attempt, error_message);

            if attempt < 3 {
                println!("Retrying in 5 seconds...");
                thread::sleep(Duration::from_secs(5));
            }
        }
    }

    Err("Failed to create torrent after 3 attempts".into())
}

fn check_and_generate_spectrograms(album_folder: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let album_name = album_folder.file_name().unwrap().to_str().unwrap();
    let spectrograms_dir = album_folder.parent().unwrap().join(format!("{}-spectrograms", album_name));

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
                if path.is_file() && matches!(path.extension()?.to_str()?, "wav" | "mp3" | "flac" | "ogg" | "m4a") {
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
            let output_file = spectrograms_dir.join(file.file_stem().unwrap()).with_extension("png");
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

async fn transcode_album(album_folder: &Path, format: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let album_name = album_folder.file_name().unwrap().to_str().unwrap();
    let output_folder = album_folder.parent().unwrap().join(format!("{} - {}", album_name, format));

    if output_folder.exists() {
        println!("Transcoded {} folder already exists: {:?}", format, output_folder);
        return Ok(output_folder);
    }

    println!("Creating transcoded {} folder: {:?}", format, output_folder);
    fs::create_dir(&output_folder)?;

    let mut flac_16bit_folder = None;

    for entry in fs::read_dir(album_folder)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_file() && path.extension().map_or(false, |ext| ext == "flac") {
            let bit_depth = get_flac_bit_depth(&path)?;

            if bit_depth == 24 && format == "FLAC" {
                // Create 16-bit FLAC
                let output_file = output_folder.join(path.file_name().unwrap());
                let status = Command::new("sox")
                    .arg(&path)
                    .arg("-G")
                    .arg("-b")
                    .arg("16")
                    .arg(&output_file)
                    .arg("rate")
                    .arg("-v")
                    .arg("-L")
                    .arg("44100")
                    .arg("dither")
                    .status()?;

                if !status.success() {
                    return Err(format!("Failed to convert 24-bit FLAC to 16-bit: {:?}", path).into());
                }

                flac_16bit_folder = Some(output_folder.clone());
            } else if format != "FLAC" {
                // For MP3 transcoding, use 16-bit FLAC as source if available
                let source_file = if let Some(ref flac_16bit) = flac_16bit_folder {
                    flac_16bit.join(path.file_name().unwrap())
                } else {
                    path.clone()
                };

                let output_file = output_folder.join(path.file_name().unwrap()).with_extension("mp3");

                let ffmpeg_args = match format {
                    "320" => vec!["-b:a", "320k"],
                    "V0" => vec!["-q:a", "0"],
                    _ => return Err("Invalid format specified".into()),
                };

                let mut attempts = 0;
                let max_attempts = 3;

                while attempts < max_attempts {
                    attempts += 1;

                    let status = Command::new("ffmpeg")
                        .arg("-loglevel")
                        .arg("quiet")
                        .arg("-i")
                        .arg(&source_file)
                        .arg("-codec:a")
                        .arg("libmp3lame")
                        .args(&ffmpeg_args)
                        .arg("-map_metadata")
                        .arg("0")
                        .arg("-id3v2_version")
                        .arg("3")
                        .arg("-y")
                        .arg(&output_file)
                        .status()?;

                    if status.success() {
                        break;
                    } else {
                        if attempts == max_attempts {
                            return Err(format!("Failed to transcode {:?} after {} attempts", path, max_attempts).into());
                        } else {
                            println!("Transcoding attempt {} failed for {:?}. Retrying...", attempts, path);
                            thread::sleep(Duration::from_secs(2));
                        }
                    }
                }
            }
        } else if path.is_file() {
            // Copy non-FLAC files (e.g., cover art, info files) to the new folder
            let dest_path = output_folder.join(path.file_name().unwrap());
            fs::copy(&path, &dest_path)?;
        }
    }

    println!("Transcoding to {} completed in {:?}", format, output_folder);
    Ok(output_folder)
}

fn get_flac_bit_depth(file_path: &Path) -> Result<u32, Box<dyn std::error::Error>> {
    let src = std::fs::File::open(file_path)?;
    let mss = MediaSourceStream::new(Box::new(src), Default::default());

    let hint = Hint::new();
    let format_opts: FormatOptions = Default::default();
    let metadata_opts: MetadataOptions = Default::default();

    let probed = symphonia::default::get_probe().format(&hint, mss, &format_opts, &metadata_opts)?;
    let format = probed.format;

    if let Some(track) = format.tracks().get(0) {
        if let Some(bits_per_sample) = track.codec_params.bits_per_sample {
            Ok(bits_per_sample)
        } else {
            Err("Could not determine bit depth".into())
        }
    } else {
        Err("No audio track found".into())
    }
}