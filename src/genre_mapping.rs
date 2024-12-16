use lazy_static::lazy_static;
use std::collections::HashMap;

lazy_static! {
    static ref GENRE_MAP: HashMap<&'static str, &'static str> = {
        let mut m = HashMap::new();
        // Direct mappings from MusicBrainz genres to OPS/RED genres
        m.insert("a cappella", "a.cappella");
        m.insert("alternative country", "alternative.country");
        m.insert("acid house", "acid.house");
        m.insert("acid jazz", "acid.jazz");
        m.insert("acoustic", "acoustic");
        m.insert("afrobeat", "afro.beat");
        m.insert("afropop", "afro.pop");
        m.insert("alternative", "alternative");
        m.insert("alternative punk", "alternative.punk");
        m.insert("alternative rock", "alternative.rock");
        m.insert("ambient", "ambient");
        m.insert("americana", "americana");
        m.insert("atmospheric black metal", "atmospheric.black.metal");
        m.insert("avant-garde", "avant.garde");
        m.insert("avant-garde jazz", "avant.garde.jazz");
        m.insert("avant-garde metal", "avant.garde.metal");
        m.insert("avant-garde rock", "avant.garde.rock");
        m.insert("ballad", "ballad");
        m.insert("baroque", "baroque.era");
        m.insert("big band", "big.band");
        m.insert("black metal", "black.metal");
        m.insert("bluegrass", "bluegrass");
        m.insert("blues", "blues");
        m.insert("bop", "bop");
        m.insert("bossa nova", "bossa.nova");
        m.insert("breakbeat", "breakbeat");
        m.insert("breaks", "breaks");
        m.insert("britpop", "britpop");
        m.insert("chamber music", "chamber.music");
        m.insert("chillwave", "chillwave");
        m.insert("chiptune", "chiptune");
        m.insert("classic rock", "classic.rock");
        m.insert("classical", "classical.era");
        m.insert("comedy", "comedy");
        m.insert("contemporary jazz", "contemporary.jazz");
        m.insert("country", "country");
        m.insert("country rock", "country.rock");
        m.insert("dance", "dance");
        m.insert("dance-punk", "dance.punk");
        m.insert("dancehall", "dancehall");
        m.insert("dark ambient", "dark.ambient");
        m.insert("dark wave", "darkwave");
        m.insert("death metal", "death.metal");
        m.insert("deathcore", "deathcore");
        m.insert("deep house", "deep.house");
        m.insert("disco", "disco");
        m.insert("dixieland", "dixieland");
        m.insert("doom metal", "doom.metal");
        m.insert("downtempo", "downtempo");
        m.insert("dream pop", "dream.pop");
        m.insert("drone", "drone");
        m.insert("drum and bass", "drum.and.bass");
        m.insert("dub", "dub");
        m.insert("dub techno", "dub.techno");
        m.insert("dubstep", "dubstep");
        m.insert("dungeon synth", "dungeon.synth");
        m.insert("electro", "electro");
        m.insert("electropop", "electro.pop");
        m.insert("electronic", "electronic");
        m.insert("emo", "emo");
        m.insert("euro house", "euro.house");
        m.insert("europop", "euro.pop");
        m.insert("experimental", "experimental");
        m.insert("experimental rock", "experimental.rock");
        m.insert("field recording", "field.recording");
        m.insert("folk", "folk");
        m.insert("folk rock", "folk.rock");
        m.insert("free improvisation", "free.improvisation");
        m.insert("free jazz", "free.jazz");
        m.insert("funk", "funk");
        m.insert("fusion", "fusion");
        m.insert("future jazz", "future.jazz");
        m.insert("futurepop", "future.pop");
        m.insert("garage rock", "garage.rock");
        m.insert("glam rock", "glam.rock");
        m.insert("glitch", "glitch");
        m.insert("gospel", "gospel");
        m.insert("grindcore", "grindcore");
        m.insert("grunge", "grunge");
        m.insert("hard bop", "hard.bop");
        m.insert("hard rock", "hard.rock");
        m.insert("hard trance", "hard.trance");
        m.insert("hardcore dance", "hardcore.dance");
        m.insert("hardcore punk", "hardcore.punk");
        m.insert("heavy metal", "heavy.metal");
        m.insert("hip hop", "hip.hop");
        m.insert("house", "house");
        m.insert("idm", "idm");
        m.insert("illbient", "illbient");
        m.insert("improvisation", "improvisation");
        m.insert("indie", "indie");
        m.insert("indie pop", "indie.pop");
        m.insert("indie rock", "indie.rock");
        m.insert("industrial", "industrial");
        m.insert("instrumental", "instrumental");
        m.insert("jam band", "jam.band");
        m.insert("jazz", "jazz");
        m.insert("jazz rock", "jazz.rock");
        m.insert("j-pop", "jpop");
        m.insert("jungle", "jungle");
        m.insert("k-pop", "kpop");
        m.insert("krautrock", "krautrock");
        m.insert("latin jazz", "latin.jazz");
        m.insert("leftfield", "leftfield");
        m.insert("lo-fi", "lo.fi");
        m.insert("lo-fi house", "lo.fi");
        m.insert("lo-fi hip hop", "lo.fi");
        m.insert("mashup", "mashup");
        m.insert("math rock", "math.rock");
        m.insert("melodic death metal", "melodic.death.metal");
        m.insert("metal", "metal");
        m.insert("metalcore", "metalcore");
        m.insert("minimal", "minimal");
        m.insert("modern classical", "modern.classical");
        m.insert("new age", "new.age");
        m.insert("new wave", "new.wave");
        m.insert("noise", "noise");
        m.insert("noise rock", "noise.rock");
        m.insert("non-music", "non.music");
        m.insert("nu disco", "nu.disco");
        m.insert("opera", "opera");
        m.insert("pop", "pop");
        m.insert("pop punk", "pop.punk");
        m.insert("pop rock", "pop.rock");
        m.insert("post-bop", "post.bop");
        m.insert("post-hardcore", "post.hardcore");
        m.insert("progressive rock", "progressive.rock");
        m.insert("progressive trance", "progressive.trance");
        m.insert("psytance", "psy.trance");
        m.insert("psybient", "psybient");
        m.insert("psychedelic", "psychedelic");
        m.insert("psychedelic rock", "psychedelic.rock");
        m.insert("punk", "punk");
        m.insert("punk rock", "punk.rock");
        m.insert("rave", "rave");
        m.insert("reggae", "reggae");
        m.insert("renaissance", "renaissance");
        m.insert("rhythm and blues", "rhythm.and.blues");
        m.insert("rock", "rock");
        m.insert("rock and roll", "rock.and.roll");
        m.insert("rockabilly", "rockabilly");
        m.insert("romantic classical", "romantic");
        m.insert("roots reggae", "roots.reggae");
        m.insert("roots rock", "roots.rock");
        m.insert("shoegaze", "shoegaze");
        m.insert("sing-songwriter", "singer.songwriter");
        m.insert("ska", "ska");
        m.insert("sludge metal", "sludge.metal");
        m.insert("smooth jazz", "smooth.jazz");
        m.insert("soft rock", "soft.rock");
        m.insert("soul", "soul");
        m.insert("soul jazz", "soul.jazz");
        m.insert("space rock", "space.rock");
        m.insert("stoner metal", "stoner.metal");
        m.insert("stoner rock", "stoner.rock");
        m.insert("surf rock", "surf.rock");
        m.insert("swing", "swing");
        m.insert("symphonic metal", "symphonic.metal");
        m.insert("synth-pop", "synth.pop");
        m.insert("synthwave", "synthwave");
        m.insert("tech house", "tech.house");
        m.insert("techno", "techno");
        m.insert("thrash metal", "thrash.metal");
        m.insert("trance", "trance");
        m.insert("trip hop", "trip.hop");
        m.insert("uk garage", "uk.garage");
        m.insert("vaporwave", "vaporwave");
        m.insert("video game", "video.game");
        m.insert("vocal jazz", "vocal.jazz");

        // Additional mappings
        m.insert("electronica", "electronic"); // electronica is a subgenre of electronic
        m.insert("Électronique", "electronic"); // Électronique is electronic

        m
    };
}

pub fn map_genre_to_ops_tag(genres: &str) -> String {
    genres
        .split(|c| c == ';' || c == ',')
        .filter_map(|genre| {
            GENRE_MAP
                .get(genre.trim().to_lowercase().as_str())
                .map(|&mapped| mapped.to_string())
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<String>>()
        .join(", ")
}
