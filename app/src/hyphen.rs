//! Pure-Rust English hyphenation helper for Print Preview and PDF layout.
//!
//! Uses a curated exception table for common words paired with prefix/suffix
//! rules and English VC-CV / V-CV syllabification while keeping consonant
//! digraphs and onset clusters intact (Bringhurst §2.4.1).

/// Minimum word length eligible for automatic hyphenation.
const MIN_WORD_LEN: usize = 6;
/// Minimum characters kept before the hyphen.
const LEFT_MIN: usize = 2;
/// Minimum characters kept after the hyphen.
const RIGHT_MIN: usize = 3;

/// Curated hyphenation exceptions for common words where heuristic syllable
/// boundaries tend to mis-split. Hyphens mark valid break points.
const EXCEPTIONS: &[&str] = &[
    "a-bil-i-ty",
    "ac-cept-a-ble",
    "ac-ces-si-ble",
    "ac-com-plish",
    "ac-cord-ing",
    "ac-count-ing",
    "ac-cu-rate",
    "ac-knowl-edge",
    "ac-tiv-i-ty",
    "ad-di-tion",
    "ad-di-tion-al",
    "ad-min-is-ter",
    "ad-van-tage",
    "ad-ven-ture",
    "al-go-rithm",
    "al-to-geth-er",
    "a-nal-y-sis",
    "an-a-lyze",
    "an-oth-er",
    "ap-pli-ca-tion",
    "ap-pre-ci-ate",
    "ap-pro-pri-ate",
    "ar-chi-tec-ture",
    "ar-gu-ment",
    "ar-range-ment",
    "as-so-ci-ate",
    "at-ten-tion",
    "at-tri-bute",
    "au-thor-i-ty",
    "au-to-mat-ic",
    "a-vail-a-ble",
    "back-ground",
    "beau-ti-ful",
    "be-cause",
    "be-gin-ning",
    "be-hav-ior",
    "be-lieve",
    "ben-e-fit",
    "be-tween",
    "busi-ness",
    "cal-en-dar",
    "ca-pa-bil-i-ty",
    "cat-e-go-ry",
    "cer-tain-ly",
    "chal-lenge",
    "char-ac-ter",
    "col-lab-o-rate",
    "col-lec-tion",
    "com-fort-a-ble",
    "com-mit-ment",
    "com-mu-ni-ca-tion",
    "com-pa-ny",
    "com-pat-i-bil-i-ty",
    "com-pat-i-ble",
    "com-pli-cat-ed",
    "com-po-nent",
    "com-put-er",
    "con-di-tion",
    "con-fig-u-ra-tion",
    "con-nec-tion",
    "con-sid-er",
    "con-sis-tent",
    "con-tin-ue",
    "con-tri-bu-tion",
    "con-ver-sa-tion",
    "co-op-er-a-tion",
    "cor-re-spond",
    "cre-a-tive",
    "de-ci-sion",
    "def-i-ni-tion",
    "de-part-ment",
    "de-pend-ing",
    "de-scrip-tion",
    "de-vel-op",
    "de-vel-op-ment",
    "dic-tio-nar-y",
    "dif-fer-ence",
    "dif-fer-ent",
    "dif-fi-cult",
    "di-rec-to-ry",
    "dis-tri-bu-tion",
    "doc-u-ment",
    "doc-u-men-ta-tion",
    "ed-u-ca-tion",
    "ef-fec-tive",
    "ef-fi-cient",
    "el-e-ment",
    "em-pha-size",
    "en-gi-neer",
    "e-nough",
    "en-vi-ron-ment",
    "es-pe-cial-ly",
    "es-tab-lish",
    "ev-ery-thing",
    "ex-am-ple",
    "ex-cel-lent",
    "ex-cep-tion",
    "ex-e-cute",
    "ex-pe-ri-ence",
    "ex-pla-na-tion",
    "ex-pres-sion",
    "fa-mil-iar",
    "fig-ure",
    "for-mat-ting",
    "foun-da-tion",
    "freq-uent-ly",
    "func-tion-al",
    "gen-er-al",
    "gen-er-ate",
    "gov-ern-ment",
    "hand-writ-ten",
    "his-to-ry",
    "how-ev-er",
    "hy-phen-a-tion",
    "i-den-ti-fy",
    "il-lus-trate",
    "im-me-di-ate",
    "im-ple-ment",
    "im-ple-men-ta-tion",
    "im-por-tant",
    "im-prove-ment",
    "in-clude",
    "in-di-vid-u-al",
    "in-for-ma-tion",
    "in-fra-struc-ture",
    "in-i-tial",
    "in-stal-la-tion",
    "in-struc-tion",
    "in-te-grate",
    "in-tel-li-gent",
    "in-ter-est-ing",
    "in-ter-face",
    "in-ter-na-tion-al",
    "in-tro-duce",
    "in-tro-duc-tion",
    "in-ves-ti-gate",
    "jus-ti-fi-ca-tion",
    "jus-ti-fied",
    "knowl-edge",
    "lan-guage",
    "li-brar-y",
    "lit-er-a-ture",
    "main-te-nance",
    "man-age-ment",
    "man-u-script",
    "ma-te-ri-al",
    "meas-ure-ment",
    "mech-a-nism",
    "mem-o-ry",
    "mes-sage",
    "nec-es-sar-y",
    "news-pa-per",
    "no-ta-tion",
    "num-ber-ing",
    "ob-ser-va-tion",
    "op-er-at-ing",
    "op-er-a-tion",
    "op-por-tu-ni-ty",
    "op-tion-al",
    "or-ga-ni-za-tion",
    "o-rig-i-nal",
    "out-line",
    "pag-i-na-tion",
    "par-a-graph",
    "par-tic-u-lar",
    "per-for-mance",
    "per-ma-nent",
    "per-son-al",
    "phil-o-soph-i-cal",
    "po-si-tion",
    "pos-si-ble",
    "prac-ti-cal",
    "pre-fer-ence",
    "prep-a-ra-tion",
    "pres-ent",
    "pre-sen-ta-tion",
    "pre-vi-ous",
    "prin-ci-ple",
    "prob-a-bly",
    "pro-ce-dure",
    "pro-cess-ing",
    "pro-duc-tion",
    "pro-fes-sion-al",
    "pro-gram-ming",
    "pro-ject",
    "prop-er-ty",
    "pro-por-tion-al",
    "pro-tec-tion",
    "pub-li-ca-tion",
    "punc-tu-a-tion",
    "pur-pose",
    "qual-i-ty",
    "ques-tion",
    "read-a-bil-i-ty",
    "rec-og-nize",
    "rec-om-mend",
    "rec-tan-gle",
    "ref-er-ence",
    "re-la-tion-ship",
    "rem-em-ber",
    "rep-re-sent",
    "re-quire-ment",
    "re-spon-si-ble",
    "sched-ule",
    "sec-tion",
    "se-cu-ri-ty",
    "se-lec-tion",
    "sen-tence",
    "sep-a-rate",
    "se-quence",
    "ser-vice",
    "sev-er-al",
    "sig-nif-i-cant",
    "sim-i-lar",
    "sit-u-a-tion",
    "soft-ware",
    "so-lu-tion",
    "some-thing",
    "spe-cif-ic",
    "stan-dard",
    "state-ment",
    "strat-e-gy",
    "struc-ture",
    "sub-se-quent",
    "suc-cess-ful",
    "sug-ges-tion",
    "sum-ma-ry",
    "sup-port-ed",
    "syl-la-ble",
    "sys-tem-at-ic",
    "tech-ni-cal",
    "tech-nol-o-gy",
    "tem-plate",
    "tem-po-rar-y",
    "the-sau-rus",
    "to-geth-er",
    "tra-di-tion-al",
    "trans-la-tion",
    "ty-pog-ra-pher",
    "ty-pog-ra-phy",
    "un-der-line",
    "un-der-stand",
    "un-der-stand-ing",
    "un-for-tu-nate-ly",
    "u-ni-ver-sal",
    "var-i-a-tion",
    "ver-ti-cal",
    "vol-ume",
    "won-der-ful",
];

