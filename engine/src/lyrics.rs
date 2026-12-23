//! Lyrics file parsing, tag probing, and metadata helpers (port of non-GL `stviz/lyrics.py` + helpers from `stviz/timing.py`).

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;
use serde::Serialize;
use serde_json::Value;

use crate::encode;

pub const STYLES: [&str; 4] = ["karaoke", "highlight", "rise", "cinema"];
pub const LAYOUT: (f64, f64) = (0.15, 0.85);
pub const GAP_CLEAR: f64 = 4.0;
pub const CHECKS: [&str; 3] = ["unheard", "odd", "moved"];

pub const AUTO: &str = "WaveForm, timed automatically";
pub const RULES: i64 = 3;
pub const HAND: &str = "WaveForm, timed by hand";

/// CP1252 mapping for bytes `0x80..=0x9F`.
const CP1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}',
    '\u{008D}', '\u{017D}', '\u{008F}', '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}',
    '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

#[derive(Clone, Debug, PartialEq)]
pub struct Lyric {
    pub t0: f64,
    pub t1: f64,
    pub text: String,
    pub words: Vec<f64>,
    pub timed_words: bool,
    pub end: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EditorLine {
    pub t0: Option<f64>,
    pub text: String,
    pub words: Vec<f64>,
    pub end: Option<f64>,
    pub check: Option<String>,
    pub out: bool,
}

fn tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\[(\d+):(\d{1,2}(?:[.:]\d{1,3})?)\]").expect("valid regex"))
}

fn stamp_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[<\[](\d+):(\d{1,2}(?:[.:]\d{1,3})?)[>\]]").expect("valid regex"))
}

fn meta_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\[([a-zA-Z#]+):(.*)\]\s*$").expect("valid regex"))
}

fn untimed_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\[--:--(?:\.--)?\]").expect("valid regex"))
}

fn section_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let kind = r"(?:intro|verse|pre-?chorus|chorus|hook|bridge|drop|break|breakdown|build|outro|instrumental|interlude|refrain|post-?chorus|solo|end)";
        let pat = format!(
            r#"(?i)^\s*(?:\[\s*{kind}\b[^\]]*\]|[("']?\s*{kind}(?:\s*[-–—.#:]?\s*(?:\d+(?:st|nd|rd|th)?\s*x?|x\s*\d+|[ivx]+|one|two|three|four|repeat|reprise|again|part|final|{kind})\b)*\s*[)"']?|{kind}\b[^:]*:)\s*:?\s*$"#
        );
        Regex::new(&pat).expect("valid regex")
    })
}

fn rules_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let pat = format!(r"\[re:{}(?: \((\d+)\))?\]", regex::escape(AUTO));
        Regex::new(&pat).expect("valid regex")
    })
}

pub fn path_for(root: &Path, title: &str) -> PathBuf {
    root.join("lyrics").join(format!("{title}.lrc"))
}

pub fn text_path(root: &Path, title: &str) -> PathBuf {
    root.join("lyrics").join(format!("{title}.txt"))
}

/// Decode bytes using UTF-16 BOM, UTF-8 (stripping BOM), or CP1252 fallback (`lyrics.read_text_any`).
pub fn decode_text_any(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let u16s: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u16s);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        let u16s: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&u16s);
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.strip_prefix('\u{feff}').unwrap_or(s).to_string();
    }
    bytes.iter().map(|&b| if (0x80..=0x9F).contains(&b) { CP1252_HIGH[(b - 0x80) as usize] } else { b as char }).collect()
}

pub fn read_text_any(path: &Path) -> io::Result<String> {
    let bytes = fs::read(path)?;
    Ok(decode_text_any(&bytes))
}

/// The song's timed lines for a video this long, none when it has no .lrc (`lyrics.load`).
pub fn load(root: &Path, title: &str, duration: f64) -> Vec<Lyric> {
    read_text_any(&path_for(root, title)).map(|text| parse_lrc(&text, Some(duration))).unwrap_or_default()
}

fn parse_secs(m: &str, s: &str) -> f64 {
    let mins: f64 = m.parse().unwrap_or(0.0);
    let secs: f64 = s.replace(':', ".").parse().unwrap_or(0.0);
    mins * 60.0 + secs
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round_ties_even() / 1000.0
}

