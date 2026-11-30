//! Spelling dictionary, suggestions and a small thesaurus.

use crate::model::{Ch, Doc};
use std::collections::HashSet;
use std::path::Path;

pub struct Dictionary {
    words: HashSet<String>,
    ordered: Vec<String>,
    user: HashSet<String>,
    user_path: Option<std::path::PathBuf>,
}

#[derive(Clone, Debug)]
pub struct Miss {
    pub p: usize,
    pub row: usize,
    pub col: usize,
    pub start: usize,
    pub end: usize,
    pub word: String,
}

impl Dictionary {
    pub fn load(user_path: Option<std::path::PathBuf>) -> Self {
        let raw = include_str!("../assets/words_valid.txt");
        let mut words = HashSet::new();
        for line in raw.lines() {
            let w = line.trim().to_lowercase();
            if w.len() > 1 {
                words.insert(w);
            }
        }
        // The shorter frequency list supplies sensible suggestions.
        let mut ordered = Vec::new();
        for line in include_str!("../assets/words.txt").lines() {
            let w = line.trim().to_lowercase();
            if !w.is_empty() {
                ordered.push(w);
            }
        }
        let mut user = HashSet::new();
        if let Some(path) = &user_path {
            if let Ok(text) = std::fs::read_to_string(path) {
                for line in text.lines() {
                    let w = line.trim().to_lowercase();
                    if !w.is_empty() {
                        user.insert(w);
                    }
                }
            }
        }
        Self {
            words,
            ordered,
            user,
            user_path,
        }
    }

    fn has(&self, w: &str) -> bool {
        self.words.contains(w) || self.user.contains(w)
    }

    pub fn knows(&self, word: &str) -> bool {
        if word.is_empty() {
            return true;
        }
        let lower = word.to_lowercase();
        if self.has(&lower) {
            return true;
        }
        let bare = lower
            .trim_end_matches("'s")
            .trim_end_matches("s'")
            .trim_end_matches('\'');
        if bare != lower && self.has(bare) {
            return true;
        }
        for cand in stems(&lower) {
            if self.has(&cand) {
                return true;
            }
        }
        false
    }

    pub fn add(&mut self, word: &str) {
        let w = word.to_lowercase();
        if w.is_empty() {
            return;
        }
        self.user.insert(w.clone());
        if let Some(path) = &self.user_path {
            let mut existing = std::fs::read_to_string(path).unwrap_or_default();
            if !existing.ends_with('\n') && !existing.is_empty() {
                existing.push('\n');
            }
            existing.push_str(&w);
            existing.push('\n');
            let _ = std::fs::write(path, existing);
        }
    }

    pub fn suggest(&self, word: &str) -> Vec<String> {
        let target = word.to_lowercase();
        let max_dist = if target.len() <= 4 { 2 } else { 2 };
        let mut found: Vec<(usize, usize, String)> = Vec::new();
        for (idx, cand) in self.ordered.iter().enumerate() {
            if cand.len().abs_diff(target.len()) > max_dist {
                continue;
            }
            let d = levenshtein(&target, cand, max_dist);
            if let Some(d) = d {
                found.push((d, idx, cand.clone()));
                if found.len() > 400 {
                    break;
                }
            }
        }
        found.sort_by_key(|(d, idx, _)| (*d, *idx));
        let mut out = Vec::new();
        for (_, _, w) in found {
            if out.len() >= 6 {
                break;
            }
            out.push(w);
        }
        out
    }
}

fn stems(word: &str) -> Vec<String> {
    let mut out = Vec::new();
    let push = |out: &mut Vec<String>, s: &str| {
        if s.len() >= 2 && !out.iter().any(|x| x == s) {
            out.push(s.to_string());
        }
    };
    if let Some(s) = word.strip_suffix("ies") {
        push(&mut out, &format!("{s}y"));
    }
    if let Some(s) = word.strip_suffix("ied") {
        push(&mut out, &format!("{s}y"));
    }
    for suffix in ["ing", "ers", "est", "ed", "es", "er", "ly", "s", "d"] {
        if let Some(s) = word.strip_suffix(suffix) {
            push(&mut out, s);
            let mut chars: Vec<char> = s.chars().collect();
            if chars.len() > 2 {
                let last = chars[chars.len() - 1];
                let prev = chars[chars.len() - 2];
                if last == prev && !"aeiou".contains(last) {
                    chars.pop();
                    let shortened: String = chars.iter().collect();
                    push(&mut out, &shortened);
                }
            }
            if suffix == "ing" || suffix == "ed" {
                push(&mut out, &format!("{s}e"));
            }
        }
    }
    if let Some(s) = word.strip_suffix('s') {
        if let Some(base) = s.strip_suffix('e') {
            push(&mut out, &format!("{base}y"));
        }
    }
    out
}

