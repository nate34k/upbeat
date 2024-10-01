use thiserror::Error;

#[derive(Error, Debug)]
enum ImgbbError {
    #[error("Failed to upload image: {0}")]
    UploadFailed(String),
    #[error("Unexpected response format")]
    UnexpectedResponse,
}

pub struct ImgbbAPI {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
}

impl ImgbbAPI {
    pub fn new(api_key: &str) -> Self {
        let client = reqwest::Client::new();

        ImgbbAPI {
            client,
            base_url: "https://api.imgbb.com/1".to_string(),
            api_key: api_key.to_string(),
        }
    }

    pub async fn upload(&self, image: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
        let form = reqwest::multipart::Form::new()
            .part(
                "image",
                reqwest::multipart::Part::bytes(image.to_vec())
                    .file_name("cover.jpg")
                    .mime_str("image/jpeg")?,
            );

        let response = self
            .client
            .post(&format!("{}/upload?key={}", self.base_url, self.api_key))
            .multipart(form)
            .send()
            .await?
            .json::<serde_json::Value>()
            .await?;

        if let Some(true) = response.get("success").and_then(|s| s.as_bool()) {
            if let Some(data) = response.get("data") {
                if let Some(url) = data.get("url").and_then(|u| u.as_str()) {
                    Ok(url.to_string())
                } else {
                    Err(ImgbbError::UnexpectedResponse.into())
                }
            } else {
                Err(ImgbbError::UnexpectedResponse.into())
            }
        } else if let Some(error) = response
            .get("data")
            .and_then(|d| d.get("error"))
            .and_then(|e| e.as_str())
        {
            Err(ImgbbError::UploadFailed(error.to_string()).into())
        } else {
            Err(ImgbbError::UnexpectedResponse.into())
        }
    }
}

// async fn upload_cover_to_imgbb(
//     album_folder: &Path,
//     imgbb_api_key: String,
//     dry_run: bool,
// ) -> Result<String, Box<dyn std::error::Error>> {
//     if dry_run {
//         return Ok("https://i.ibb.co/w04Prt6/c1f64245afb2.jpg".to_string());
//     }

//     let cover_path = album_folder.join("cover.jpg");

//     let client = reqwest::Client::new();
//     let form = reqwest::multipart::Form::new()
//         .part(
//             "image",
//             reqwest::multipart::Part::bytes(buf)
//                 .file_name("cover.jpg")
//                 .mime_str("image/jpeg")?,
//         );

//     let response = client
//         .post(&format!("https://api.imgbb.com/1/upload?key={}", imgbb_api_key))
//         .multipart(form)
//         .send()
//         .await?
//         .json::<Value>()
//         .await?;

//     if let Some(true) = response.get("success").and_then(|s| s.as_bool()) {
//         if let Some(data) = response.get("data") {
//             if let Some(url) = data.get("url").and_then(|u| u.as_str()) {
//                 println!("Uploaded cover image to Imgbb: {}", url);
//                 return Ok(url.to_string());
//             }
//         }
//     }

//     if let Some(error) = response
//         .get("data")
//         .and_then(|d| d.get("error"))
//         .and_then(|e| e.as_str())
//     {
//         Err(Box::new(ImgbbError::UploadFailed(error.to_string())))
//     } else {
//         Err(Box::new(ImgbbError::UnexpectedResponse))
//     }
// }