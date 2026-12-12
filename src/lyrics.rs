//! MY LYRICS: text the learner pastes in themselves. Nothing here ships with any lyrics; files
//! live in `~/Library/Application Support/Tonic/lyrics/<song-id>.json`, never in the repo.
//!
//! Inline chord markers such as `[Am]` are shown as small red chord labels above the word that
//! follows them, and (when the markers match the song's chord chart) let the player highlight the
//! current line.

use crate::singsongs::{parse_chord, Slot};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct LySec {
    pub name: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Lyrics {
    pub song: String,
    pub sections: Vec<LySec>,
}

impl Lyrics {
    /// An empty set with one box per section name.
    pub fn blank(song: &str, names: &[&str]) -> Lyrics {
        Lyrics { song: song.to_string(), sections: names.iter().map(|n| LySec { name: n.to_string(), text: String::new() }).collect() }
    }

    pub fn is_empty(&self) -> bool {
        self.sections.iter().all(|s| s.text.trim().is_empty())
    }

    pub fn text_for(&self, section: &str) -> &str {
        self.sections.iter().find(|s| s.name == section).map(|s| s.text.as_str()).unwrap_or("")
    }

    /// Keep the learner's text but follow the song's current section list.
    pub fn fitted(&self, names: &[&str]) -> Lyrics {
        let mut out = Lyrics::blank(&self.song, names);
        for s in &mut out.sections {
            s.text = self.text_for(&s.name).to_string();
        }
        out
    }
}

pub fn dir() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join("Library/Application Support/Tonic/lyrics"))
}

fn safe_id(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect()
}

pub fn path_in(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{}.json", safe_id(id)))
}

pub fn save_in(dir: &Path, l: &Lyrics) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let json = serde_json::to_string_pretty(l).map_err(std::io::Error::other)?;
    std::fs::write(path_in(dir, &l.song), json)
}

pub fn load_from(dir: &Path, id: &str) -> Option<Lyrics> {
    let s = std::fs::read_to_string(path_in(dir, id)).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn save(l: &Lyrics) -> std::io::Result<()> {
    match dir() {
        Some(d) => save_in(&d, l),
        None => Ok(()),
    }
}

pub fn load(id: &str) -> Option<Lyrics> {
    load_from(&dir()?, id)
}

// ------------------------------------------------------------------ chord markers

/// A piece of a lyric line: text with an optional chord label to draw above its start.
#[derive(Clone, Debug, PartialEq)]
pub struct Seg {
    pub chord: Option<String>,
    pub text: String,
}

/// Split one line at `[Chord]` markers. A marker applies to the text that follows it.
pub fn parse_line(line: &str) -> Vec<Seg> {
    let mut segs: Vec<Seg> = Vec::new();
    let mut cur = Seg { chord: None, text: String::new() };
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        match rest[open..].find(']') {
            Some(close_rel) => {
                let name = rest[open + 1..open + close_rel].trim();
                cur.text.push_str(&rest[..open]);
                if !name.is_empty() && name.len() <= 8 && !name.contains('[') {
                    if !(cur.chord.is_none() && cur.text.is_empty()) {
                        segs.push(std::mem::replace(&mut cur, Seg { chord: None, text: String::new() }));
                    }
                    cur.chord = Some(name.to_string());
                } else {
                    // not a chord marker: keep the brackets as text
                    cur.text.push_str(&rest[open..open + close_rel + 1]);
                }
                rest = &rest[open + close_rel + 1..];
            }
            None => break,
        }
    }
    cur.text.push_str(rest);
    if cur.chord.is_some() || !cur.text.is_empty() {
        segs.push(cur);
    }
    segs
}

pub fn parse(text: &str) -> Vec<Vec<Seg>> {
    text.lines().map(parse_line).collect()
}

fn norm(sym: &str) -> String {
    parse_chord(sym).map(|c| c.name).unwrap_or_else(|| sym.to_string())
}