fn levenshtein(a: &str, b: &str, max: usize) -> Option<usize> {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    let n = a.len();
    let m = b.len();
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=m {
        d[0][j] = j;
    }
    for i in 1..=n {
        let mut row_min = usize::MAX;
        for j in 1..=m {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            let mut v = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            // A swapped pair of letters is one mistake ("teh" -> "the").
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
            row_min = row_min.min(v);
        }
        if row_min > max + 1 {
            return None;
        }
    }
    let dist = d[n][m];
    if dist <= max {
        Some(dist)
    } else {
        None
    }
}

pub fn is_word_char(c: char) -> bool {
    c.is_alphabetic() || c == '\''
}

fn skip_word(word: &str) -> bool {
    if word.chars().count() < 3 {
        return true;
    }
    if word.chars().any(|c| c.is_numeric()) {
        return true;
    }
    // Proper nouns and acronyms are left alone; this avoids flagging names.
    if word.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
        return true;
    }
    if word.chars().all(|c| c == '\'') {
        return true;
    }
    false
}

/// True when a word should be marked: it is an ordinary lower-case word of
/// three or more letters and the dictionary does not know it.
pub fn flags(dict: &Dictionary, word: &str) -> bool {
    let trimmed = word.trim_matches('\'');
    !trimmed.is_empty() && !skip_word(trimmed) && !dict.knows(trimmed)
}

