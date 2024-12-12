use std::path::PathBuf;

use reqwest::multipart;
use serde::Deserialize;
use thiserror::Error;

// PTPImg doesnt use an "API" per se, but we still have an API key for the form submit.

#[derive(Error, Debug)]
enum _PTPImgError {
    #[error("Failed to upload image: {0}")]
    UploadFailed(String),
    #[error("Unexpected response format")]
    UnexpectedResponse,
}

#[derive(Deserialize)]
struct UploadResponse {
    code: String,
    ext: String,
}

pub struct PTPImgAPI {
    client: reqwest::Client,
    _base_url: String,
    api_key: String,
}

impl PTPImgAPI {
    pub fn new(api_key: &str) -> Self {
        PTPImgAPI {
            client: reqwest::Client::new(),
            _base_url: "https://ptpimg.me".to_string(),
            api_key: api_key.to_string(),
        }
    }

    pub async fn upload_file(&self, file_path: &PathBuf) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        // Read file
        let file_bytes = std::fs::read(file_path.clone())?;
        
        // Guess mime type
        let mime_type = mime_guess::from_path(file_path.clone()).first_or_octet_stream();

        let file_name = file_path.file_name().unwrap().to_string_lossy().to_string();
        
        // Prepare multipart form
        let form = multipart::Form::new()
            .text("api_key", self.api_key.clone())
            .part("file-upload[]", 
                multipart::Part::bytes(file_bytes)
                    .file_name(file_name)
                    .mime_str(&mime_type.clone().to_string())?
            );

        // Send request
        let response = self.client
            .post("https://ptpimg.me/upload.php")
            .header("referer", "https://ptpimg.me/index.php")
            .multipart(form)
            .send()
            .await?
            .json::<Vec<UploadResponse>>()
            .await?;

        // Transform response to URLs
        let urls = response.into_iter()
            .map(|r| format!("https://ptpimg.me/{}.{}", r.code, r.ext))
            .collect();

        Ok(urls)
    }

    pub async fn upload_urls(&self, urls: Vec<String>) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        // Prepare the payload by joining the URLs with newlines
        let url = urls.join("\n");

        let form = multipart::Form::new()
            .text("api_key", self.api_key.clone())
            .text("link-upload", url.to_string());

        let response = self.client
            .post("https://ptpimg.me/upload.php")
            .header("referer", "https://ptpimg.me/index.php")
            .multipart(form)
            .send()
            .await?
            .json::<Vec<UploadResponse>>()
            .await?;
    
        // Transform response to URLs
        let urls = response.into_iter()
            .map(|r| format!("https://ptpimg.me/{}.{}", r.code, r.ext))
            .collect();

        Ok(urls)
    }
}