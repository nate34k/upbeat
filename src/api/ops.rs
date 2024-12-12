use crate::album::Album;
use reqwest;
use std::path::Path;
use tokio;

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
        album_info: Album,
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
            ("type", "0".to_string()), // Music
            ("releasetype", album_info.release_type),
            ("title", album_info.album.clone()),
            ("year", album_info.year.to_string()),
            ("media", album_info.media.clone()),
            ("format", album_info.format.clone()),
            ("bitrate", album_info.bitrate.clone()),
            (
                "image",
                album_info.cover_image_url.clone().unwrap_or("".to_string()),
            ),
            ("album_desc", album_info.description.clone()),
            ("tags", album_info.genres.clone()),
            ("remaster", "1".to_string()),
            ("remaster_year", album_info.year.to_string()),
        ];

        // Add catalog number or barcode for web release if no catalog number is present
        if album_info.catalog_number.is_some() {
            form_data.push(("remaster_catalogue_number", album_info.catalog_number.clone().unwrap()));
        } else if album_info.barcode.is_some() {
            form_data.push(("remaster_catalogue_number", album_info.barcode.clone().unwrap()));
        }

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
            if label != "[no label]" {
                form = form.text("record_label", label.clone());
                form = form.text("remaster_record_label", label.clone());
                form_data.push(("record_label", label.clone()));
                form_data.push(("remaster_record_label", label.clone()));
            }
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

            let status = response.status();
            
            let json = response.json::<serde_json::Value>().await?;
            
            if status.is_success() {

                let group_id = json["response"]["groupId"].as_i64().unwrap_or(0).to_string();
                let torrent_id = json["response"]["torrentId"].as_i64().unwrap_or(0).to_string();

                let url = format!("https://orpheus.network/torrents.php?id={group_id}&torrentid={torrent_id}#{torrent_id}");

                println!("Torrent uploaded successfully: {}\n", url);
                Ok(())
            } else {
                let error_text = json;
                println!("Failed to upload torrent: {}", error_text);
                Err(error_text.to_string().into())
            }

        }
    }

    pub async fn get_transcode_candidates(&self) -> Result<(), Box<dyn std::error::Error>> {
        let url = format!("{}/torrents.php?userid=32574&type=seeding", self.base_url);

        let response = self.client.get(&url).send().await?;

        if response.status().is_success() {
            let body = response.text().await?;
            println!("{}", body);
            Ok(())
        } else {
            let error_text = response.text().await?;
            println!("Failed to get transcode candidates: {}", error_text);
            Err(error_text.into())
        }
    }
}
