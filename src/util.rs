use tokio::process::Command;

pub async fn check_tools_installed() -> Result<(), Box<dyn std::error::Error>> {
    let mut tools_installed = true;

    if !check_imdl_installed().await {
        println!("imdl is not installed");
        tools_installed = false;
    }

    if !check_sox_installed().await {
        println!("sox is not installed");
        tools_installed = false;
    }

    if !check_ffmpeg_installed().await {
        println!("ffmpeg is not installed");
        tools_installed = false;
    }

    if !tools_installed {
        return Err("Required tools not installed".into());
    }

    Ok(())
}

async fn check_imdl_installed() -> bool {
    Command::new("imdl")
        .arg("--version")
        .output()
        .await
        .is_ok()
}

async fn check_sox_installed() -> bool {
    Command::new("sox")
        .arg("--version")
        .output()
        .await
        .is_ok()
}

async fn check_ffmpeg_installed() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .output()
        .await
        .is_ok()
}