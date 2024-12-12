use core::fmt;
use std::{
    fmt::{Display, Formatter}, fs::{self}, path::{Path, PathBuf}, process::Command
};

use dialoguer::Select;
use musicbrainz_rs::{
    entity::{relations::RelationContent, release::Release},
    Fetch,
};
use symphonia::core::{
    formats::FormatOptions,
    io::MediaSourceStream,
    meta::{MetadataOptions, StandardTagKey},
    probe::Hint,
};

use crate::genre_mapping::map_genre_to_ops_tag;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Version {
    FLAC24,
    FLAC16,
    MP3320,
    MP3V0,
}

impl Display for Version {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            Version::FLAC24 => write!(f, "FLAC 24bit"),
            Version::FLAC16 => write!(f, "FLAC 16bit"),
            Version::MP3320 => write!(f, "MP3 320"),
            Version::MP3V0 => write!(f, "MP3 V0"),
        }
    }
}

pub struct Albums {
    pub albums: Vec<Album>,
}

impl Albums {
    pub fn new() -> Self {
        Albums { albums: Vec::new() }
    }

    pub fn add_album(&mut self, album: Album) {
        self.albums.push(album);
    }

    pub async fn scan_directory(&mut self, dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.is_dir() {
                // Check if the directory name ends with "-spectrograms"
                if let Some(dir_name) = path.file_name() {
                    if !dir_name.to_str().unwrap_or("").ends_with("-spectrograms") {
                        let album = Album::new().extract_album_info(&path).await?;
                        self.add_album(album);
                    }
                }
            }
        }

        if self.albums.is_empty() {
            return Err("No album folders found in directory".into());
        }

        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct Album {
    pub artist: String,
    pub album: String,
    pub year: i32,
    pub record_label: Option<String>,
    pub catalog_number: Option<String>,
    pub media: String,
    pub format: String,
    pub version: Version,
    pub bitrate: String,
    pub bit_depth: i32,
    pub sample_rate: String,
    pub genres: String,
    pub description: String,
    pub release_type: String,
    pub path: PathBuf,
    pub cover_image_path: Option<PathBuf>,
    pub cover_image_buf: Option<Vec<u8>>,
    pub cover_image_url: Option<String>,
    pub barcode: Option<String>,
}

impl Album {
    pub fn new() -> Self {
        Album {
            artist: "None".to_string(),
            album: "None".to_string(),
            year: 0,
            record_label: None,
            catalog_number: None,
            media: "None".to_string(),
            format: "None".to_string(),
            version: Version::FLAC24,
            bitrate: "None".to_string(),
            bit_depth: 0,
            sample_rate: "None".to_string(),
            genres: "None".to_string(),
            description: "None".to_string(),
            release_type: "None".to_string(),
            path: PathBuf::new(),
            cover_image_path: None,
            cover_image_buf: None,
            cover_image_url: None,
            barcode: None,
        }
    }

