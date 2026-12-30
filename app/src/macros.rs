//! Keystroke macros: record text, keys and menu commands, save them as plain
//! text files in the settings folder, and replay them.

use eframe::egui::Key;
use std::path::{Path, PathBuf};

pub const MACRO_EXT: &str = "mac";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MacroEvent {
    Text(String),
    Paste(String),
    Key {
        key: String,
        ctrl: bool,
        shift: bool,
        alt: bool,
    },
    Command(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Macro {
    pub name: String,
    pub events: Vec<MacroEvent>,
}

pub fn key_name(key: Key) -> String {
    format!("{key:?}")
}

/// True for ordinary character keys whose text arrives through egui's Text
/// event; recording only the text keeps macro files small and readable.
pub fn key_produces_text(key: Key) -> bool {
    matches!(
        key,
        Key::A
            | Key::B
            | Key::C
            | Key::D
            | Key::E
            | Key::F
            | Key::G
            | Key::H
            | Key::I
            | Key::J
            | Key::K
            | Key::L
            | Key::M
            | Key::N
            | Key::O
            | Key::P
            | Key::Q
            | Key::R
            | Key::S
            | Key::T
            | Key::U
            | Key::V
            | Key::W
            | Key::X
            | Key::Y
            | Key::Z
            | Key::Num0
            | Key::Num1
            | Key::Num2
            | Key::Num3
            | Key::Num4
            | Key::Num5
            | Key::Num6
            | Key::Num7
            | Key::Num8
            | Key::Num9
            | Key::Space
            | Key::Colon
            | Key::Comma
            | Key::Minus
            | Key::Period
            | Key::Plus
            | Key::Equals
            | Key::Semicolon
            | Key::OpenBracket
            | Key::CloseBracket
            | Key::OpenCurlyBracket
            | Key::CloseCurlyBracket
            | Key::Backtick
            | Key::Backslash
            | Key::Slash
            | Key::Pipe
            | Key::Questionmark
            | Key::Exclamationmark
            | Key::Quote
    )
}

pub fn key_from_name(name: &str) -> Option<Key> {
    Key::ALL
        .iter()
        .copied()
        .find(|k| format!("{k:?}") == name)
}

/// Turns a user-entered macro name into a safe filename stem.
pub fn sanitize_name(name: &str) -> Option<String> {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').trim().to_string();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.chars().take(48).collect())
    }
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

pub fn format_macro(record: &Macro) -> String {
    let mut out = String::from("#DOCPERFECT-MACRO 1\n");
    out.push_str(&format!("name={}\n", escape(&record.name)));
    for event in &record.events {
        match event {
            MacroEvent::Text(t) => out.push_str(&format!("T {}\n", escape(t))),
            MacroEvent::Paste(t) => out.push_str(&format!("P {}\n", escape(t))),
            MacroEvent::Key {
                key,
                ctrl,
                shift,
                alt,
            } => {
                let mut mods = String::new();
                if *ctrl {
                    mods.push('c');
                }
                if *shift {
                    mods.push('s');
                }
                if *alt {
                    mods.push('a');
                }
                if mods.is_empty() {
                    mods.push('-');
                }
                out.push_str(&format!("K {} {}\n", mods, escape(key)));
            }
            MacroEvent::Command(title) => out.push_str(&format!("M {}\n", escape(title))),
        }
    }
    out
}

pub fn parse_macro(text: &str) -> Option<Macro> {
    let mut record = Macro::default();
    let mut saw_header = false;
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            if line.starts_with("#DOCPERFECT-MACRO") {
                saw_header = true;
            }
            continue;
        }
        if let Some(name) = line.strip_prefix("name=") {
            record.name = unescape(name);
            continue;
        }
        if let Some(rest) = line.strip_prefix("T ") {
            record.events.push(MacroEvent::Text(unescape(rest)));
        } else if let Some(rest) = line.strip_prefix("P ") {
            record.events.push(MacroEvent::Paste(unescape(rest)));
        } else if let Some(rest) = line.strip_prefix("K ") {
            let (mods, key) = rest.split_once(' ')?;
            record.events.push(MacroEvent::Key {
                key: unescape(key),
                ctrl: mods.contains('c'),
                shift: mods.contains('s'),
                alt: mods.contains('a'),
            });
        } else if let Some(rest) = line.strip_prefix("M ") {
            record.events.push(MacroEvent::Command(unescape(rest)));
        }
    }
    if !saw_header {
        return None;
    }
    Some(record)
}