/// Which line is current when the chord chart is on `slot` (index into `sect_slots`)?
/// Chord markers are matched in order against the chord changes of the section; the current line
/// is the one holding the latest marker reached. `None` when the text has no usable markers.
pub fn current_line(lines: &[Vec<Seg>], sect_slots: &[&Slot], slot: usize) -> Option<usize> {
    let mut sp = 0usize; // next slot a marker may match
    let mut current = None;
    for (li, line) in lines.iter().enumerate() {
        for seg in line {
            let Some(m) = &seg.chord else { continue };
            let m = norm(m);
            let found = (sp..sect_slots.len()).find(|&i| sect_slots[i].chord.name == m);
            if let Some(i) = found {
                if i <= slot {
                    current = Some(li);
                }
                sp = i + 1;
            }
        }
    }
    current
}

// ------------------------------------------------------------------ splitting a pasted song

/// Result of splitting one pasted block of text into the song's section boxes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Split {
    /// New text per section (same order and length as the names given); empty when nothing landed there.
    pub texts: Vec<String>,
    /// One entry per block found: (label shown to the learner, section index, number of non-empty lines).
    pub blocks: Vec<(String, usize, usize)>,
    /// Small notes such as "Unmatched: Spoken".
    pub notes: Vec<String>,
    /// False when the paste had no section headings at all.
    pub had_headings: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Intro,
    Verse,
    Chorus,
    ChorusB,
    Bridge,
    Hook,
    Outro,
    Interlude,
    Other,
}

/// Is this line a section heading? Returns its kind and the cleaned label.
fn heading(line: &str) -> Option<(Kind, String)> {
    let t = line.trim();
    if t.is_empty() || t.chars().count() > 32 {
        return None;
    }
    let bracketed = (t.starts_with('[') && t.ends_with(']')) || (t.starts_with('(') && t.ends_with(')'));
    let inner = if bracketed { &t[1..t.len() - 1] } else { t };
    let had_colon = inner.trim_end().ends_with(':');
    let label = inner.trim().trim_end_matches(':').trim().to_string();
    if label.is_empty() {
        return None;
    }
    let low = label.to_lowercase().replace('-', " ");
    let mut words = low.split_whitespace();
    let first = words.next()?;
    let rest: Vec<&str> = words.collect();
    let kind = match first {
        "intro" | "introduction" => Some(Kind::Intro),
        "verse" | "antara" | "stanza" => Some(Kind::Verse),
        "chorus" | "refrain" | "sthayi" | "sthai" => Some(Kind::Chorus),
        "prechorus" | "pre" | "postchorus" | "post" => Some(Kind::ChorusB),
        "bridge" => Some(Kind::Bridge),
        "hook" | "mukhda" => Some(Kind::Hook),
        "outro" | "ending" => Some(Kind::Outro),
        "interlude" | "instrumental" | "solo" => Some(Kind::Interlude),
        _ => None,
    };
    if let Some(mut k) = kind {
        // the rest may only be a number, one letter, "x2" or chorus/hook (as in "post chorus")
        let ok = rest.iter().all(|w| {
            w.chars().all(|c| c.is_ascii_digit()) || (w.len() == 1 && w.chars().all(|c| c.is_ascii_alphabetic())) || (w.starts_with('x') && w[1..].chars().all(|c| c.is_ascii_digit()) && w.len() > 1) || *w == "chorus"
        });
        if !ok || rest.len() > 2 {
            return None;
        }
        if k == Kind::Chorus && rest.first().map(|w| *w == "b").unwrap_or(false) {
            k = Kind::ChorusB;
        }
        if first == "pre" && rest.first() != Some(&"chorus") {
            return None;
        }
        if first == "post" && rest.first() != Some(&"chorus") {
            return None;
        }
        return Some((k, label));
    }
    // other bracketed or colon-ended short labels count as unknown headings, but not chord markers
    if (bracketed || had_colon) && parse_chord(&label).is_none() && rest.len() <= 3 {
        return Some((Kind::Other, label));
    }
    None
}

fn find_name(names: &[&str], want: &str) -> Option<usize> {
    names.iter().position(|n| n.eq_ignore_ascii_case(want))
}