const PREFIXES: &[&str] = &[
    "counter", "inter", "super", "trans", "under", "multi", "micro", "macro", "over", "anti",
    "auto", "semi", "non", "sub", "dis", "mis", "pre", "un", "re",
];

const SUFFIXES: &[&str] = &[
    "tion", "sion", "ment", "ness", "less", "able", "ible", "ical", "ally", "ship", "ward",
    "ware", "graph", "logy", "ance", "ence", "ful", "ing", "ize", "ise", "ity", "ive", "ous",
];

const ONSETS_3: &[&str] = &["spr", "spl", "scr", "shr", "thr", "sch", "str"];

const ONSETS_2: &[&str] = &[
    "ch", "sh", "th", "ph", "wh", "gh", "ck", "qu", "ng", "bl", "br", "cl", "cr", "dr", "fl",
    "fr", "gl", "gr", "pl", "pr", "sc", "sk", "sl", "sm", "sn", "sp", "st", "sw", "tr", "tw",
    "wr", "kn", "gn",
];

fn is_vowel(ch: char) -> bool {
    matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
}

fn is_onset_cluster(cluster: &[char]) -> bool {
    match cluster.len() {
        1 => true,
        2 => {
            let s: String = cluster.iter().collect();
            ONSETS_2.contains(&s.as_str())
        }
        3 => {
            let s: String = cluster.iter().collect();
            ONSETS_3.contains(&s.as_str())
        }
        _ => false,
    }
}