fn scan_chars_for_misses(
    src: &[Ch],
    p: usize,
    row: usize,
    col: usize,
    dict: &Dictionary,
    out: &mut Vec<Miss>,
) {
    let chars: Vec<char> = src.iter().map(|c| c.c).collect();
    let mut i = 0;
    while i < chars.len() {
        if is_word_char(chars[i]) {
            let start = i;
            while i < chars.len() && is_word_char(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let trimmed = word.trim_matches('\'');
            if flags(dict, trimmed) {
                out.push(Miss {
                    p,
                    row,
                    col,
                    start,
                    end: i,
                    word: trimmed.to_string(),
                });
            }
        } else {
            i += 1;
        }
    }
}

pub fn find_misspellings(doc: &Doc, dict: &Dictionary) -> Vec<Miss> {
    let mut out = Vec::new();
    for (pi, para) in doc.paras.iter().enumerate() {
        if let Some(table) = &para.table {
            for (ri, r) in table.rows.iter().enumerate() {
                for (ci, cell) in r.iter().enumerate() {
                    scan_chars_for_misses(&cell.chars, pi, ri, ci, dict, &mut out);
                }
            }
        } else {
            scan_chars_for_misses(&para.chars, pi, 0, 0, dict, &mut out);
        }
    }
    out
}

pub fn user_dict_path(dir: &Path) -> std::path::PathBuf {
    dir.join("userdict.txt")
}

const THESAURUS: &[(&str, &[&str])] = &[
    ("angry", &["cross", "furious", "irate", "annoyed", "enraged"]),
    ("answer", &["reply", "response", "reaction", "retort"]),
    ("ask", &["inquire", "question", "request", "query"]),
    ("begin", &["start", "commence", "open", "launch"]),
    ("big", &["large", "great", "huge", "vast", "substantial"]),
    ("bright", &["clear", "luminous", "vivid", "radiant"]),
    ("build", &["construct", "create", "assemble", "make"]),
    ("calm", &["quiet", "peaceful", "serene", "tranquil"]),
    ("change", &["alter", "modify", "adjust", "transform"]),
    ("choose", &["select", "pick", "elect", "decide"]),
    ("clear", &["plain", "obvious", "evident", "transparent"]),
    ("close", &["shut", "near", "end", "finish"]),
    ("cold", &["chilly", "cool", "freezing", "frigid"]),
    ("come", &["arrive", "approach", "appear", "reach"]),
    ("copy", &["duplicate", "reproduce", "imitate", "replicate"]),
    ("correct", &["right", "accurate", "proper", "exact"]),
    ("create", &["make", "produce", "build", "design"]),
    ("difficult", &["hard", "tough", "challenging", "demanding"]),
    ("easy", &["simple", "effortless", "plain", "straightforward"]),
    ("end", &["finish", "conclude", "stop", "close"]),
    ("fast", &["quick", "rapid", "swift", "speedy"]),
    ("find", &["locate", "discover", "uncover", "detect"]),
    ("give", &["offer", "provide", "supply", "grant"]),
    ("good", &["fine", "excellent", "worthy", "sound"]),
    ("great", &["large", "excellent", "remarkable", "grand"]),
    ("happy", &["glad", "pleased", "cheerful", "delighted"]),
    ("hard", &["difficult", "solid", "tough", "firm"]),
    ("help", &["assist", "aid", "support", "guide"]),
    ("important", &["significant", "vital", "key", "essential"]),
    ("keep", &["retain", "hold", "preserve", "maintain"]),
    ("know", &["understand", "recognize", "realize", "grasp"]),
    ("large", &["big", "huge", "great", "extensive"]),
    ("learn", &["study", "discover", "master", "absorb"]),
    ("little", &["small", "tiny", "slight", "minor"]),
    ("look", &["see", "view", "observe", "watch"]),
    ("make", &["create", "build", "produce", "form"]),
    ("move", &["shift", "transfer", "relocate", "advance"]),
    ("need", &["require", "want", "demand", "lack"]),
    ("new", &["fresh", "modern", "recent", "novel"]),
    ("old", &["ancient", "aged", "former", "vintage"]),
    ("open", &["unlock", "begin", "clear", "accessible"]),
    ("quick", &["fast", "rapid", "swift", "prompt"]),
    ("quiet", &["silent", "calm", "still", "hushed"]),
    ("right", &["correct", "proper", "just", "accurate"]),
    ("run", &["operate", "manage", "race", "flow"]),
    ("say", &["state", "declare", "mention", "express"]),
    ("see", &["observe", "view", "notice", "perceive"]),
    ("show", &["display", "present", "reveal", "demonstrate"]),
    ("small", &["little", "tiny", "minor", "compact"]),
    ("start", &["begin", "commence", "launch", "open"]),
    ("stop", &["halt", "cease", "end", "finish"]),
    ("strong", &["powerful", "sturdy", "robust", "firm"]),
    ("tell", &["inform", "state", "relate", "report"]),
    ("think", &["consider", "believe", "reflect", "suppose"]),
    ("true", &["correct", "accurate", "genuine", "real"]),
    ("use", &["employ", "apply", "utilize", "operate"]),
    ("want", &["desire", "wish", "need", "seek"]),
    ("word", &["term", "expression", "phrase", "name"]),
    ("work", &["labor", "effort", "task", "job"]),
    ("write", &["compose", "draft", "record", "pen"]),
    ("wrong", &["incorrect", "mistaken", "false", "inaccurate"]),
    ("cat", &["feline", "kitty", "tomcat"]),
    ("computer", &["machine", "pc", "workstation", "system"]),
    ("dog", &["canine", "hound", "pup", "mutt"]),
    ("door", &["entrance", "doorway", "gate", "portal"]),
    ("family", &["household", "relatives", "kin", "clan"]),
    ("friend", &["companion", "ally", "pal", "comrade"]),
    ("house", &["home", "dwelling", "residence", "abode"]),
    ("idea", &["notion", "thought", "concept", "plan"]),
    ("letter", &["message", "note", "missive", "epistle"]),
    ("money", &["cash", "funds", "currency", "wealth"]),
    ("paper", &["sheet", "document", "page", "stationery"]),
    ("people", &["persons", "folk", "public", "population"]),
    ("place", &["location", "spot", "site", "position"]),
    ("problem", &["issue", "trouble", "difficulty", "snag"]),
    ("room", &["chamber", "space", "area", "quarters"]),
    ("story", &["tale", "account", "narrative", "yarn"]),
    ("time", &["period", "moment", "era", "occasion"]),
    ("water", &["liquid", "fluid", "aqua", "rain"]),
    ("window", &["pane", "opening", "casement"]),
    ("book", &["volume", "text", "work", "publication"]),
    ("car", &["automobile", "vehicle", "motor", "auto"]),
];

pub fn synonyms(word: &str) -> Vec<String> {
    let w = word.trim().to_lowercase();
    for (head, list) in THESAURUS {
        if *head == w {
            return list.iter().map(|s| s.to_string()).collect();
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_checks_plurals() {
        let d = Dictionary::load(None);
        assert!(d.knows("documents"));
        assert!(d.knows("writing"));
        assert!(!d.knows("documants"));
        assert!(!d.suggest("documants").is_empty());
        assert_eq!(d.suggest("teh").first().map(|s| s.as_str()), Some("the"));
    }

    #[test]
    fn marks_only_ordinary_unknown_words() {
        let d = Dictionary::load(None);
        assert!(flags(&d, "sentance"));
        assert!(flags(&d, "teh"));
        assert!(!flags(&d, "sentence"));
        assert!(!flags(&d, "Sentance"), "capitalised words are names");
        assert!(!flags(&d, "a"), "very short words are left alone");
        assert!(!flags(&d, "1984"), "numbers are not words");
    }
}