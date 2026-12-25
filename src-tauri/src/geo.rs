//! Place guessing games such as GeoGuessr: looking around in a street view and
//! putting the pin on the map.

/// Whether the request is about a game of guessing where a street view is.
pub fn is_place_game(text: &str) -> bool {
    let text = text.to_lowercase();
    ["geoguessr", "geo guessr", "geoguesser", "openguessr", "worldguessr", "geotastic"].iter().any(|name| text.contains(name))
}

/// Extra operating instructions for place guessing games. The screen remains
/// the source of truth; a game page can contain misleading or stale text.
pub const PLAY_PROMPT: &str = "\n\nPLACE GUESSING GAME:\n\
You are playing, not merely giving advice. Look at the live round before acting.\n\
Use screen and zoom to inspect the panorama and small signs. Look in several directions,\n\
including behind you, and move down the road when a clue is distant. Read road numbers,\n\
place names, scripts, driving side, road markings, landscape and architecture.\n\
Keep a short clue ledger across views: exact text and route shields, road direction,\n\
language, camera clues, and landscape. Check both ends of a road before settling\n\
on a country. Revisit a clue at higher zoom if a letter or digit is uncertain.\n\
Separate what you can see from what you infer. Prefer a sign or route number over a\n\
general landscape impression. If two clues disagree, inspect again before placing a pin.\n\
Use search_web or web_fetch for a visible place name or road number when it can narrow the\n\
location, but never read hidden game state, answer data or page internals.\n\
Before guessing, narrow from country to region to road or town when evidence permits.\n\
Open the map, zoom in, and inspect the map after each zoom or pan. Put the pin at the\n\
best supported location and verify where it landed before pressing Guess. If `geo_map`\n\
cannot calibrate the current view, zoom the map out until coastlines are visible,\n\
calibrate there, then zoom toward the target and inspect the pin. Do not treat\n\
the map projection as evidence for which place the panorama shows. If uncertain,\n\
say so briefly and still make the best supported guess. Continue through every round\n\
the user asked you to play; check the new screen after each Guess.\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_place_games() {
        assert!(is_place_game("Play a GeoGuessr game"));
        assert!(is_place_game("go into WorldGuessr"));
        assert!(!is_place_game("open my maps"));
    }
}
