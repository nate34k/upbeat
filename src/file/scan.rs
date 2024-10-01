use std::{fs, path::{Path, PathBuf}};

pub fn scan_directory(dir: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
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