    pub async fn extract_album_info(
        self,
        album_folder: &Path,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut audio_files = Vec::new();
        for entry in fs::read_dir(album_folder)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file()
                && (path
                    .extension()
                    .map_or(false, |ext| ext == "flac"))
            {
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
        let mut catalog_number = None;
        let mut genres = String::new();
        let mut musicbrainz_id = String::new();
        let mut barcode = None;

        if let Some(metadata) = metadata.current() {
            for tag in metadata.tags() {
                match tag.std_key {
                    Some(StandardTagKey::AlbumArtist) => album_artist = tag.value.to_string(),
                    Some(StandardTagKey::Album) => album_title = tag.value.to_string(),
                    Some(StandardTagKey::Date) => {
                        year = tag
                            .value
                            .to_string()
                            .split('-')
                            .next()
                            .and_then(|y| y.parse().ok())
                    }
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
                    Some(StandardTagKey::MusicBrainzAlbumId) => {
                        musicbrainz_id = tag.value.to_string()
                    }
                    _ => {}
                }

                if tag.key == "CATALOGNUMBER" {
                    catalog_number = Some(tag.value.to_string());
                }

                if tag.key == "BARCODE" {
                    barcode = Some(tag.value.to_string());
                }
            }
        }

        // If label is [no-label], set it to None
        if let Some(label) = record_label.clone() {
            if label == "[no-label]" {
                record_label = None;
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
        let artists: Vec<String> = album_artist
            .split(" & ")
            .map(|s| s.trim().to_string())
            .collect();

        // Determine bitrate
        let bitrate_string = if format
            .default_track()
            .ok_or("No default track")?
            .codec_params
            .bits_per_sample
            .map_or(false, |b| b > 16)
        {
            "24bit Lossless"
        } else {
            "Lossless"
        };

        // Set bitrate_int to 16 or 24
        let bitrate_int = if bitrate_string == "24bit Lossless" {
            24
        } else {
            16
        };

        // Set version to FLAC24 or FLAC16
        let version = if bitrate_int == 24 {
            Version::FLAC24
        } else {
            Version::FLAC16
        };

        // Determine sample rate
        let sample_rate = format
            .default_track()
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
            "Demo",
            "Live album",
            "Split",
            "Remix",
            "Bootleg",
            "Interview",
            "Mixtape",
            "DJ Mix",
            "Concert recording",
            "Unknown",
        ];

        // Set a default value based on the number of tracks, 1-3 for singles, 4-6 for EPs, 7+ for albums
        let default_release = match audio_files.len() {
            1..=3 => 6, // Single
            4..=6 => 2, // EP
            _ => 0,     // Album
        };

        println!("Select release type for {} - {}", artists.join(", "), album_title);
        let release_type = Select::new()
            .with_prompt("Select release type")
            .default(default_release)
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
            7 => "10", // Demo
            8 => "11", // Live album
            9 => "12", // Split
            10 => "13", // Remix
            11 => "14", // Bootleg
            12 => "15", // Interview
            13 => "16", // Mixtape
            14 => "17", // DJ Mix
            15 => "18", // Concert recording
            16 => "21", // Unknown
            _ => unreachable!(),
        };

        let description = self
            .clone()
            .generate_album_description(artists.clone(), musicbrainz_id)
            .await?;
        let cover_image_path = self.get_cover_image_path(album_folder);
        let cover_image_buf = cover_image_path
            .as_ref()
            .and_then(|path| self.get_buf_from_path(Path::new(path)));

        // Check for MD5 checksums with "flac -t *.flac"
        verify_flac_files(album_folder.to_path_buf()).await;

        Ok(Album {
            artist: artists.join(", "),
            album: album_title,
            year: year.unwrap(),
            record_label,
            catalog_number,
            media: "WEB".to_string(),
            format: "FLAC".to_string(),
            version,
            bitrate: bitrate_string.to_string(),
            bit_depth: bitrate_int,
            sample_rate: sample_rate.to_string(),
            genres: genres.trim().to_string(),
            description,
            release_type: release_type.to_string(),
            path: album_folder.to_path_buf(),
            cover_image_path,
            cover_image_buf,
            cover_image_url: None,
            barcode,
        })
    }

    async fn generate_album_description(
        self,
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
                println!(
                    "Release probably needs to be added to MusicBrainz or processed with Picard."
                );
                return Err(e.into());
            }
        };

        let mut description = String::new();

