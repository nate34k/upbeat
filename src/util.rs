use std::path::PathBuf;

use tokio::{fs, process::Command};

pub async fn check_tools_installed() -> Result<(), Box<dyn std::error::Error>> {
    let mut tools_installed = true;

    if !check_imdl_installed().await {
        println!("imdl is not installed. Use `cargo install imdl` to install it");
        tools_installed = false;
    }

    if !check_sox_installed().await {
        println!("sox is not installed. Use 'scoop install sox' to install it");
        tools_installed = false;
    }

    if !check_ffmpeg_installed().await {
        println!("ffmpeg is not installed. Use 'scoop install ffmpeg' to install it");
        tools_installed = false;
    }

    if !chec_flac_installed().await {
        println!("flac is not installed. Use 'scoop install main/flac' to install it");
        tools_installed = false;
    }

    if !tools_installed {
        return Err("Required tools not installed".into());
    }

    Ok(())
}

pub async fn check_config_dir_permissions(dir: &PathBuf, dest: &PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    if !dir.exists() {
        return Err(format!("Directory does not exist: {:?}", dir).into());
    }

    if !dir.is_dir() {
        return Err(format!("Path is not a directory: {:?}", dir).into());
    }

    // Check if the directory is writable by trying to create a file
    let test_file = dir.join("test");
    let test_file_rename = dir.join("test_rename");
    if test_file.exists() {
        return Err(format!("File already exists: {:?}", test_file).into());
    }
    fs::write(&test_file, "test").await?;
    fs::rename(&test_file, &test_file_rename).await?;
    fs::remove_file(&test_file_rename).await?;

    if !dest.exists() {
        return Err(format!("Directory does not exist: {:?}", dest).into());
    }

    if !dest.is_dir() {
        return Err(format!("Path is not a directory: {:?}", dest).into());
    }

    // Check if the directory is writable by trying to create a file
    let test_file = dest.join("test");
    let test_file_rename = dest.join("test_rename");
    if test_file.exists() {
        return Err(format!("File already exists: {:?}", test_file).into());
    }
    fs::write(&test_file, "test").await?;
    fs::rename(&test_file, &test_file_rename).await?;
    fs::remove_file(&test_file_rename).await?;

    Ok(())
}

async fn check_imdl_installed() -> bool {
    Command::new("imdl").arg("--version").output().await.is_ok()
}

async fn check_sox_installed() -> bool {
    Command::new("sox").arg("--version").output().await.is_ok()
}

async fn check_ffmpeg_installed() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .output()
        .await
        .is_ok()
}

async fn chec_flac_installed() -> bool {
    Command::new("flac").arg("--version").output().await.is_ok()
}
