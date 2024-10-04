use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{album::Album, Version};

pub fn rename_to_final_path(album: &Album) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let new_folder_name = format!(
        "{} - {} ({}) {{Web}} [{} - {}kHz]",
        album.artist, album.album, album.year, album.version, album.sample_rate
    );
    let new_folder_path = album.path.parent().unwrap().join(&new_folder_name);

    match fs::rename(&album.path, &new_folder_path) {
        Ok(_) => Ok(new_folder_path),
        Err(e) => Err(e.into()),
    }
}
