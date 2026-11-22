//! A small, compiled, request-scoped game reference lookup. No network or models.
use once_cell::sync::Lazy;
use serde_json::{json, Value};

static CATALOG: Lazy<Value> = Lazy::new(|| serde_json::from_str(include_str!("../../src/skills/pc-game-understanding/profiles.json")).expect("game profiles"));
fn normalize(text: &str) -> String {
    text.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
}
static INDEX: Lazy<Vec<(Value, Vec<String>)>> = Lazy::new(|| {
    CATALOG["profiles"].as_array().unwrap().iter().map(|profile| {
        let mut aliases: Vec<String> = profile["aliases"].as_array().unwrap().iter().filter_map(|v|v.as_str()).map(normalize).collect();
        aliases.push(normalize(profile["title"].as_str().unwrap()));
        aliases.push(normalize(profile["id"].as_str().unwrap()));
        aliases.sort(); aliases.dedup();
        (profile.clone(),aliases)
    }).collect()
});
fn find(text: &str) -> Vec<Value> {
    let query = format!(" {} ",normalize(text));
    let matches: Vec<(&Value,&str)> = INDEX.iter().filter_map(|(profile,aliases)|
        aliases.iter().filter(|a| query.contains(&format!(" {} ",a))).max_by_key(|a|a.len()).map(|a|(profile,a.as_str()))).collect();
    matches.iter().filter(|(_,alias)| !matches.iter().any(|(_,other)| other.len()>alias.len() && format!(" {} ",other).contains(&format!(" {} ",alias))))
        .map(|(profile,_)| (*profile).clone()).collect()
}
pub fn lookup(query: &str) -> Result<Value,String> {
    if query.trim().is_empty() || query.chars().count()>256 { return Err("Game query must be 1–256 characters. Use list for the title catalog.".into()); }
    if normalize(query)=="list" {
        let games: Vec<Value> = CATALOG["profiles"].as_array().unwrap().iter().map(|p|json!({"id":p["id"],"title":p["title"]})).collect();
        return Ok(json!({"reviewedAt":CATALOG["reviewedAt"],"selection":CATALOG["selection"],"selectionSources":CATALOG["selectionSources"],"total":games.len(),"games":games}));
    }
    let profiles=find(query); let count=profiles.len();
    Ok(json!({"reviewedAt":CATALOG["reviewedAt"],"selection":CATALOG["selection"],"selectionSources":CATALOG["selectionSources"],
        "status":if count==0 {"unknown"}else if count==1 {"matched"}else{"ambiguous"},"totalMatches":count,"profiles":profiles.into_iter().take(3).collect::<Vec<_>>(),
        "note":"Text matches are candidate knowledge profiles, not verified screen identification. Confirm visible game, mode and version before advice."}))
}
pub fn hints(foreground: &Value) -> Value {
    let text=format!("{} {}",foreground["title"].as_str().unwrap_or(""),foreground["process"].as_str().unwrap_or(""));
    json!({"source":"foreground-text-only","confirmedIdentity":false,"profiles":find(&text).into_iter().take(3).collect::<Vec<_>>(),
        "note":"Window text only suggests these profiles. Verify the image; a launcher, editor or video can mention a game without showing live play."})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_fifty_profiles_resolve_without_sequel_collisions() {
        assert_eq!(lookup("list").unwrap()["total"],50);
        let mut ids=std::collections::HashSet::new();
        for profile in CATALOG["profiles"].as_array().unwrap() {
            let id=profile["id"].as_str().unwrap(); assert!(ids.insert(id));
            assert_eq!(lookup(id).unwrap()["profiles"][0]["id"],id);
            assert_eq!(lookup(profile["title"].as_str().unwrap()).unwrap()["profiles"][0]["id"],id);
        }
        let sequel=lookup("Path of Exile 2").unwrap();
        assert_eq!(sequel["profiles"].as_array().unwrap().len(),1);
        assert_eq!(sequel["profiles"][0]["id"],"path-of-exile-2");
        assert_eq!(lookup("Minecraft versus Roblox").unwrap()["status"],"ambiguous");
        assert_eq!(lookup("an unknown game").unwrap()["status"],"unknown");
        assert!(lookup("").is_err()); assert!(lookup(&"x".repeat(257)).is_err());
        assert!(lookup("rustc.exe").unwrap()["profiles"].as_array().unwrap().is_empty());
        assert_eq!(hints(&json!({"title":"Minecraft 1.21","process":"javaw"}))["confirmedIdentity"],false);
    }
}