pub fn macro_dir(cfg_dir: &Path) -> PathBuf {
    cfg_dir.join("macros")
}

pub fn macro_path(cfg_dir: &Path, name: &str) -> Option<PathBuf> {
    let safe = sanitize_name(name)?;
    Some(macro_dir(cfg_dir).join(format!("{safe}.{MACRO_EXT}")))
}

pub fn save_macro(cfg_dir: &Path, record: &Macro) -> Result<PathBuf, String> {
    let path = macro_path(cfg_dir, &record.name).ok_or_else(|| "Macro name is empty".to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Could not create macro folder: {e}"))?;
    }
    let mut to_write = record.clone();
    to_write.name = sanitize_name(&record.name).unwrap_or_else(|| "Macro".to_string());
    std::fs::write(&path, format_macro(&to_write))
        .map_err(|e| format!("Could not save macro: {e}"))?;
    Ok(path)
}

pub fn load_macro(cfg_dir: &Path, name: &str) -> Option<Macro> {
    let path = macro_path(cfg_dir, name)?;
    let text = std::fs::read_to_string(path).ok()?;
    let mut record = parse_macro(&text)?;
    if record.name.trim().is_empty() {
        record.name = sanitize_name(name).unwrap_or_else(|| "Macro".to_string());
    }
    Some(record)
}

pub fn list_macros(cfg_dir: &Path) -> Vec<String> {
    let dir = macro_dir(cfg_dir);
    let mut names = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some(MACRO_EXT) {
                continue;
            }
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                names.push(stem.to_string());
            }
        }
    }
    names.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    names
}

pub fn delete_macro(cfg_dir: &Path, name: &str) -> bool {
    let Some(path) = macro_path(cfg_dir, name) else {
        return false;
    };
    std::fs::remove_file(path).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_round_trip_preserves_text_keys_and_commands() {
        let record = Macro {
            name: "Letter Head".to_string(),
            events: vec![
                MacroEvent::Text("Hello,\nworld!\t\\".to_string()),
                MacroEvent::Key {
                    key: "Enter".to_string(),
                    ctrl: false,
                    shift: true,
                    alt: false,
                },
                MacroEvent::Key {
                    key: "F10".to_string(),
                    ctrl: true,
                    shift: false,
                    alt: true,
                },
                MacroEvent::Command("Page Setup...".to_string()),
                MacroEvent::Paste("Pasted text".to_string()),
            ],
        };
        let text = format_macro(&record);
        let parsed = parse_macro(&text).expect("parse");
        assert_eq!(parsed, record);
        assert!(parse_macro("not a macro").is_none());
    }

    #[test]
    fn macro_names_are_sanitized_and_validate_keys() {
        assert_eq!(sanitize_name("  my:macro/1  ").as_deref(), Some("my_macro_1"));
        assert_eq!(sanitize_name("   "), None);
        assert_eq!(key_from_name(&key_name(Key::ArrowLeft)), Some(Key::ArrowLeft));
        assert_eq!(key_from_name(&key_name(Key::F10)), Some(Key::F10));
        assert_eq!(key_from_name("NotAKey"), None);
    }

    #[test]
    fn macros_save_list_load_and_delete_in_settings_folder() {
        let dir = std::env::temp_dir().join(format!(
            "docperfect-macro-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let record = Macro {
            name: "Test Macro".to_string(),
            events: vec![MacroEvent::Text("abc".into())],
        };
        save_macro(&dir, &record).unwrap();
        assert_eq!(list_macros(&dir), vec!["Test Macro".to_string()]);
        assert_eq!(load_macro(&dir, "Test Macro"), Some(record));
        assert!(delete_macro(&dir, "Test Macro"));
        assert!(list_macros(&dir).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
