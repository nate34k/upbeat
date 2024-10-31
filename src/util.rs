use tokio::process::Command;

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
