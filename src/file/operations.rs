use std::{fs, path::Path};

use crate::{album::Album, Version};

pub fn rename_to_final_path(album: Album, version: &Version, folder: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let new_folder_name = format!(
        "{} - {} ({}) {{Web}} [{} - {}KHz]",
        album.artist, album.album, album.year, version, album.sample_rate
    );
    let new_folder_path = folder.parent().unwrap().join(&new_folder_name);

    match fs::rename(folder, &new_folder_path) {
        Ok(_) => Ok(new_folder_name),
        Err(e) => Err(e.into()),
    }
}