//! Which Start menu shortcut "open X" means. Nothing here starts anything.

use std::path::{Path, PathBuf};

use crate::winrt::fold_diacritics;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    App,
    /// Help, readme, website and the like. Opened only when asked for by name.
    Document,
    Uninstaller,
}

/// What a shortcut starts. Empty when it does not say, as with Store apps.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    path: String,
    args: String,
}

// Both lists are written the way `plain` leaves a name: lower case, no accents,
// single spaces.
const UNINSTALL_WORDS: &[&str] = &[
    "uninstall", "un install", "uninst", "unins000",
    "deinstall", "deinstallieren", "deinstallation", "entfernen",
    "desinstaller", "desinstallation", "desinstalar", "desinstalacion", "desinstalador", "desinstalacao",
    "disinstalla", "disinstallazione", "disinstallare",
    "deinstaliraj", "deinstalacija", "deinstalirati", "ukloni", "odstrani",
    "deinstaluj", "odinstaluj", "odinstalovat", "odinstalovani", "odinstalowac",
    "avinstallera", "avinstaller", "afinstaller", "verwijderen", "poista asennus",
    "dezinstalare", "dezinstaleaza", "eltavolitas", "eltavolitasa", "kaldir",
    "удалить", "удаление", "деинсталляция", "деинсталирай", "деинсталирање", "деинсталирај", "видалити",
    "卸载", "解除安裝", "アンインストール", "제거",
];

// The noun is also in the names of real programs, such as Revo Uninstaller, so
// it counts only when the target does not say otherwise.
const UNINSTALLER_NOUNS: &[&str] = &["uninstaller", "deinstaller", "desinstallateur", "deinstalator"];

const DOCUMENT_WORDS: &[&str] = &[
    "help", "readme", "read me", "documentation", "website", "web site", "home page", "homepage",
    "release notes", "changelog", "change log", "what s new", "whats new", "what is new", "faq",
    "manual", "manuals", "user guide", "users guide", "user s guide", "tutorial",
    "hilfe", "dokumentation", "handbuch", "anleitung", "liesmich", "versionshinweise", "webseite", "webbplats",
    "aide", "manuel", "lisez moi", "site web", "notes de version",
    "ayuda", "ajuda", "documentacion", "documentacao", "documentacio", "sitio web", "notas de la version", "leame", "leiame",
    "aiuto", "guida", "documentazione", "sito web", "note di rilascio", "leggimi",
    "pomoc", "dokumentacija", "uputstvo", "uputstva", "upute", "prirucnik", "web stranica", "web lokacija", "procitaj me",
    "napoveda", "dokumentacja", "dokumentace", "strona internetowa", "podrecznik", "prirucka",
    "hjalp", "hjelp", "hjaelp", "ohje", "sugo", "yardim", "ajutor", "documentatie",
    "справка", "помощь", "помоћ", "помощ", "документация", "руководство", "довідка",
    "帮助", "說明", "ヘルプ", "도움말",
];

const DOCUMENT_TYPES: &[&str] = &[
    "chm", "hlp", "txt", "url", "website", "htm", "html", "mht", "mhtml", "pdf", "rtf", "md", "nfo", "doc", "docx",
    "odt", "xps", "log",
];

/// A name as words: lower case, no accents, everything else a single space.
fn plain(name: &str) -> String {
    fold_diacritics(name)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `phrase` as whole words in `text`. Chinese, Japanese and Korean put no
/// spaces between words, so there any place counts.
fn has_phrase(text: &str, phrase: &str) -> bool {
    if phrase.chars().next().is_some_and(|c| c as u32 >= 0x2E80) {
        return text.contains(phrase);
    }
    format!(" {} ", text).contains(&format!(" {} ", phrase))
}

fn has_any(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|p| has_phrase(text, p))
}

fn file_name(path: &str) -> &str {
    path.trim().trim_matches('"').rsplit(['\\', '/']).next().unwrap_or("")
}

