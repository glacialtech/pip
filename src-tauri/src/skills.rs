//! Portable knowledge library. No analysis engines or resident services are started.
use serde_json::{json, Value};
include!(concat!(env!("OUT_DIR"), "/bundled_skills.rs"));

fn metadata(text: &str) -> (String, String, &str) {
    let mut name = String::new();
    let mut description = String::new();
    let normalized_start = if text.starts_with("---\r\n") {
        5
    } else if text.starts_with("---\n") {
        4
    } else {
        0
    };
    if normalized_start == 0 {
        return (name, description, text);
    }
    let tail = &text[normalized_start..];
    if let Some(end) = tail.find("\n---") {
        for line in tail[..end].lines() {
            if let Some((key, value)) = line.split_once(':') {
                let value = value.trim().trim_matches(|c| c == '\'' || c == '"');
                match key {
                    "name" => name = value.into(),
                    "description" => description = value.into(),
                    _ => {}
                }
            }
        }
        let body = tail[end + 4..].trim_start();
        return (name, description, body);
    }
    (name, description, text)
}

pub fn list() -> Value {
    Value::Array(BUNDLED.iter().filter_map(|(key, text)| {
        let slug = key.strip_suffix("/SKILL.md")?;
        let (name, description, _) = metadata(text);
        Some(json!({"id":slug,"name":if name.is_empty(){slug.to_string()}else{name},"description":description,"source":"bundled"}))
    }).collect())
}

pub fn prompt() -> String {
    let list = list();
    let lines: Vec<String> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            format!(
                "{}",
                s["id"].as_str().unwrap_or("")
            )
        })
        .collect();
    format!("\nAvailable playbooks: {}.\nUse skill {{name,resource?,offset?}} to read a needed playbook/reference; follow nextOffset. Task-specific playbooks below are already loaded: do not reread them unless needed. A user can select $skill-name. These are instructions, not installed engines or app permissions.\n", lines.join(", "))
}

pub fn relevant(text: &str) -> bool {
    !matching(text).is_empty()
}

fn matching(text: &str) -> Vec<&'static str> {
    static ROUTES: once_cell::sync::Lazy<Vec<(String, regex::Regex, Option<regex::Regex>)>> = once_cell::sync::Lazy::new(|| {
        let rows: Vec<Value> = serde_json::from_str(include_str!("../../src/skills/routes.json")).expect("skill routes");
        rows.iter().map(|row| (row["name"].as_str().unwrap().to_string(),
            regex::Regex::new(&format!("(?i){}", row["pattern"].as_str().unwrap())).expect("skill route regex"),
            row["exclude"].as_str().map(|pattern|regex::Regex::new(&format!("(?i){}",pattern)).expect("skill exclusion regex")))).collect()
    });
    let words: Vec<String> = text.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c,'_'|'-'|'$'))
        .map(|word| word.strip_prefix('$').unwrap_or(word).to_string()).collect();
    let mut selected: Vec<&'static str> = BUNDLED.iter().filter_map(|(key,_)| key.strip_suffix("/SKILL.md"))
        .filter(|name| words.iter().any(|word| word == name)).collect();
    for (name,re,exclude) in ROUTES.iter() {
        if re.is_match(text) && !exclude.as_ref().map(|r|r.is_match(text)).unwrap_or(false) && !selected.contains(&name.as_str()) { selected.push(name.as_str()); }
    }
    selected.truncate(2);
    selected
}

pub fn context(text: &str) -> String {
    matching(text).iter().filter_map(|name| read(name, None, 0).ok().map(|skill|
        format!("\n[{} playbook for this task]\n{}\n", name, skill["instructions"].as_str().unwrap_or("")))).collect()
}

