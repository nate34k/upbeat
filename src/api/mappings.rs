#[derive(Debug, Clone, PartialEq)]
pub enum ReleaseType {
    Album,
    Soundtrack,
    EP,
    Anthology,
    Compilation,
    Single,
    LiveAlbum,
    Remix,
    Bootleg,
    Interview,
    Mixtape,
    DJMix,
    ConcertRecording,
    Unknown,
}

impl ReleaseType {
    pub fn to_string(&self) -> String {
        match self {
            ReleaseType::Album => "Album".to_string(),
            ReleaseType::Soundtrack => "Soundtrack".to_string(),
            ReleaseType::EP => "EP".to_string(),
            ReleaseType::Anthology => "Anthology".to_string(),
            ReleaseType::Compilation => "Compilation".to_string(),
            ReleaseType::Single => "Single".to_string(),
            ReleaseType::LiveAlbum => "Live Album".to_string(),
            ReleaseType::Remix => "Remix".to_string(),
            ReleaseType::Bootleg => "Bootleg".to_string(),
            ReleaseType::Interview => "Interview".to_string(),
            ReleaseType::Mixtape => "Mixtape".to_string(),
            ReleaseType::DJMix => "DJ Mix".to_string(),
            ReleaseType::ConcertRecording => "Concert Recording".to_string(),
            ReleaseType::Unknown => "Unknown".to_string(),
        }
    }

    /// Convert the release type to a string that can be used in the form data
    /// for the OPS upload API, e.g. "1" for an album.
    /// These are sort of magic numbers that correspond to the release type
    /// and should be updated if the OPS API changes.
    ///
    /// # Examples
    /// ```
    /// use ops::OPSReleaseType;
    /// 
    /// let release_type = OPSReleaseType::Album;
    /// assert_eq!(release_type.map_to_ops_string(), "1");
    /// ```
    pub fn map_to_ops_string(&self) -> String {
        match self {
            ReleaseType::Album => "1".to_string(),
            ReleaseType::Soundtrack => "3".to_string(),
            ReleaseType::EP => "5".to_string(),
            ReleaseType::Anthology => "6".to_string(),
            ReleaseType::Compilation => "7".to_string(),
            ReleaseType::Single => "9".to_string(),
            ReleaseType::LiveAlbum => "11".to_string(),
            ReleaseType::Remix => "13".to_string(),
            ReleaseType::Bootleg => "14".to_string(),
            ReleaseType::Interview => "15".to_string(),
            ReleaseType::Mixtape => "16".to_string(),
            ReleaseType::DJMix => "17".to_string(),
            ReleaseType::ConcertRecording => "18".to_string(),
            ReleaseType::Unknown => "21".to_string(),
        }
    }

    pub fn map_to_red_string(&self) -> String {
        match self {
            ReleaseType::Album => "1".to_string(),
            ReleaseType::Soundtrack => "3".to_string(),
            ReleaseType::EP => "5".to_string(),
            ReleaseType::Anthology => "6".to_string(),
            ReleaseType::Compilation => "7".to_string(),
            ReleaseType::Single => "9".to_string(),
            ReleaseType::LiveAlbum => "11".to_string(),
            ReleaseType::Remix => "13".to_string(),
            ReleaseType::Bootleg => "14".to_string(),
            ReleaseType::Interview => "15".to_string(),
            ReleaseType::Mixtape => "16".to_string(),
            ReleaseType::ConcertRecording => "18".to_string(),
            ReleaseType::DJMix => "19".to_string(),
            ReleaseType::Unknown => "21".to_string(),
        }
    }

    pub fn user_selection_prompt(total_tracks: usize) -> Self {
        let default_selection;

        match total_tracks {
            1..=2 => default_selection = 5, // Single is 6th in the list
            3..=5 => default_selection = 2, // EP is 3rd in the list
            _ => default_selection = 0, // Album is 1st in the list
        }

        let selection = dialoguer::Select::new()
            .with_prompt("Select the release type")
            .default(default_selection)
            .item(ReleaseType::Album.to_string())
            .item(ReleaseType::Soundtrack.to_string())
            .item(ReleaseType::EP.to_string())
            .item(ReleaseType::Anthology.to_string())
            .item(ReleaseType::Compilation.to_string())
            .item(ReleaseType::Single.to_string())
            .item(ReleaseType::LiveAlbum.to_string())
            .item(ReleaseType::Remix.to_string())
            .item(ReleaseType::Bootleg.to_string())
            .item(ReleaseType::Interview.to_string())
            .item(ReleaseType::Mixtape.to_string())
            .item(ReleaseType::DJMix.to_string())
            .item(ReleaseType::ConcertRecording.to_string())
            .item(ReleaseType::Unknown.to_string())
            .interact()
            .unwrap();

        match selection {
            0 => ReleaseType::Album,
            1 => ReleaseType::Soundtrack,
            2 => ReleaseType::EP,
            3 => ReleaseType::Anthology,
            4 => ReleaseType::Compilation,
            5 => ReleaseType::Single,
            6 => ReleaseType::LiveAlbum,
            7 => ReleaseType::Remix,
            8 => ReleaseType::Bootleg,
            9 => ReleaseType::Interview,
            10 => ReleaseType::Mixtape,
            11 => ReleaseType::DJMix,
            12 => ReleaseType::ConcertRecording,
            13 => ReleaseType::Unknown,
            _ => unreachable!("Invalid selection: {}", selection),
        }
    }
}