/// Uninstallers keep their English file names in every language.
fn target_uninstalls(target: &Target) -> bool {
    let file = file_name(&target.path).to_lowercase();
    let stem = file.rsplit_once('.').map_or(file.as_str(), |(stem, _)| stem);
    let digits_off = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    // Any msiexec link removes, repairs or changes an installation.
    if stem == "msiexec"
        || matches!(digits_off, "unins" | "uninst" | "uninstall" | "uninstaller")
        || digits_off.ends_with("uninstall")
        || digits_off.ends_with("uninst")
        || stem.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "uninstall" | "uninst"))
    {
        return true;
    }
    let args = target.args.to_lowercase();
    args.split(|c: char| c.is_whitespace() || c == '"')
        .any(|a| matches!(a.trim_start_matches(['-', '/']), "uninstall" | "uninst") && a.starts_with(['-', '/']))
        || args.split(['\\', '/', '"', ' ']).any(|a| a.starts_with("unins000"))
}

fn target_is_document(target: &Target) -> bool {
    let path = target.path.trim().trim_matches('"').to_lowercase();
    let file = file_name(&path);
    let web = |s: &str| s.starts_with("http://") || s.starts_with("https://");
    web(&path)
        || web(target.args.trim().trim_matches('"').to_lowercase().as_str())
        || matches!(file, "hh.exe" | "winhlp32.exe")
        || file.rsplit_once('.').is_some_and(|(_, ext)| DOCUMENT_TYPES.contains(&ext))
}

fn kind_of(name: &str, target: &Target) -> Kind {
    let name = plain(name);
    if target_uninstalls(target)
        || has_any(&name, UNINSTALL_WORDS)
        || (target.path.is_empty() && has_any(&name, UNINSTALLER_NOUNS))
    {
        Kind::Uninstaller
    } else if target_is_document(target) || has_any(&name, DOCUMENT_WORDS) {
        Kind::Document
    } else {
        Kind::App
    }
}

/// Whether a name alone already says that it is no app.
pub(crate) fn name_is_no_app(name: &str) -> bool {
    kind_of(name, &Target::default()) != Kind::App
}

/// 0 the same name, 1 starts with it as a whole word, 2 starts with it, 3 holds
/// it as a whole word, 4 holds it. "obs" is OBS Studio before it is Obsidian.
fn match_rank(name: &str, query: &str) -> Option<u8> {
    if query.is_empty() {
        return None;
    }
    if name == query {
        return Some(0);
    }
    let edge = |c: Option<char>| c.map_or(true, |c| !c.is_alphanumeric());
    name.match_indices(query)
        .map(|(at, part)| {
            let ends = edge(name[at + part.len()..].chars().next());
            match (at == 0, ends && edge(name[..at].chars().next_back())) {
                (true, true) => 1,
                (true, false) => 2,
                (false, true) => 3,
                (false, false) => 4,
            }
        })
        .min()
}

/// "Foo Uninstaller" can remove Foo or be a program called that. Such a file is
/// started only when the request says the word itself.
fn may_uninstall(target: &Target) -> bool {
    file_name(&target.path).to_lowercase().contains("uninstaller")
}

/// A document is opened only when the request names it: "WinRAR help", or a
/// shortcut called exactly that.
fn asked_for_document(name: &str, query: &str) -> bool {
    let (name, query) = (plain(name), plain(query));
    name == query || DOCUMENT_WORDS.iter().any(|w| has_phrase(&name, w) && has_phrase(&query, w))
}

/// The request without a trailing "app": "Discord app" means Discord.
pub(crate) fn without_app_word(query: &str) -> &str {
    ["application", "app"]
        .iter()
        .find_map(|w| query.strip_suffix(w))
        .filter(|rest| rest.ends_with(char::is_whitespace))
        .map(str::trim_end)
        .filter(|rest| !rest.is_empty())
        .unwrap_or(query)
}

/// The best shortcut for a request. `read` tells what a shortcut starts and is
/// asked only for names that match.
fn pick<T>(items: &[(String, T)], query: &str, read: impl Fn(&T) -> Target) -> Option<usize> {
    let full = fold_diacritics(query.trim());
    let short = without_app_word(&full);
    items
        .iter()
        .enumerate()
        .filter_map(|(at, (name, item))| {
            let folded = fold_diacritics(name.trim());
            let rank = [full.as_str(), short].iter().filter_map(|q| match_rank(&folded, q)).min()?;
            let target = read(item);
            let kind = kind_of(name, &target);
            let wanted = match kind {
                Kind::App => !may_uninstall(&target) || full.contains("uninstaller"),
                Kind::Document => asked_for_document(name, &full) || asked_for_document(name, short),
                Kind::Uninstaller => false,
            };
            wanted.then(|| (rank, kind, folded.chars().count(), at))
        })
        .min()
        .map(|(.., at)| at)
}