fn target_of(kind: Kind, label: &str, names: &[&str]) -> Option<usize> {
    let up = label.to_uppercase();
    if let Some(i) = find_name(names, &up) {
        return Some(i);
    }
    let first_of = |list: &[&str]| list.iter().find_map(|w| find_name(names, w));
    match kind {
        Kind::Intro => first_of(&["INTRO", "FIRST LINE"]),
        Kind::Verse => first_of(&["VERSE"]).or_else(|| names.iter().position(|n| n.to_uppercase().contains("VERSE"))),
        Kind::Chorus => first_of(&["CHORUS"]),
        Kind::ChorusB => first_of(&["CHORUS B", "CHORUS"]),
        Kind::Bridge => first_of(&["BRIDGE"]),
        Kind::Hook => first_of(&["MUKHDA", "CHORUS", "INTRO"]),
        Kind::Outro => first_of(&["OUTRO"]),
        Kind::Interlude => first_of(&["INTERLUDE"]),
        Kind::Other => None,
    }
}

/// Split a pasted song into the given section names. Headings such as `[Chorus]`, `Verse 2:` or
/// `Antara` start a block; text before the first heading goes to the first section; headings with
/// no matching box go to the first section with a note. Blocks for the same section are appended.
pub fn split_sections(text: &str, names: &[&str]) -> Split {
    let mut out = Split { texts: vec![String::new(); names.len()], ..Default::default() };
    if names.is_empty() {
        return out;
    }
    // (label, target, lines)
    let mut blocks: Vec<(String, usize, Vec<String>)> = vec![("START".to_string(), 0, Vec::new())];
    for line in text.lines() {
        if let Some((kind, label)) = heading(line) {
            out.had_headings = true;
            let tgt = match target_of(kind, &label, names) {
                Some(i) => i,
                None => {
                    out.notes.push(format!("Unmatched: {}", label));
                    0
                }
            };
            blocks.push((label, tgt, Vec::new()));
        } else if let Some(b) = blocks.last_mut() {
            b.2.push(line.trim_end().to_string());
        }
    }
    for (label, tgt, lines) in blocks {
        let body = lines.join("\n");
        let body = body.trim_matches('\n').trim();
        let n = body.lines().filter(|l| !l.trim().is_empty()).count();
        if n == 0 {
            continue;
        }
        let dst = &mut out.texts[tgt];
        if !dst.is_empty() {
            dst.push_str("\n\n");
        }
        dst.push_str(body);
        out.blocks.push((label, tgt, n));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(c: Option<&str>, t: &str) -> Seg {
        Seg { chord: c.map(|s| s.to_string()), text: t.to_string() }
    }

    #[test]
    fn markers_attach_to_following_text() {
        assert_eq!(parse_line("[Am]one two [G]three"), vec![seg(Some("Am"), "one two "), seg(Some("G"), "three")]);
        assert_eq!(parse_line("start [C]mid"), vec![seg(None, "start "), seg(Some("C"), "mid")]);
        assert_eq!(parse_line("plain words"), vec![seg(None, "plain words")]);
        assert_eq!(parse_line("[Em][G]x"), vec![seg(Some("Em"), ""), seg(Some("G"), "x")]);
        assert!(parse_line("").is_empty());
    }

    #[test]
    fn odd_brackets_stay_text() {
        assert_eq!(parse_line("see [] here"), vec![seg(None, "see [] here")]);
        assert_eq!(parse_line("a [unclosed"), vec![seg(None, "a [unclosed")]);
        assert_eq!(parse_line("[this is far too long to be a chord] x"), vec![seg(None, "[this is far too long to be a chord] x")]);
        assert_eq!(parse_line("[F#m]x"), vec![seg(Some("F#m"), "x")]);
    }

    #[test]
    fn multi_line_parse() {
        let l = parse("[C]a\n\n[G]b");
        assert_eq!(l.len(), 3);
        assert!(l[1].is_empty());
    }

    #[test]
    fn current_line_follows_markers() {
        let song = crate::singsongs::find("resham").unwrap();
        let slots = song.slots();
        let sect: Vec<&Slot> = slots.iter().filter(|s| song.sections[s.sect].name == "VERSE").collect();
        // VERSE: G | G Am | D G | G | G Am | D G | Am D | D G
        let lines = parse("[G]aaa [Am]bbb\n[D]ccc [G]ddd\n[Am]eee\n[D]fff");
        // first slot (G): line 0
        assert_eq!(current_line(&lines, &sect, 0), Some(0));
        // the Am at slot 2 is on line 0, then D at slot 3 is line 1
        assert_eq!(current_line(&lines, &sect, 2), Some(0));
        assert_eq!(current_line(&lines, &sect, 3), Some(1));
        // the last markers (Am, D) are reached at the final Am D bar
        assert_eq!(current_line(&lines, &sect, sect.len() - 1), Some(3));
        // no markers: no timing
        assert_eq!(current_line(&parse("just words"), &sect, 3), None);
    }

    const NAMES: [&str; 4] = ["INTRO", "VERSE", "CHORUS", "BRIDGE"];

    #[test]
    fn split_basic_headings() {
        let t = "[Intro]\nla la\n\nVerse 1\nline one\nline two\n\nChorus:\nla la la\n\nVERSE 2\nline three\n\nBridge\nlast words";
        let s = split_sections(t, &NAMES);
        assert!(s.had_headings);
        assert_eq!(s.texts[0], "la la");
        assert_eq!(s.texts[1], "line one\nline two\n\nline three");
        assert_eq!(s.texts[2], "la la la");
        assert_eq!(s.texts[3], "last words");
        assert!(s.notes.is_empty());
        assert_eq!(s.blocks.len(), 5);
    }

    #[test]
    fn split_aliases_and_preamble() {
        let names = ["INTRO", "VERSE", "CHORUS", "CHORUS B"];
        let s = split_sections("line zero\nAntara\nline one\nHOOK\nla la\n(Post-Chorus)\nhey hey", &names);
        assert_eq!(s.texts[0], "line zero");
        assert_eq!(s.texts[1], "line one");
        assert_eq!(s.texts[2], "la la");
        assert_eq!(s.texts[3], "hey hey");
        let m = split_sections("Mukhda\nla la", &["FIRST LINE", "MUKHDA"]);
        assert_eq!(m.texts[1], "la la");
        let h = split_sections("Hook\nla la", &["INTRO", "VERSE"]);
        assert_eq!(h.texts[0], "la la");
    }

    #[test]
    fn split_unmatched_and_none() {
        let s = split_sections("[Spoken]\nla la\nOutro\nline one", &NAMES);
        assert_eq!(s.texts[0], "la la\n\nline one");
        assert_eq!(s.notes, vec!["Unmatched: Spoken".to_string(), "Unmatched: Outro".to_string()]);
        let n = split_sections("line one\nline two", &NAMES);
        assert!(!n.had_headings);
        assert_eq!(n.texts[0], "line one\nline two");
        // chord-only lines and ordinary lines are not headings
        let c = split_sections("[Am]\nla la verse\nchorus line here", &NAMES);
        assert!(!c.had_headings);
        assert_eq!(split_sections("", &NAMES).blocks.len(), 0);
    }

    #[test]
    fn save_load_roundtrip_in_temp_dir() {
        let dir = std::env::temp_dir().join(format!("tonic_lyrics_test_{}", std::process::id()));
        let mut l = Lyrics::blank("my-song", &["VERSE", "CHORUS"]);
        l.sections[0].text = "line one\n[Am]line two".to_string();
        l.sections[1].text = "chorus text".to_string();
        save_in(&dir, &l).unwrap();
        assert!(path_in(&dir, "my-song").exists());
        let back = load_from(&dir, "my-song").unwrap();
        assert_eq!(back, l);
        assert_eq!(back.text_for("CHORUS"), "chorus text");
        assert!(load_from(&dir, "nothing").is_none());
        // a changed section list keeps matching text
        let fit = back.fitted(&["CHORUS", "BRIDGE"]);
        assert_eq!(fit.text_for("CHORUS"), "chorus text");
        assert_eq!(fit.text_for("BRIDGE"), "");
        assert!(!fit.is_empty());
        assert!(Lyrics::blank("x", &["A"]).is_empty());
        // ids cannot escape the directory
        assert!(path_in(&dir, "../evil").starts_with(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
