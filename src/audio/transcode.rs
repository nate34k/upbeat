use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use symphonia::core::{
    formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
};
use tokio::process::Command;

use crate::Version;

pub async fn transcode_album(
    album_folder: &Path,
    version: &Version,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let album_name = album_folder.file_name().unwrap().to_str().unwrap();

    let version_string = format!("{}", version);
    println!("Version string: {}", version_string);

    let output_folder = match version {
        &Version::FLAC16 => album_folder.parent().unwrap().join(
            format!("{}", album_name)
                .replace("FLAC 24bit", "FLAC 16bit")
                .replace("FLAC 16bit", "FLAC 16bit") // No change needed
                .replace("96kHz", "44.1kHz")
                .replace("48kHz", "44.1kHz"),
        ),
        &Version::MP3320 => album_folder.parent().unwrap().join(
            format!("{}", album_name)
                .replace("FLAC 24bit", "MP3 320")
                .replace("FLAC 16bit", "MP3 320")
                .replace("96kHz", "44.1kHz")
                .replace("48kHz", "44.1kHz"),
        ),
        &Version::MP3V0 => album_folder.parent().unwrap().join(
            format!("{}", album_name)
                .replace("FLAC 24bit", "MP3 V0")
                .replace("FLAC 16bit", "MP3 V0")
                .replace("96kHz", "44.1kHz")
                .replace("48kHz", "44.1kHz"),
        ),
        _ => unreachable!(),
    };

    if output_folder.exists() {
        println!(
            "Transcoded {} folder already exists: {:?}",
            version, output_folder
        );
        return Ok(output_folder);
    }

    println!(
        "Creating transcode: {}. Output folder: {}",
        version, output_folder.file_name().unwrap().to_string_lossy()
    );
    fs::create_dir(&output_folder)?;

    println!("Transcoding to {}...", version);
    for entry in fs::read_dir(album_folder)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_file() && path.extension().map_or(false, |ext| ext == "flac") {
            let bit_depth = get_flac_bit_depth(&path)?;

            if bit_depth == 24 && version == &Version::FLAC16 {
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
                    .status()
                    .await?;

                if !status.success() {
                    return Err(
                        format!("Failed to convert 24-bit FLAC to 16-bit: {:?}", path).into(),
                    );
                }
            } else if version != &Version::FLAC16 {
                let source_file = album_folder.join(
                    path.file_name()
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .replace("24bit", "16bit")
                        .replace("48kHz", "44.1kHz"),
                );

                let output_file = output_folder
                    .join(path.file_name().unwrap())
                    .with_extension("mp3");

                let ffmpeg_args = match version {
                    Version::MP3320 => vec!["-b:a", "320k"],
                    Version::MP3V0 => vec!["-q:a", "0"],
                    _ => return Err("Invalid format specified".into()),
                };

                let mut attempts = 0;
                let max_attempts = 3;

                while attempts < max_attempts {
                    attempts += 1;

                    let status = match Command::new("ffmpeg")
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
                        .status()
                        .await
                    {
                        Ok(status) => status,
                        Err(e) => {
                            println!("Failed to transcode {:?}: {}", path, e);
                            continue;
                        }
                    };

                    if status.success() {
                        break;
                    } else {
                        if attempts == max_attempts {
                            return Err(format!(
                                "Failed to transcode {:?} after {} attempts",
                                path, max_attempts
                            )
                            .into());
                        } else {
                            println!(
                                "Transcoding attempt {} failed for {:?}. Retrying...",
                                attempts, path
                            );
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

    println!(
        "Transcoding to {} completed successfully. Output folder: {}\n",
        version, output_folder.file_name().unwrap().to_string_lossy()
    );
    Ok(output_folder)
}

pub fn get_flac_bit_depth(file_path: &Path) -> Result<u32, Box<dyn std::error::Error>> {
    let src = std::fs::File::open(file_path)?;
    let mss = MediaSourceStream::new(Box::new(src), Default::default());

    let hint = Hint::new();
    let format_opts: FormatOptions = Default::default();
    let metadata_opts: MetadataOptions = Default::default();

    let probed =
        symphonia::default::get_probe().format(&hint, mss, &format_opts, &metadata_opts)?;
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