/// The Start menu shortcut that "open `query`" means, if there is one.
pub(crate) fn find(query: &str, shortcuts: Vec<PathBuf>) -> Option<PathBuf> {
    let mut items: Vec<(String, PathBuf)> = shortcuts
        .into_iter()
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), p)))
        .collect();
    let at = pick(&items, query, |p| read_target(p))?;
    Some(items.swap_remove(at).1)
}

fn read_target(path: &Path) -> Target {
    std::fs::read(path).ok().and_then(|bytes| parse_lnk(&bytes)).unwrap_or_default()
}

/// Reads path and arguments out of a .lnk file. Asking the shell instead could
/// search the disk or the network for a target that moved.
fn parse_lnk(b: &[u8]) -> Option<Target> {
    const HAS_ID_LIST: u32 = 0x01;
    const HAS_LINK_INFO: u32 = 0x02;
    const HAS_RELATIVE_PATH: u32 = 0x08;
    const HAS_ARGUMENTS: u32 = 0x20;
    const IS_UNICODE: u32 = 0x80;
    const ENVIRONMENT_BLOCK: u32 = 0xA000_0001;

    let u16_at = |at: usize| Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?));
    let narrow = |at: usize| {
        let rest = b.get(at..)?;
        let end = rest.iter().position(|&c| c == 0)?;
        Some(String::from_utf8_lossy(&rest[..end]).into_owned())
    };
    let wide = |at: usize, max: usize| {
        let units: Vec<u16> = b
            .get(at..)?
            .chunks_exact(2)
            .take(max)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&u| u != 0)
            .collect();
        Some(String::from_utf16_lossy(&units))
    };

    if u32_at(0)? != 0x4C {
        return None;
    }
    let flags = u32_at(20)?;
    let mut at = 0x4C;
    if flags & HAS_ID_LIST != 0 {
        at += 2 + u16_at(at)? as usize;
    }
    let mut path = String::new();
    if flags & HAS_LINK_INFO != 0 {
        let size = u32_at(at)? as usize;
        let header = u32_at(at + 4)?;
        let has_local_path = u32_at(at + 8)? & 1 != 0;
        if has_local_path {
            let unicode = header >= 0x24;
            let part = |wide_at: usize, narrow_at: usize| {
                if unicode {
                    wide(at + u32_at(at + wide_at)? as usize, 0x8000)
                } else {
                    narrow(at + u32_at(at + narrow_at)? as usize)
                }
            };
            path = part(28, 16).unwrap_or_default() + &part(32, 24).unwrap_or_default();
        }
        at = at.checked_add(size)?;
    }

    let mut args = String::new();
    let mut relative = String::new();
    for bit in [0x04, HAS_RELATIVE_PATH, 0x10, HAS_ARGUMENTS, 0x40] {
        if flags & bit == 0 {
            continue;
        }
        let count = u16_at(at)? as usize;
        let bytes = if flags & IS_UNICODE != 0 { count * 2 } else { count };
        let raw = b.get(at + 2..at + 2 + bytes)?;
        let text = if flags & IS_UNICODE != 0 {
            let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&units)
        } else {
            String::from_utf8_lossy(raw).into_owned()
        };
        match bit {
            HAS_RELATIVE_PATH => relative = text,
            HAS_ARGUMENTS => args = text,
            _ => {}
        }
        at += 2 + bytes;
    }

    // The path with %variables% in it, for links that carry no plain one.
    while path.is_empty() {
        let Some(size) = u32_at(at).map(|s| s as usize).filter(|&s| s >= 8) else {
            break;
        };
        if u32_at(at + 4) == Some(ENVIRONMENT_BLOCK) {
            path = wide(at + 8 + 260, 260).unwrap_or_default();
            break;
        }
        at = at.checked_add(size)?;
    }
    if path.is_empty() {
        path = relative;
    }
    Some(Target { path, args })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(path: &str) -> Target {
        Target { path: path.into(), args: String::new() }
    }

    fn choose(query: &str, items: &[(&str, &str)]) -> Option<String> {
        let items: Vec<(String, Target)> = items.iter().map(|(n, t)| (n.to_string(), target(t))).collect();
        pick(&items, query, Target::clone).map(|at| items[at].0.clone())
    }

    #[test]
    fn the_app_wins_over_its_uninstaller_and_help() {
        let menu = [
            ("Uninstall WizTree", r"C:\Program Files\WizTree\unins000.exe"),
            ("WizTree", r"C:\Program Files\WizTree\WizTree64.exe"),
            ("WinRAR help", r"C:\Program Files\WinRAR\WinRAR.chm"),
            ("WinRAR", r"C:\Program Files\WinRAR\WinRAR.exe"),
            ("Firefox Private Browsing", r"C:\Program Files\Mozilla Firefox\private_browsing.exe"),
            ("Firefox", r"C:\Program Files\Mozilla Firefox\firefox.exe"),
        ];
        assert_eq!(choose("WizTree", &menu).as_deref(), Some("WizTree"));
        assert_eq!(choose("winrar", &menu).as_deref(), Some("WinRAR"));
        assert_eq!(choose("firefox", &menu).as_deref(), Some("Firefox"));
        assert_eq!(choose("firefox app", &menu).as_deref(), Some("Firefox"));
        assert_eq!(choose("uninstall wiztree", &menu), None);
        assert_eq!(choose("WinRAR help", &menu).as_deref(), Some("WinRAR help"));
        assert_eq!(choose("WizTree", &menu[..1]), None);
        assert_eq!(choose("WinRAR", &menu[2..3]), None);
    }

    #[test]
    fn exact_then_prefix_then_word_then_part_and_the_shortest_wins() {
        let all = [
            ("Extraordinary", ""),
            ("My Ordin Tool", ""),
            ("Ordinary Things", ""),
            ("Ordinal", ""),
            ("Ordin", ""),
        ];
        assert_eq!(choose("ordin", &all).as_deref(), Some("Ordin"));
        assert_eq!(choose("ordin", &all[..4]).as_deref(), Some("Ordinal"));
        assert_eq!(choose("ordin", &all[..2]).as_deref(), Some("My Ordin Tool"));
        assert_eq!(choose("ordin", &all[..1]).as_deref(), Some("Extraordinary"));
        assert_eq!(choose("obs", &[("Obsidian", ""), ("OBS Studio", ""), ("My OBS", "")]).as_deref(), Some("OBS Studio"));
        assert_eq!(choose("nothing", &all), None);
        assert_eq!(choose("", &all), None);
    }

    #[test]
    fn the_word_app_is_only_dropped_at_the_end() {
        let menu = [("EA app Updater", ""), ("EA", ""), ("Modrinth App", ""), ("Apple Music", "")];
        assert_eq!(choose("ea app", &menu).as_deref(), Some("EA"));
        assert_eq!(choose("Modrinth App", &menu).as_deref(), Some("Modrinth App"));
        assert_eq!(choose("apple music", &menu).as_deref(), Some("Apple Music"));
        assert_eq!(without_app_word("app"), "app");
        assert_eq!(without_app_word("whatsapp"), "whatsapp");
    }

    #[test]
    fn no_app_is_recognised_in_other_languages_and_by_its_target() {
        for name in [
            "Deinstaliraj Viber", "Désinstaller VLC", "Deinstallieren", "Un-install Antares", "Odinstaluj GIMP",
            "Удалить WinRAR", "卸载微信", "Desinstalar Steam",
        ] {
            assert_eq!(kind_of(name, &Target::default()), Kind::Uninstaller, "{}", name);
        }
        for name in ["Pomoć", "Hilfe", "Help&Support", "Read-Me", "What's New", "Git Release Notes", "Nápověda", "Справка"] {
            assert_eq!(kind_of(name, &Target::default()), Kind::Document, "{}", name);
        }
        // Nothing in these names gives them away.
        assert_eq!(kind_of("VODKA", &target(r"C:\VODKA\unins001.exe")), Kind::Uninstaller);
        assert_eq!(kind_of("VODKA", &target(r"C:\VODKA\vodka-uninstall.exe")), Kind::Uninstaller);
        let squirrel = Target { path: r"C:\x\Update.exe".into(), args: "--uninstall".into() };
        assert_eq!(kind_of("VODKA", &squirrel), Kind::Uninstaller);
        let msi = Target { path: r"%windir%\System32\msiexec.exe".into(), args: "/x {123}".into() };
        assert_eq!(kind_of("VODKA", &msi), Kind::Uninstaller);
        for file in ["a.chm", "liesmich.txt", "home.url", "index.html"] {
            assert_eq!(kind_of("VODKA", &target(&format!(r"C:\VODKA\{}", file))), Kind::Document, "{}", file);
        }
        let site = Target { path: r"C:\Windows\explorer.exe".into(), args: "https://example.com".into() };
        assert_eq!(kind_of("VODKA", &site), Kind::Document);
    }

    #[test]
    fn programs_that_remove_other_programs_are_apps() {
        let menu = [
            ("Uninstall Revo Uninstaller Pro", r"C:\Revo\unins000.exe"),
            ("Revo Uninstaller Pro Help", r"C:\Revo\Revo Uninstaller Pro Help.pdf"),
            ("Revo Uninstaller Pro", r"C:\Revo\RevoUninPro.exe"),
            ("Uninstall BCUninstaller", r"C:\BCU\unins000.exe"),
            ("BCUninstaller", r"C:\BCU\BCUninstaller.exe"),
        ];
        assert_eq!(choose("revo", &menu).as_deref(), Some("Revo Uninstaller Pro"));
        assert_eq!(choose("revo uninstaller pro", &menu).as_deref(), Some("Revo Uninstaller Pro"));
        assert_eq!(choose("bcuninstaller", &menu).as_deref(), Some("BCUninstaller"));
        assert_eq!(choose("revo uninstaller pro help", &menu).as_deref(), Some("Revo Uninstaller Pro Help"));
        assert_eq!(choose("uninstall", &menu[..1]), None);
        let foo = [("Foo Uninstaller", r"C:\Foo\FooUninstaller.exe")];
        assert_eq!(choose("foo", &foo), None);
        assert_eq!(choose("foo uninstaller", &foo).as_deref(), Some("Foo Uninstaller"));
        assert_eq!(kind_of("Remote Desktop", &target(r"C:\Windows\System32\mstsc.exe")), Kind::App);
        assert_eq!(kind_of("Update", &target(r"C:\Steam\steam.exe")), Kind::App);
    }

    #[test]
    fn a_link_file_tells_its_target() {
        let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        let header = |flags: u32| {
            let mut b = vec![0u8; 0x4C];
            b[0] = 0x4C;
            b[20..24].copy_from_slice(&flags.to_le_bytes());
            b
        };
        let string = |s: &str| {
            let mut b = (s.encode_utf16().count() as u16).to_le_bytes().to_vec();
            b.extend(wide(s));
            b
        };

        // Item list, a local path, then name and arguments.
        let mut b = header(0x01 | 0x02 | 0x04 | 0x20 | 0x80);
        b.extend([3, 0, 9, 9, 9]);
        let local = b"C:\\VODKA\\unins000.exe\0\0";
        b.extend((0x1C + local.len() as u32).to_le_bytes());
        for v in [0x1Cu32, 1, 0, 0x1C, 0, 0x1C + local.len() as u32 - 1] {
            b.extend(v.to_le_bytes());
        }
        b.extend(local);
        b.extend(string("a comment"));
        b.extend(string("/silent"));
        let read = parse_lnk(&b).unwrap();
        assert_eq!(read, Target { path: "C:\\VODKA\\unins000.exe".into(), args: "/silent".into() });

        // Only a path with variables.
        let mut b = header(0x80);
        b.extend(0x314u32.to_le_bytes());
        b.extend(0xA000_0001u32.to_le_bytes());
        let mut block = vec![0u8; 0x314 - 8];
        let text = wide("%windir%\\hh.exe");
        block[260..260 + text.len()].copy_from_slice(&text);
        b.extend(block);
        assert_eq!(parse_lnk(&b).unwrap().path, "%windir%\\hh.exe");

        // Cut off anywhere, it must not panic.
        for end in 0..b.len() {
            let _ = parse_lnk(&b[..end]);
        }
        assert_eq!(parse_lnk(b"not a link"), None);
    }
}