fn split_words(rest: &str, t: f64) -> (String, Vec<f64>, Option<f64>) {
    let re = stamp_re();
    let has_stamp = re.is_match(rest);
    let mut words: Vec<String> = Vec::new();
    let mut starts: Vec<Option<f64>> = Vec::new();
    let mut pending: Option<f64> = None;

    for tok in rest.split_whitespace() {
        let mut bits: Vec<&str> = Vec::new();
        let mut times: Vec<f64> = Vec::new();
        let mut last = 0usize;
        for cap in re.captures_iter(tok) {
            let m = cap.get(0).unwrap();
            bits.push(&tok[last..m.start()]);
            times.push(parse_secs(&cap[1], &cap[2]));
            last = m.end();
        }
        bits.push(&tok[last..]);
        let word: String = bits.iter().copied().collect();
        if word.is_empty() {
            if let Some(&t_last) = times.last() {
                pending = Some(t_last);
            }
            continue;
        }
        let mut lead: Option<f64> = None;
        let mut tail: Option<f64> = None;
        for (j, &tv) in times.iter().enumerate() {
            if bits[..=j].iter().all(|b| b.is_empty()) {
                lead = Some(tv);
            }
            if bits[j + 1..].iter().all(|b| b.is_empty()) {
                tail = Some(tv);
            }
        }
        starts.push(lead.or(pending));
        words.push(word);
        pending = tail;
    }

    let text = words.join(" ");
    if words.is_empty() || !has_stamp {
        return (text, Vec::new(), None);
    }
    if starts[0].is_none() {
        starts[0] = Some(t);
    }
    if starts.iter().any(Option::is_none) {
        return (text, Vec::new(), None);
    }
    let vals: Vec<f64> = starts.into_iter().map(Option::unwrap).collect();
    if vals.windows(2).any(|w| w[0] > w[1]) {
        return (text, Vec::new(), None);
    }
    let end = pending.filter(|&e| e >= *vals.last().unwrap());
    (text, vals, end)
}

pub fn checks_of(src: &str) -> BTreeMap<usize, String> {
    let mut out = BTreeMap::new();
    for raw in src.lines() {
        let line = raw.trim();
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("[check:") && line.ends_with(']') {
            let inner = &line[7..line.len() - 1];
            for part in inner.split(',') {
                let mut iter = part.trim().splitn(2, ' ');
                if let (Some(k_s), Some(why)) = (iter.next(), iter.next()) {
                    let why = why.trim();
                    if k_s.chars().all(|c| c.is_ascii_digit())
                        && let Ok(k) = k_s.parse::<usize>()
                        && CHECKS.contains(&why)
                    {
                        out.insert(k, why.to_string());
                    }
                }
            }
        }
    }
    out
}

pub fn outs_of(src: &str) -> HashSet<usize> {
    let mut out = HashSet::new();
    for raw in src.lines() {
        let line = raw.trim();
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("[out:") && line.ends_with(']') {
            let inner = &line[5..line.len() - 1];
            for part in inner.split(',') {
                let p = part.trim();
                if !p.is_empty()
                    && p.chars().all(|c| c.is_ascii_digit())
                    && let Ok(k) = p.parse::<usize>()
                {
                    out.insert(k);
                }
            }
        }
    }
    out
}

