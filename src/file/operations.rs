use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{album::Album, Version};

pub fn rename_to_final_path(album: &Album) -> Result<PathBuf, Box<dyn std::error::Error>> {
    // Illegal characters in Windows file names
    let illegal_chars = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    let mut album_name = album.album.clone();
    if album_name.len() > 65 {
        album_name.truncate(65);
    }
    let mut new_folder_name = format!(
        "{} - {} ({}) {{Web}} [{} - {}kHz]",
        album.artist, album_name, album.year, album.version, album.sample_rate
    );
    new_folder_name.retain(|c| !illegal_chars.contains(&c));
    let new_folder_path = album.path.parent().unwrap().join(&new_folder_name);

    // Check if any files in the album path have large file names
    // Truncate the song if the file name is too long
    for entry in album.path.read_dir()? {
        let entry = entry?;
        let path = entry.path();
        let file_name = path.file_name().unwrap().to_str().unwrap();
        if file_name.len() > 60 {
            let mut new_file_name = file_name.to_string();
            new_file_name.truncate(60);
            new_file_name.push_str(".flac");
            fs::rename(&path, path.with_file_name(new_file_name))?;
        }
    }


    match fs::rename(&album.path, &new_folder_path) {
        Ok(_) => Ok(new_folder_path),
        Err(e) => Err(e.into()),
    }
}
