use reqwest;
use std::path::Path;
use tokio;

#[derive(Clone, Debug)]
pub struct AlbumInfo {
    pub artist: String,
    pub album: String,
    pub year: i32,
    pub record_label: Option<String>,
    pub media: String,
    pub format: String,
    pub bitrate: String,
    pub bitrate_int: i32,
    pub sample_rate: String,
    pub genres: String,
    pub description: String,
    pub release_type: String,
}

pub struct OpsAPI {
    client: reqwest::Client,
    base_url: String,
    api_token: String,
}

impl OpsAPI {
    pub fn new(api_token: &str, base_url: &str) -> Self {
        let client = reqwest::Client::new();

        OpsAPI {
            client,
            base_url: base_url.to_string(),
            api_token: api_token.to_string(),
        }
    }

    pub async fn upload_torrent(
        &self,
        torrent_file: &Path,
        album_info: AlbumInfo,
        image_url: String,
        dry_run: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let url = format!("{}/ajax.php?action=upload", self.base_url);

        let torrent_content = tokio::fs::read(torrent_file).await?;
        let file_name = torrent_file.file_name().unwrap().to_str().unwrap();

        // ['ID' =>  1, 'Name' => 'Album'],
        // ['ID' =>  3, 'Name' => 'Soundtrack'],
        // ['ID' =>  5, 'Name' => 'EP'],
        // ['ID' =>  6, 'Name' => 'Anthology'],
        // ['ID' =>  7, 'Name' => 'Compilation'],
        // ['ID' =>  8, 'Name' => 'Sampler'],
        // ['ID' =>  9, 'Name' => 'Single'],

        let artists: Vec<&str> = album_info.artist.split(", ").collect();
        let mut form_data = vec![
            ("file_input", format!("(binary data: {})", file_name)),
            ("type", "0".to_string()),        // Music
            ("releasetype", "9".to_string()), // Single (change as needed)
            ("title", album_info.album.clone()),
            ("year", album_info.year.to_string()),
            ("media", album_info.media.clone()),
            ("format", album_info.format.clone()),
            ("bitrate", album_info.bitrate.clone()),
            ("image", image_url.clone()),
            ("album_desc", album_info.description.clone()),
            ("tags", album_info.genres.clone()),
            ("remaster", "1".to_string()),
            ("remaster_year", album_info.year.to_string()),
            ("remaster_record_label", album_info.record_label.clone().unwrap_or("".to_string())),
        ];

        // Add artists and importance
        for artist in artists {
            form_data.push(("artists[]", artist.to_string()));
            form_data.push(("importance[]", "1".to_string())); // All artists are main
        }

        let mut form = reqwest::multipart::Form::new();
        for (key, value) in &form_data {
            if *key == "file_input" {
                form = form.part(
                    *key,
                    reqwest::multipart::Part::bytes(torrent_content.clone())
                        .file_name(file_name.to_string())
                        .mime_str("application/x-bittorrent")?,
                );
            } else {
                form = form.text(*key, value.clone());
            }
        }

        if let Some(label) = album_info.record_label.clone() {
            form = form.text("record_label", label.clone());
            form_data.push(("record_label", label));
        }

        if dry_run {
            println!("Dry run: Would upload to {}", url);
            println!("Form data:");
            for (key, value) in &form_data {
                println!("  {}: {}", key, value);
            }

            Ok(())
        } else {
            let response = self
                .client
                .post(&url)
                .header("Authorization", format!("token {}", self.api_token))
                .multipart(form)
                .send()
                .await?;

            if response.status().is_success() {
                println!("Torrent uploaded successfully");
                Ok(())
            } else {
                let error_text = response.text().await?;
                println!("Failed to upload torrent: {}", error_text);
                Err(error_text.into())
            }
        }
    }

    pub async fn download_torrent(
        &self,
        torrent_id: i64,
        destination: &Path,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let url = format!(
            "{}/ajax.php?action=download&id={}",
            self.base_url, torrent_id
        );

        let response = self
            .client
            .get(&url)
            .header("Authorization", format!("token {}", self.api_token))
            .send()
            .await?;

        if response.status().is_success() {
            let content = response.bytes().await?;
            let file_name = format!("{}.torrent", torrent_id);
            let file_path = destination.join(file_name);
            tokio::fs::write(&file_path, content).await?;
            println!("Torrent file downloaded successfully to {:?}", file_path);
            Ok(())
        } else {
            let error_text = response.text().await?;
            println!("Failed to download torrent: {}", error_text);
            Err(error_text.into())
        }
    }
}