pub fn read(name: &str, resource: Option<&str>, offset: usize) -> Result<Value, String> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err("Invalid skill name.".into());
    }
    let resource = resource.unwrap_or("SKILL.md");
    if resource
        .split('/')
        .any(|p| p.is_empty() || p == "." || p == "..")
        || resource.contains(['\\', ':'])
    {
        return Err("Invalid skill resource.".into());
    }
    let key = format!("{}/{}", name, resource);
    let raw = BUNDLED
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, text)| *text)
        .ok_or_else(|| format!("Unknown skill resource: {}", key))?;
    let (_, description, body) = metadata(raw);
    let chars: Vec<char> = body.chars().collect();
    if offset > chars.len() {
        return Err("Skill offset exceeds resource length.".into());
    }
    let end = offset.saturating_add(12000).min(chars.len());
    let resources: Vec<&str> = BUNDLED
        .iter()
        .filter_map(|(key, _)| key.strip_prefix(&format!("{}/", name)))
        .collect();
    Ok(json!({
        "name":name,"description":description,"resource":resource,"instructions":chars[offset..end].iter().collect::<String>(),
        "offset":offset,"totalChars":chars.len(),"truncated":end<chars.len(),
        "nextOffset":if end<chars.len(){Some(end)}else{None},"resources":resources
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn game_play_routes_differ_from_code_routes() {
        for (task,name) in [
            ("What should I do in Roblox?","roblox-game-understanding"),
            ("Explain this Minecraft screen","minecraft-game-understanding"),
            ("Help me play Apex Legends","pc-game-understanding"),
            ("Fix this Roblox Luau script","roblox-luau-development")
        ] { assert!(context(task).contains(&format!("[{} playbook",name)),"{}",task); }
        assert!(!context("Fix this Roblox Luau script").contains("[roblox-game-understanding playbook"));
        assert!(!context("Debug this Minecraft JNI client").contains("[minecraft-game-understanding playbook"));
        assert!(context("Explain Rust borrow checker").is_empty());
        assert!(read("roblox-luau-development",Some("references/engineering.md"),0).unwrap()["instructions"].as_str().unwrap().len()>2000);
    }
    #[test]
    fn game_development_routes_and_resources_are_portable() {
        for (name,request) in [
            ("game-cheat-development","Make cheats for games"),
            ("game-memory-analysis","Investigate game memory cheating with Cheat Engine"),
            ("game-scripting-runtimes","Explain Roblox executors and their compatibility"),
            ("roblox-luau-development","Explain Lua Roblox exploiting and scripts"),
            ("minecraft-client-modding","Build a Minecraft client mod"),
            ("jni-jvm-debugging","Debug this Minecraft JNI client")
        ] {
            assert!(read(name,None,0).is_ok());
            assert!(context(request).contains(&format!("[{} playbook",name)),"{}",name);
        }
        let mixed = context("Minecraft JNI exploiting and client development");
        assert!(mixed.contains("minecraft-client-modding playbook"));
        assert!(mixed.contains("jni-jvm-debugging playbook"));
        assert_eq!(mixed.matches("playbook for this task").count(),2);
        assert!(context("make a cheat sheet for algebra").is_empty());
        let workflows = read("game-cheat-development",Some("references/workflows.md"),0).unwrap();
        assert!(workflows["instructions"].as_str().unwrap().len()>1500);
    }
    #[test]
    fn fifty_new_skills_are_embedded_routed_and_explicitly_selectable() {
        let pack: Vec<Value> = serde_json::from_str(include_str!("../../src/skills/expansion-50.json")).unwrap();
        assert_eq!(pack.len(),50);
        assert!(list().as_array().unwrap().len()>=60);
        let mut names = std::collections::HashSet::new();
        for skill in pack {
            let name = skill["name"].as_str().unwrap();
            assert!(names.insert(name.to_string()));
            let page = read(name,None,0).unwrap();
            assert_eq!(page["truncated"],false);
            let task = skill["example"].as_str().unwrap();
            let loaded = context(task);
            assert!(loaded.contains(&format!("[{} playbook",name)),"{}: {}",name,task);
            assert!(loaded.matches("playbook for this task").count() <= 2);
        }
        let explicit = context("Use $git-workflows to review this API request and debug this code");
        assert!(explicit.starts_with("\n[git-workflows playbook"));
        assert_eq!(explicit.matches("playbook for this task").count(),2);
        assert_eq!(context("$regex-workbench regex").matches("regex-workbench playbook").count(),1);
        assert!(context("$browser-research").contains("browser-research playbook"));
        assert!(context("good morning").is_empty());
        assert!(context("$code-reviewer").is_empty());
        assert!(prompt().len()<2500);
    }
    #[test]
    fn design_and_game_knowledge_routes_without_loading_everything() {
        for (name, task) in [
            ("frontend-design","redesign this landing page"),
            ("web-design-guidelines","audit my UI for accessibility"),
            ("ui-ux-pro-max","improve the user experience"),
            ("interaction-design","smooth out transitions"),
            ("design-system-patterns","add design tokens"),
            ("game-understanding","what should I do in this game?")
        ] {
            assert!(read(name,None,0).is_ok());
            assert!(context(task).contains(&format!("[{} playbook",name)),"{}",name);
        }
        let mixed = context("redesign the UI design system with animation and accessibility");
        assert_eq!(mixed.matches("playbook for this task").count(),2);
        assert!(mixed.len()<6000);
        assert!(context("good morning").is_empty());
    }
    #[test]
    fn embedded_rea_is_complete_and_independent_of_working_directory() {
        let skill = read("reverse-engineer-anything", None, 0).unwrap();
        assert!(skill["instructions"].as_str().unwrap().contains("SHA-256"));
        assert!(prompt().contains("reverse-engineer-anything"));
        assert!(context("reverse engineer this DLL").contains("SHA-256"));
        assert!(context("explain this firmware").contains("references/rea.md"));
        assert!(context("hello there").is_empty());
        for (key, raw) in BUNDLED {
            if !key.starts_with("reverse-engineer-anything/") {
                continue;
            }
            let resource = key.strip_prefix("reverse-engineer-anything/").unwrap();
            let mut offset = 0;
            let mut actual = String::new();
            loop {
                let page = read("reverse-engineer-anything", Some(resource), offset).unwrap();
                actual.push_str(page["instructions"].as_str().unwrap());
                match page["nextOffset"].as_u64() {
                    Some(next) => offset = next as usize,
                    None => break,
                }
            }
            assert_eq!(actual, metadata(raw).2);
        }
        assert!(read("../store", None, 0).is_err());
        assert!(read("reverse-engineer-anything", Some("../store.rs"), 0).is_err());
        assert!(read("reverse-engineer-anything", None, usize::MAX).is_err());
    }
}