pub fn editor_lines(src: &str) -> Vec<EditorLine> {
    let src_clean = src.replace('\u{feff}', "");
    let mut offset = 0.0f64;
    let mut out: Vec<EditorLine> = Vec::new();
    let t_re = tag_re();
    let m_re = meta_re();
    let u_re = untimed_re();

    for raw in src_clean.lines() {
        let line = raw.trim();
        if let Some(m) = m_re.captures(line)
            && !t_re.is_match(line)
        {
            if m[1].eq_ignore_ascii_case("offset")
                && let Ok(v) = m[2].trim().parse::<f64>()
            {
                offset = v / 1000.0;
            }
            continue;
        }
        let mut tags: Vec<Option<f64>> = Vec::new();
        let mut pos = 0usize;
        if let Some(u) = u_re.find(line) {
            tags.push(None);
            pos = u.end();
        }
        while let Some(m) = t_re.captures(&line[pos..]) {
            let full = m.get(0).unwrap();
            tags.push(Some(parse_secs(&m[1], &m[2])));
            pos += full.end();
        }
        let has_timed = tags.iter().any(Option::is_some);
        if has_timed {
            tags.retain(Option::is_some);
        }
        if tags.is_empty() {
            continue;
        }
        let first_t = tags[0].unwrap_or(0.0);
        let (text, mut words, mut end) = split_words(&line[pos..], first_t);
        if text.is_empty() {
            continue;
        }
        if tags.len() != 1 {
            words.clear();
            end = None;
        }
        for t in tags {
            out.push(EditorLine {
                t0: t.map(|tv| round3(tv - offset)),
                text: text.clone(),
                words: if t.is_some() { words.iter().map(|w| round3(w - offset)).collect() } else { Vec::new() },
                end: if t.is_some() { end.map(|e| round3(e - offset)) } else { None },
                check: None,
                out: false,
            });
        }
    }
    if out.iter().all(|l| l.t0.is_some()) {
        out.sort_by(|a, b| a.t0.unwrap().total_cmp(&b.t0.unwrap()));
    }
    for (k, why) in checks_of(&src_clean) {
        if (1..=out.len()).contains(&k) {
            out[k - 1].check = Some(why);
        }
    }
    for k in outs_of(&src_clean) {
        if (1..=out.len()).contains(&k) {
            out[k - 1].out = true;
        }
    }
    out
}

fn estimate_words(text: &str, t0: f64, t1: f64) -> Vec<f64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let weights: Vec<f64> = words.iter().map(|w| w.chars().filter(|c| c.is_alphanumeric() || *c == '_').count() as f64 + 1.5).collect();
    let total: f64 = weights.iter().sum::<f64>().max(1.0);
    let mut out = Vec::with_capacity(words.len());
    let mut t = t0;
    for w in weights {
        out.push(t);
        t += (t1 - t0) * w / total;
    }
    out
}

/// A timed line as it stands in an .lrc: its start, its words, their starts, and its end.
type Row = (f64, String, Vec<f64>, Option<f64>);

/// The timed lines of an .lrc, those without words too, and its offset, which is still to be taken off their times.
fn rows(src_clean: &str) -> (Vec<Row>, f64) {
    let mut offset = 0.0f64;
    let mut starts: Vec<Row> = Vec::new();
    let t_re = tag_re();
    let m_re = meta_re();

    for raw in src_clean.lines() {
        let line = raw.trim();
        if let Some(m) = m_re.captures(line)
            && !t_re.is_match(line)
        {
            if m[1].eq_ignore_ascii_case("offset")
                && let Ok(v) = m[2].trim().parse::<f64>()
            {
                offset = v / 1000.0;
            }
            continue;
        }
        let mut tags = Vec::new();
        let mut pos = 0usize;
        while let Some(m) = t_re.captures(&line[pos..]) {
            let full = m.get(0).unwrap();
            tags.push(parse_secs(&m[1], &m[2]));
            pos += full.end();
        }
        if tags.is_empty() {
            continue;
        }
        let (text, words, end) = split_words(&line[pos..], tags[0]);
        for t in &tags {
            if tags.len() == 1 {
                starts.push((*t, text.clone(), words.clone(), end));
            } else {
                starts.push((*t, text.clone(), Vec::new(), None));
            }
        }
    }
    (starts, offset)
}

/// Where an .lrc takes a line away before the next one comes, with a time that has no words: the line's words, and when.
pub fn clears(src: &str) -> Vec<(String, f64)> {
    let (mut rows, offset) = rows(&src.replace('\u{feff}', ""));
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.windows(2).filter(|w| w[1].1.is_empty() && !w[0].1.is_empty()).map(|w| (w[0].1.clone(), w[1].0 - offset)).collect()
}