        // Title
        description.push_str(&format!(
            "[size=2][b]{} - {}[/b][/size]\n",
            artists.join(" & "),
            release.title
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
                        println!("{} - {:?}", track.title, track.length);
                        // Convert milliseconds to seconds, rounding to the nearest second
                        let length = (track.length.unwrap() as f64 / 1000.0).round() as i32;
                        println!("Length: {}", length);
                        let minutes = length / 60;
                        // Always round to the nearest second
                        let seconds = (length % 60) % 60;
                        println!("{:02}:{:02}", minutes, seconds);
                        description.push_str(&format!(
                            "[b]{}.[/b] {} [i]({:02}:{:02})[/i]\n",
                            l + 1,
                            track.title,
                            minutes,
                            seconds
                        ));
                        total_length += track.length.unwrap();
                    }
                }
            }
        }

        // Total length is in milliseconds
        let total_length = (total_length as f64 / 1000.0).round() as i32;
        let total_minutes = total_length / 60;
        let total_seconds = (total_length % 60) % 60;
        description.push_str(&format!(
            "\n[b]Total length:[/b] {:02}:{:02}\n",
            total_minutes, total_seconds
        ));
        println!("Total length: {:02}:{:02}", total_minutes, total_seconds);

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
                            s if s.contains("play.qobuz.com") => Some(("Qobuz", s)),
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

    pub fn get_cover_image_path(&self, album_folder: &Path) -> Option<PathBuf> {
        let cover_image_path = album_folder.join("cover.jpg");
        if cover_image_path.exists() {
            Some(cover_image_path)
        } else {
            None
        }
    }

    fn get_buf_from_path(&self, path: &Path) -> Option<Vec<u8>> {
        let img_data = fs::read(path).ok()?;
        Some(img_data)
    }
}

async fn verify_flac_files(album_folder: PathBuf) {
    // Get vec of flacs in the album folder
    let flac_vec = fs::read_dir(album_folder)
        .expect("Failed to read album folder")
        .filter_map(|entry| {
            let entry = entry.expect("Failed to read entry");
            let path = entry.path();
            if path.is_file() && path.extension().map_or(false, |ext| ext == "flac") {
                Some(path)
            } else {
                None
            }
        })
        .collect::<Vec<PathBuf>>();

    for flac_path in flac_vec.iter() {
        // Print the path (only the top level) of the FLAC file
        println!("Verifying FLAC file: {} ", flac_path.file_name().unwrap().to_str().unwrap());

        // Execute the command to check FLAC files
        let flac_test_output = Command::new("flac")
            .arg("-t")             // Check the integrity of the files
            .arg(flac_path.clone())       // Pass the wildcard path directly
            .output()
            .expect("Failed to run flac, is it installed?");

        // Check the output status of the command
        if !flac_test_output.status.success() {
            // Print any errors from the command
            println!("{}", String::from_utf8_lossy(&flac_test_output.stderr));
            eprintln!("Failed to verify FLAC files");
            println!("Check the output above for errors.");
        } else {
            // Print the success output
            println!("{}", String::from_utf8_lossy(&flac_test_output.stdout));

            // Check for warnings regarding MD5 checksums in stderr
            let stderr_output = String::from_utf8_lossy(&flac_test_output.stderr);
            if stderr_output.contains("WARNING, cannot check MD5 signature since it was unset in the STREAMINFO") {
                println!("MD5 checksums are not set. Attempting to set them...");

                // Set MD5 checksums for the FLAC files
                let _flac_f8_output = Command::new("flac")
                    .arg("-f8")                          // Force writing MD5 checksums
                    .arg(flac_path.clone()) // Adjusted path
                    .output()
                    .expect("Failed to run flac, is it installed?");

                println!("MD5 checksums set for file: {}", flac_path.file_name().unwrap().to_str().unwrap());
                
                // Recheck the FLAC files
                let flac_test_output = Command::new("flac")
                    .arg("-t")             // Check the integrity of the files
                    .arg(flac_path.clone())       // Pass the wildcard path directly
                    .output()
                    .expect("Failed to run flac, is it installed?");

                // Check the output status of the command
                if !flac_test_output.status.success() {
                    // Print any errors from the command
                    println!("{}", String::from_utf8_lossy(&flac_test_output.stderr));
                    eprintln!("Failed to verify FLAC files with flac -t");
                    println!("Check the output above for errors.");
                } else {
                    // Print the success output
                    println!("{}", String::from_utf8_lossy(&flac_test_output.stdout));
                }
            }
        }
    }
}
