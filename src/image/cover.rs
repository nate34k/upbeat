use std::path::PathBuf;

use scraper::{Html, Selector};

use crate::Album;

pub struct CoverArt {
    pub hi_res_url: Option<String>,
    pub _hi_res_bytes: Option<Vec<u8>>,
    pub path: Option<PathBuf>,
}

impl CoverArt {
    /// Creates a new CoverArt struct
    /// 
    /// # Returns
    /// 
    /// * `CoverArt` - The new CoverArt struct
    /// 
    /// # Example
    /// 
    /// ```
    /// let cover_art = CoverArt::new();
    /// ```
    pub fn new() -> Self {
        CoverArt {
            hi_res_url: None,
            _hi_res_bytes: None,
            path: None,
        }
    }

    /// Fetches the hi-res cover art URL from Harmony
    /// 
    /// # Arguments
    /// 
    /// * `album` - The album to fetch the cover art for
    /// 
    /// # Returns
    /// 
    /// * `Result<(), Box<dyn std::error::Error>>` - The result of the operation
    /// 
    /// # Errors
    /// 
    /// * If the request fails
    /// * If the HTML parsing fails
    /// 
    /// # Example
    /// 
    /// ```
    /// let mut cover_art = CoverArt::new();
    /// cover_art.fetch_hires_cover_art_url(&album).await?;
    /// ```
    pub async fn fetch_hires_cover_art_url(&mut self, album: &Album) -> Result<(), Box<dyn std::error::Error>> {
        let url = format!(
            "https://harmony.pulsewidth.org.uk/release?gtin={}&deezer=&itunes=&spotify=&tidal=",
            album.barcode.as_ref().unwrap()
        );
    
        let response = reqwest::get(&url).await?.text().await?;
    
        // Parse the HTML to find the a1.mzstatic.com URL
        // In the HTML the CSS class is cover-image, the block under it is an href to the image
        let html_content = response.as_str();
        let document = Html::parse_document(html_content);
        let selector = Selector::parse(".cover-image a")?;
        
        let img_src = document.select(&selector)
            .next()
            .and_then(|element| element.value().attr("href"))
            .map(|url| url.to_string());
    
        self.hi_res_url = img_src;

        Ok(())
    }

    /// Downloads the hi-res cover art from the URL
    /// 
    /// # Arguments
    /// 
    /// * `album` - The album to fetch the cover art for
    /// 
    /// # Returns
    /// 
    /// * `Result<(), Box<dyn std::error::Error>>` - The result of the operation
    /// 
    /// # Errors
    /// 
    /// * If the request fails
    /// * If the image cannot be downloaded
    /// 
    /// # Example
    /// 
    /// ```
    /// let mut cover_art = CoverArt::new();
    /// cover_art.download_hi_res_cover_art(&album).await?;
    /// ```
    pub async fn _download_hi_res_cover_art(&mut self, album: &Album) -> Result<(), Box<dyn std::error::Error>> {
        if self.hi_res_url.is_none() {
            match self.fetch_hires_cover_art_url(album).await {
                Ok(_) => (),
                Err(e) => return Err(e),
            }
        }

        let url = self.hi_res_url.as_ref().unwrap();
        let response = reqwest::get(url).await?;
        let bytes = response.bytes().await?;

        self._hi_res_bytes = Some(bytes.to_vec());

        Ok(())
    }

    /// Sets the path of the cover art
    /// 
    /// # Arguments
    /// 
    /// * `path` - The path to set
    /// 
    /// # Example
    /// 
    /// ```
    /// let mut cover_art = CoverArt::new();
    /// cover_art.set_path(PathBuf::from("cover.jpg"));
    /// ```
    pub fn set_path(&mut self, path: PathBuf) {
        self.path = Some(path);
    }
}