pub fn parse_lrc(src: &str, duration: Option<f64>) -> Vec<Lyric> {
    let src_clean = src.replace('\u{feff}', "");
    let (mut starts, offset) = rows(&src_clean);
    if !outs_of(&src_clean).is_empty() {
        let gone: HashSet<(i64, String)> = editor_lines(&src_clean)
            .into_iter()
            .filter(|l| l.out && l.t0.is_some())
            .map(|l| ((l.t0.unwrap() * 1000.0).round_ties_even() as i64, l.text.split_whitespace().collect::<Vec<_>>().join(" ")))
            .collect();
        starts.retain(|s| {
            let key = (((s.0 - offset) * 1000.0).round_ties_even() as i64, s.1.split_whitespace().collect::<Vec<_>>().join(" "));
            !gone.contains(&key)
        });
    }
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    for (k, (t, text, words, end)) in starts.iter().enumerate() {
        if text.is_empty() {
            continue;
        }
        let nxt = if k + 1 < starts.len() { starts[k + 1].0 } else { duration.unwrap_or(t + 8.0) };
        let n_words = text.split_whitespace().count() as f64;
        let (sung, hold) = match end {
            Some(e) if *e > *t => (*e - *t, (e + 1.5).max(t + 2.5)),
            _ => {
                let s = (0.42 * n_words + 0.6).max(1.6);
                (s, t + (s * 1.5).max(2.5))
            }
        };
        let t1 = if nxt - t > GAP_CLEAR + sung { nxt.min(hold) } else { nxt };
        let lyr_t0 = t - offset;
        let lyr_t1 = t1 - offset;
        let (lyr_words, timed_words) = if !words.is_empty() {
            (words.iter().map(|w| w - offset).collect(), true)
        } else {
            (estimate_words(text, lyr_t0, lyr_t1.min(lyr_t0 + sung * 1.1)), false)
        };
        out.push(Lyric { t0: lyr_t0, t1: lyr_t1, text: text.clone(), words: lyr_words, timed_words, end: end.map(|e| e - offset) });
    }
    out
}

pub fn is_auto(lrc_text: &str) -> bool {
    lrc_text.contains(&format!("[re:{AUTO}"))
}

pub fn is_hand(lrc_text: &str) -> bool {
    lrc_text.contains(&format!("[re:{HAND}"))
}

pub fn rules_of(lrc_text: &str) -> Option<i64> {
    rules_re().captures(lrc_text).map(|cap| cap.get(1).and_then(|m| m.as_str().parse::<i64>().ok()).unwrap_or(1))
}

pub fn is_lrc(text: &str) -> bool {
    let re = Regex::new(r"^\s*\[\d+:\d{1,2}(?:[.:]\d{1,3})?\]").expect("valid regex");
    text.lines().filter(|l| re.is_match(l)).count() >= 2
}

pub fn written_lines(text: &str, skip_parens: bool) -> Vec<String> {
    let mut s = text.to_string();
    if skip_parens {
        let paren = Regex::new(r"\([^()]*\)").expect("valid regex");
        s = paren.replace_all(&s, " ").replace(['(', ')'], " ");
    }
    let punct = Regex::new(r"\s+([,.!?;:])").expect("valid regex");
    let has_word = Regex::new(r"\w").expect("valid regex");
    let has_time = Regex::new(r"\d:\d").expect("valid regex");
    let sec = section_re();
    let mut out = Vec::new();
    for raw in s.lines() {
        let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        let line = punct.replace_all(&collapsed, "$1").into_owned();
        let bracket_tag = line.starts_with('[') && line.ends_with(']') && line.split_whitespace().count() <= 3 && !has_time.is_match(&line);
        if !line.is_empty() && has_word.is_match(&line) && !sec.is_match(&line) && !bracket_tag {
            out.push(line);
        }
    }
    out
}

/// Extract embedded lyrics text from a song file's tags via `ffprobe` (`timing.tag_text`).
pub fn tag_text(song: &Path) -> Option<String> {
    let mut cmd = encode::quiet_command("ffprobe");
    cmd.args(["-v", "error", "-show_entries", "format_tags:stream_tags", "-of", "json"]).arg(song);
    let out = encode::run_with_timeout(cmd, Duration::from_secs(30)).ok()?;
    let val: Value = serde_json::from_slice(&out.stdout).ok()?;
    let mut tags: BTreeMap<String, String> = BTreeMap::new();
    if let Some(ft) = val.get("format").and_then(|f| f.get("tags")).and_then(Value::as_object) {
        for (k, v) in ft {
            if let Some(s) = v.as_str() {
                tags.insert(k.clone(), s.to_string());
            }
        }
    }
    if let Some(streams) = val.get("streams").and_then(Value::as_array) {
        for stream in streams {
            if let Some(st) = stream.get("tags").and_then(Value::as_object) {
                for (k, v) in st {
                    if let Some(s) = v.as_str() {
                        tags.insert(k.clone(), s.to_string());
                    }
                }
            }
        }
    }
    for (k, v) in tags {
        let key = k.to_lowercase().replace([' ', '_'], "");
        if (matches!(key.as_str(), "lyrics" | "unsyncedlyrics" | "uslt" | "©lyr") || key.starts_with("lyrics-")) && !v.trim().is_empty() {
            return Some(v.replace("\r\n", "\n").replace('\r', "\n"));
        }
    }
    None
}