fn lookup_exception(lower: &str) -> Option<Vec<usize>> {
    for &entry in EXCEPTIONS {
        let mut plain = String::with_capacity(entry.len());
        let mut breaks = Vec::new();
        let mut count = 0usize;
        for ch in entry.chars() {
            if ch == '-' {
                breaks.push(count);
            } else {
                plain.push(ch);
                count += 1;
            }
        }
        if plain == lower {
            return Some(
                breaks
                    .into_iter()
                    .filter(|&b| b >= LEFT_MIN && count.saturating_sub(b) >= RIGHT_MIN)
                    .collect(),
            );
        }
    }
    None
}

fn push_break(out: &mut Vec<usize>, pos: usize, len: usize) {
    if pos >= LEFT_MIN && len.saturating_sub(pos) >= RIGHT_MIN && !out.contains(&pos) {
        out.push(pos);
    }
}

/// Returns sorted character-offset positions inside `word` where a hyphen
/// break is permitted. Returns an empty vector for short words, words with
/// digits or non-alphabetic characters, and ALL-CAPS acronyms.
pub fn hyphenate_word(word: &str) -> Vec<usize> {
    let chars: Vec<char> = word.chars().collect();
    let len = chars.len();
    if len < MIN_WORD_LEN {
        return Vec::new();
    }
    if !chars.iter().all(|c| c.is_alphabetic()) {
        return Vec::new();
    }
    // Never hyphenate ALL-CAPS words / acronyms.
    if chars.iter().all(|c| c.is_uppercase()) {
        return Vec::new();
    }

    let lower: String = word.to_lowercase();
    if let Some(exc) = lookup_exception(&lower) {
        return exc;
    }

    let lchars: Vec<char> = lower.chars().collect();
    let n = lchars.len();
    let mut breaks: Vec<usize> = Vec::new();

    // Limit heuristic scanning to the stem between recognized prefix/suffix boundaries
    // so morphological splits stay clean and intact.
    let mut stem_start = 0usize;
    for &pre in PREFIXES {
        let plen = pre.chars().count();
        if n > plen + RIGHT_MIN && lower.starts_with(pre) {
            let next_ch = lchars[plen];
            // Avoid awkward breaks like "re-a..." or "un-i..." unless long enough;
            // still split clean consonant boundaries and double-vowel prefixes.
            let prev_ch = lchars[plen - 1];
            let clean = !is_vowel(prev_ch) || !is_vowel(next_ch) || plen >= 4 || n >= plen + 4;
            if clean {
                push_break(&mut breaks, plen, n);
                stem_start = plen;
                break;
            }
        }
    }

    let mut stem_end = n;
    for &suf in SUFFIXES {
        let slen = suf.chars().count();
        if n > stem_start + slen + 1 && lower.ends_with(suf) {
            let pos = n - slen;
            if pos >= stem_start + 2 {
                // For "-ing", keep a doubled consonant separated ("run-ning").
                if suf == "ing" && pos >= 2 && lchars[pos - 1] == lchars[pos - 2] && !is_vowel(lchars[pos - 1]) {
                    push_break(&mut breaks, pos - 1, n);
                    stem_end = pos - 1;
                } else {
                    push_break(&mut breaks, pos, n);
                    stem_end = pos;
                }
                break;
            }
        }
    }

    // Syllable scan inside the stem: split V-C+-V while keeping digraphs and onset clusters intact.
    let mut i = stem_start;
    while i < stem_end {
        if !is_vowel(lchars[i]) {
            i += 1;
            continue;
        }
        // Advance past contiguous vowel cluster.
        while i < stem_end && is_vowel(lchars[i]) {
            i += 1;
        }
        let cons_start = i;
        while i < stem_end && !is_vowel(lchars[i]) {
            i += 1;
        }
        let cons_end = i;
        if cons_end >= stem_end || cons_end == cons_start {
            continue;
        }
        // Avoid splitting before a silent trailing 'e' (e.g. "ma-ke" / "ta-ble" handled carefully).
        if cons_end == n - 1 && lchars[cons_end] == 'e' {
            continue;
        }
        let cons_len = cons_end - cons_start;
        let split = match cons_len {
            1 => {
                // V-CV: split before the consonant when there are at least 2 chars before
                // and a real vowel follows.
                cons_start
            }
            2 => {
                let cluster = &lchars[cons_start..cons_end];
                if cluster[0] == cluster[1] {
                    // Doubled consonant: split between ("bet-ter", "com-mit").
                    cons_start + 1
                } else if is_onset_cluster(cluster) {
                    // Protect digraphs/onsets ("no-thing", "ta-ble", "ma-chine").
                    cons_start
                } else {
                    // Classic VC-CV split ("doc-tor", "mar-ket").
                    cons_start + 1
                }
            }
            3 => {
                // Try keeping a valid 2-char onset on the right ("con-trol", "ex-plain").
                if is_onset_cluster(&lchars[cons_start + 1..cons_end]) {
                    cons_start + 1
                } else if is_onset_cluster(&lchars[cons_start..cons_start + 2]) {
                    cons_start + 2
                } else {
                    cons_start + 1
                }
            }
            _ => {
                // 4+ consonants: keep up to a 3-char onset on the right if valid.
                if is_onset_cluster(&lchars[cons_end - 3..cons_end]) {
                    cons_end - 3
                } else if is_onset_cluster(&lchars[cons_end - 2..cons_end]) {
                    cons_end - 2
                } else {
                    cons_start + 2
                }
            }
        };
        // Avoid splitting inside a protected 2-char digraph anywhere.
        if split > 0 && split < n {
            let pair = [lchars[split - 1], lchars[split]];
            let pair_s: String = pair.iter().collect();
            if matches!(pair_s.as_str(), "ch" | "sh" | "th" | "ph" | "wh" | "gh" | "ck" | "qu") {
                continue;
            }
        }
        push_break(&mut breaks, split, n);
    }

    breaks.sort_unstable();
    breaks.dedup();
    breaks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hyphenated(word: &str) -> String {
        let breaks = hyphenate_word(word);
        let chars: Vec<char> = word.chars().collect();
        let mut out = String::new();
        for (i, ch) in chars.iter().enumerate() {
            if breaks.contains(&i) {
                out.push('-');
            }
            out.push(*ch);
        }
        out
    }

    #[test]
    fn exceptions_and_common_words() {
        let cases = [
            ("document", "doc-u-ment"),
            ("paragraph", "par-a-graph"),
            ("typography", "ty-pog-ra-phy"),
            ("hyphenation", "hy-phen-a-tion"),
            ("justification", "jus-ti-fi-ca-tion"),
            ("project", "pro-ject"),
            ("present", "pres-ent"),
            ("computer", "com-puter"),
            ("information", "in-for-ma-tion"),
            ("example", "ex-am-ple"),
            ("possible", "pos-si-ble"),
            ("important", "im-por-tant"),
            ("different", "dif-fer-ent"),
            ("environment", "en-vi-ron-ment"),
            ("individual", "in-di-vid-ual"),
            ("organization", "or-ga-ni-za-tion"),
            ("architecture", "ar-chi-tec-ture"),
            ("configuration", "con-fig-u-ra-tion"),
            ("performance", "per-for-mance"),
            ("compatibility", "com-pat-i-bil-ity"),
            ("understanding", "un-der-stand-ing"),
            ("international", "in-ter-na-tional"),
            ("development", "de-vel-op-ment"),
            ("documentation", "doc-u-men-ta-tion"),
            ("background", "back-ground"),
        ];
        for (word, expected) in cases {
            assert_eq!(hyphenated(word), expected, "word: {word}");
        }
    }

    #[test]
    fn rejects_short_caps_digits_and_punctuation() {
        assert!(hyphenate_word("short").is_empty());
        assert!(hyphenate_word("a").is_empty());
        assert!(hyphenate_word("DOCPERFECT").is_empty());
        assert!(hyphenate_word("UNESCO").is_empty());
        assert!(hyphenate_word("word2026").is_empty());
        assert!(hyphenate_word("well-known").is_empty());
        assert!(hyphenate_word("don't").is_empty());
    }

    #[test]
    fn respects_min_sides_and_digraphs() {
        let words = [
            "catching",
            "matching",
            "fetching",
            "something",
            "nothing",
            "graphics",
            "whispering",
            "threshold",
            "uncomfortable",
            "reconstruction",
            "representation",
            "acknowledgement",
            "running",
            "stopping",
            "printing",
            "publishing",
        ];
        for w in words {
            let chars: Vec<char> = w.chars().collect();
            let breaks = hyphenate_word(w);
            for &b in &breaks {
                assert!(b >= LEFT_MIN, "{w}: break {b} < LEFT_MIN");
                assert!(chars.len() - b >= RIGHT_MIN, "{w}: break {b} too close to end");
                let pair: String = [chars[b - 1], chars[b]].iter().collect();
                assert!(
                    !matches!(pair.as_str(), "ch" | "sh" | "th" | "ph" | "wh" | "gh" | "ck" | "qu"),
                    "{w}: split inside digraph {pair}"
                );
            }
        }
    }

    #[test]
    fn morphology_splits_unlisted_words() {
        assert!(hyphenate_word("unreadable").contains(&2));
        assert!(hyphenate_word("subsurface").contains(&3));
        assert!(hyphenate_word("reformatting").contains(&2));
        assert!(hyphenate_word("boldness").contains(&4));
        assert!(hyphenate_word("darkness").contains(&4));
        assert!(hyphenate_word("movement").contains(&4));
        assert!(hyphenate_word("running").contains(&3));
    }
}
