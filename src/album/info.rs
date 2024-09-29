#[derive(Clone, Debug)]
pub struct AlbumInfo {
    pub artist: String,
    pub album: String,
    pub year: i32,
    pub record_label: Option<String>,
    pub media: String,
    pub format: String,
    pub bitrate: String,
    pub bit_depth: i32,
    pub sample_rate: String,
    pub genres: String,
    pub description: String,
    pub release_type: String,
}