pub fn written(root: &Path, song: &Path) -> (Option<String>, Option<&'static str>) {
    let stem = crate::config::stem_str(song);
    if let Ok(t) = read_text_any(&text_path(root, &stem))
        && !t.trim().is_empty()
    {
        return (Some(t), Some("app"));
    }
    if let Some(t) = tag_text(song)
        && !t.trim().is_empty()
    {
        return (Some(t), Some("song"));
    }
    (None, None)
}

pub fn style_for(cfg: &Value, title: &str) -> String {
    if let Some(own) = cfg.get("lyrics_styles").and_then(|m| m.get(title)).and_then(Value::as_str)
        && STYLES.contains(&own)
    {
        return own.to_string();
    }
    cfg.get("look").and_then(|l| l.get("lyrics_style")).and_then(Value::as_str).unwrap_or("highlight").to_string()
}

pub fn skip_parens(cfg: &Value, title: &str) -> bool {
    cfg.get("lyrics_no_parens").and_then(Value::as_array).map(|a| a.iter().any(|x| x.as_str() == Some(title))).unwrap_or(false)
}

pub fn wanted(cfg: &Value, title: &str) -> bool {
    let on = cfg.get("look").and_then(|l| l.get("lyrics")).and_then(Value::as_bool).unwrap_or(true);
    let off = cfg.get("lyrics_off").and_then(Value::as_array).map(|a| a.iter().any(|x| x.as_str() == Some(title))).unwrap_or(false);
    on && !off
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_text_any_handles_utf8_utf16_and_cp1252() {
        assert_eq!(decode_text_any(b"\xef\xbb\xbfhello"), "hello");
        let utf16 = [0xFF, 0xFE, b'H', 0, b'i', 0];
        assert_eq!(decode_text_any(&utf16), "Hi");
        assert_eq!(decode_text_any(&[b'I', 0x92, b'm']), "I\u{2019}m");
        assert_eq!(decode_text_any(&[0x93, b'a', 0x94, b' ', 0x97]), "\u{201C}a\u{201D} \u{2014}");
    }

    #[test]
    fn parse_lrc_and_editor_lines_handle_tags_offset_checks_and_outs() {
        let src = "[offset:+250]\n[re:WaveForm, timed automatically (3)]\n[check:1 unheard,3 moved]\n[out:2]\n[00:10.00]<00:10.00>Hello <00:10.50>world <00:11.00>\n[00:12.00]Skip me\n[00:14.00]Next line\n[--:--.--]Untimed later\n";
        assert!(is_auto(src));
        assert!(!is_hand(src));
        assert_eq!(rules_of(src), Some(3));
        let ed = editor_lines(src);
        assert_eq!(ed.len(), 4);
        assert_eq!(ed[0].t0, Some(9.75));
        assert_eq!(ed[0].words, vec![9.75, 10.25]);
        assert_eq!(ed[0].end, Some(10.75));
        assert_eq!(ed[0].check.as_deref(), Some("unheard"));
        assert!(ed[1].out);
        assert_eq!(ed[2].check.as_deref(), Some("moved"));
        assert_eq!(ed[3].t0, None);

        let parsed = parse_lrc(src, Some(30.0));
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].text, "Hello world");
        assert!(parsed[0].timed_words);
        assert_eq!(parsed[1].text, "Next line");
    }

    #[test]
    fn written_lines_keeps_sung_lines_starting_with_section_words() {
        let text = "[Verse 1: Name]\nChorus x2\n(Verse 2)\nBreak the silence\nDrop it low\nEnd of the road\n";
        assert_eq!(written_lines(text, false), vec!["Break the silence", "Drop it low", "End of the road"]);
    }
}
