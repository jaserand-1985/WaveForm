//! Lyrics timed to the singing (port of `stviz/timing.py`): the words the speech model hears are matched to the written
//! ones in order, so every written word gets the time it is sung. Also timings set by hand in the app's editor.

use std::cell::LazyCell;
use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::Value;

use crate::config;
use crate::difflib::{self, Change};
use crate::lyrics::{self, AUTO, CHECKS, EditorLine, HAND, RULES};
use crate::{listen, listener, speech};

/// A word heard in the song, with its start and end in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub word: String,
    pub start: f64,
    pub end: f64,
}

type Span = (f64, f64);

/// What listens to one song.
pub trait Ear {
    /// How long the song is.
    fn seconds(&self) -> f64;
    /// The words it hears, in order. `say`: how far it is, 0 to 1.
    fn hear(&mut self, say: &mut dyn FnMut(f64)) -> Result<Vec<Heard>, String>;
    /// The words of a written line in the sound between `t0` and `t1` (at most 30 s), or None when it cannot say.
    fn place(&mut self, text: &str, t0: f64, t1: f64) -> Result<Option<Vec<Span>>, String>;
}

/// `x` rounded as Python's `round` does it: to the nearest decimal, by its exact value.
pub(crate) fn rounded(x: f64, digits: usize) -> f64 {
    format!("{x:.digits$}").parse().unwrap_or(x)
}

fn words(line: &str) -> usize {
    line.split_whitespace().count()
}

fn collapsed(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A word without case and punctuation.
fn norm(word: &str) -> String {
    static OTHER: OnceLock<Regex> = OnceLock::new();
    OTHER.get_or_init(|| Regex::new(r"[^\p{L}\p{N}]").expect("valid regex")).replace_all(&word.to_lowercase(), "").into_owned()
}

/// Each written word's time from the heard words, in order; None where nothing heard matches it. A global alignment:
/// a pair scores by how alike the two words are, a written word not heard and a heard word not written cost a little,
/// and heard words before the first and after the last written one are free (an intro the model mistook for words, a
/// repeat at the end). Also how many were matched.
pub fn match_words(written: &[&str], heard: &[Heard]) -> (Vec<Option<Span>>, usize) {
    #[derive(Clone, Copy)]
    enum Move {
        Pair,
        Missed,
        Extra,
    }
    const MISSED: f64 = -1.;
    const EXTRA: f64 = -0.45;
    let a: Vec<String> = written.iter().map(|w| norm(w)).collect();
    let b: Vec<String> = heard.iter().map(|h| norm(&h.word)).collect();
    let alike = |a: &str, b: &str| {
        if a == b {
            return if a.is_empty() { 0. } else { 2. };
        }
        let same_start = a.chars().next().is_some_and(|c| b.starts_with(c));
        if !same_start && (a.chars().count() <= 3 || b.chars().count() <= 3) {
            return 0.;
        }
        let ratio = difflib::ratio(a, b);
        if ratio >= 0.6 { 2. * ratio } else { 0. } // sea/see, for/far: sung vowels
    };
    let mut before = vec![0.; b.len() + 1];
    let mut moves = vec![vec![Move::Extra; b.len() + 1]];
    for (i, word) in a.iter().enumerate() {
        let extra = if i + 1 == a.len() { 0. } else { EXTRA };
        let mut score = vec![before[0] + MISSED];
        let mut how = vec![Move::Missed];
        for (j, other) in b.iter().enumerate() {
            let mut best = (before[j + 1] + MISSED, Move::Missed);
            if score[j] + extra > best.0 {
                best = (score[j] + extra, Move::Extra);
            }
            let pair = alike(word, other);
            if pair > 0. && before[j] + pair > best.0 {
                best = (before[j] + pair, Move::Pair);
            }
            score.push(best.0);
            how.push(best.1);
        }
        before = score;
        moves.push(how);
    }
    let mut out = vec![None; a.len()];
    let (mut i, mut j) = (a.len(), b.len());
    while i > 0 {
        match moves[i][j] {
            Move::Pair => {
                (i, j) = (i - 1, j - 1);
                out[i] = Some((heard[j].start, heard[j].end));
            }
            Move::Missed => i -= 1,
            Move::Extra => j -= 1,
        }
    }
    let hits = out.iter().flatten().count();
    (out, hits)
}

/// Times for the words nothing was heard for: the gap between the heard words either side, shared by length (a long
/// word takes longer to sing); before the first or after the last heard word, about 0.4 s a word. Starts never go back.
pub fn fill(words: &[&str], times: &[Option<Span>], duration: f64) -> Vec<Span> {
    let weights: Vec<f64> = words.iter().map(|w| norm(w).chars().count() as f64 + 1.5).collect();
    let mut out: Vec<Span> = Vec::with_capacity(words.len());
    while out.len() < words.len() {
        let k = out.len();
        if let Some(time) = times[k] {
            out.push(time);
            continue;
        }
        let end = (k..words.len()).find(|&e| times[e].is_some()).unwrap_or(words.len());
        let total: f64 = weights[k..end].iter().sum();
        let span = total * 0.4 / 4.;
        let (left, right) = match (out.last().map(|t| t.1), times.get(end).copied().flatten().map(|t| t.0)) {
            (None, None) => (0., duration.min(span)),
            (None, Some(right)) => ((right - span).max(0.), right),
            (Some(left), None) => (left, duration.min(left + span)),
            (Some(left), Some(right)) => (left, right),
        };
        let right = right.max(left);
        let mut t = left;
        for weight in &weights[k..end] {
            let length = (right - left) * weight / total;
            out.push((t, t + length));
            t += length;
        }
    }
    for q in 1..out.len() {
        let start = out[q - 1].0;
        if out[q].0 < start {
            out[q] = (start, out[q].1.max(start));
        }
    }
    out
}

fn stamp(t: f64) -> String {
    let t = t.max(0.);
    format!("{:02}:{:05.2}", (t / 60.).floor() as i64, t % 60.)
}

/// Lines whose time may be wrong: their number, from 1, and why.
type Checks = Vec<(usize, String)>;

fn check_header(checks: &[(usize, String)]) -> String {
    let checks: Vec<String> = checks.iter().map(|(k, why)| format!("{k} {why}")).collect();
    format!("[check:{}]", checks.join(","))
}

/// Enhanced LRC: each line's start, each word's start, and the line's end after its last word. The doubted lines are in
/// a [check:] header, which the app's editor shows.
pub fn to_lrc(lines: &[String], times: &[Span], title: &str, note: &str, checks: &[(usize, String)]) -> String {
    let mut out = Vec::new();
    if !title.is_empty() {
        out.push(format!("[ti:{title}]"));
    }
    if !note.is_empty() {
        out.push(format!("[re:{note}]"));
    }
    if !checks.is_empty() {
        out.push(check_header(checks));
    }
    let mut rest = times;
    for line in lines {
        let (own, after) = rest.split_at(words(line));
        rest = after;
        let body: Vec<String> = line.split_whitespace().zip(own).map(|(w, (start, _))| format!("<{}>{w}", stamp(*start))).collect();
        out.push(format!("[{}]{} <{}>", stamp(own[0].0), body.join(" "), stamp(own[own.len() - 1].1)));
    }
    out.join("\n") + "\n"
}

fn key(line: &str) -> String {
    line.split_whitespace().map(norm).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The timing `old` has the lines `new` has, whatever their punctuation and case.
pub fn times_lines(old: &[EditorLine], new: &[String]) -> bool {
    old.iter().map(|l| key(&l.text)).eq(new.iter().map(|l| key(l)))
}

/// A timing by hand carried over to corrected words. A new line that is an old line keeps everything; one changed a
/// little (a word corrected) keeps its start and end and stays left out, not its word times; any other new line has no
/// time yet, to be set by hand. Lines keep their order, so times never go back.
pub fn carry_times(old: &[EditorLine], new: &[String]) -> Vec<EditorLine> {
    let a: Vec<String> = old.iter().map(|l| key(&l.text)).collect();
    let b: Vec<String> = new.iter().map(|l| key(l)).collect();
    let mut out: Vec<EditorLine> =
        new.iter().map(|text| EditorLine { t0: None, text: text.clone(), words: Vec::new(), end: None, check: None, out: false }).collect();
    for (change, from, to) in difflib::changes(&a, &b) {
        for (i, j) in from.zip(to) {
            let (line, text) = (&old[i], new[j].clone());
            match change {
                Change::Equal => out[j] = EditorLine { text, ..line.clone() },
                Change::Replace if line.t0.is_some() && difflib::ratio(&a[i], &b[j]) >= 0.6 => {
                    out[j] = EditorLine { text, words: Vec::new(), check: None, ..line.clone() };
                }
                _ => {}
            }
        }
    }
    out
}

/// Written in English, by its most common words.
pub fn english(text: &str) -> bool {
    const COMMON: [&str; 30] = [
        "the", "and", "i", "you", "to", "a", "me", "my", "in", "is", "it", "of", "on", "be", "we", "your", "im", "so", "no", "all", "this", "that", "what",
        "are", "for", "with", "can", "dont", "now", "its",
    ];
    let all: Vec<String> = text.split_whitespace().map(norm).collect();
    !all.is_empty() && all.iter().filter(|w| COMMON.contains(&w.as_str())).count() as f64 >= 0.08 * all.len() as f64
}

/// Where the `n` words from `k` on can be: between the last timed word before them and the first one after, at most
/// 30 s, around its own heard words when it has some.
fn window(times: &[Option<Span>], k: usize, n: usize, duration: f64) -> Span {
    let left = times[..k].iter().rev().flatten().next().map(|t| t.1);
    let right = times[k + n..].iter().flatten().next().map(|t| t.0);
    let (mut lo, mut hi) = (left.unwrap_or(0.), right.unwrap_or(duration));
    if hi - lo > 30. {
        if let Some(own) = times[k..k + n].iter().flatten().next() {
            lo = lo.max(own.0 - 8.);
            hi = hi.min(lo + 30.);
        } else if left.is_some() {
            hi = lo + 30.;
        } else {
            lo = hi - 30.;
        }
    }
    (lo, hi)
}

/// The LRC for written lines and the share of their words that was heard (0 to 1). `duration` 0: the song's own.
pub fn time_lines(ear: &mut dyn Ear, lines: &[String], duration: f64, title: &str, say: &mut dyn FnMut(f64)) -> Result<(String, f64), String> {
    let all: Vec<&str> = lines.iter().flat_map(|l| l.split_whitespace()).collect();
    if all.is_empty() {
        return Ok((String::new(), 0.));
    }
    let duration = if duration != 0. { duration } else { ear.seconds() };
    let (mut times, hits) = match_words(&all, &ear.hear(&mut |x| say(0.92 * x))?);
    let heard = times.clone(); // before any placing: the doubts are read from it
    let mut placed = vec![false; lines.len()];
    let mut k = 0;
    for (line, placed) in lines.iter().zip(&mut placed) {
        // A line with words it did not hear, or heard far apart: placed again.
        let n = words(line);
        let own: Vec<Span> = times[k..k + n].iter().flatten().copied().collect();
        let whole = own.len() == n;
        if !whole || own[n - 1].1 - own[0].0 > 2. * n as f64 + 4. {
            if whole {
                times[k..k + n].fill(None);
            }
            let (mut lo, mut hi) = window(&times, k, n, duration);
            // The timed words either side go with it: they take up the sound before and after the line, so its first
            // word starts where it is sung, not where the stretch of sound starts.
            let before = times[..k].iter().rev().take(2).take_while(|t| t.is_some()).count();
            let mut after = times[k + n..].iter().take(2).take_while(|t| t.is_some()).count();
            if let Some(Some(first)) = times[k - before..k].first() {
                lo = lo.min(first.0);
            }
            match times[k + n..k + n + after].last() {
                Some(Some(last)) if last.1 - lo <= 30. => hi = hi.max(last.1),
                _ => (after, hi) = (0, hi.min(lo + 30.)),
            }
            if hi - lo >= 0.25 * n as f64 {
                let text = [&all[k - before..k], &[line.as_str()], &all[k + n..k + n + after]].concat().join(" ");
                if let Some(got) = ear.place(&text, lo, hi)? {
                    for (time, got) in times[k..k + n].iter_mut().zip(&got[before..]) {
                        *time = Some(*got);
                    }
                    *placed = true;
                }
            }
        }
        k += n;
    }
    say(1.);
    let full = fill(&all, &times, duration);
    let checks = doubts(lines, &heard, &placed, &full);
    Ok((to_lrc(lines, &full, title, &format!("{AUTO} ({RULES})"), &checks), hits as f64 / all.len() as f64))
}

/// `say` for work that may start over: the bar waits until the second try is as far.
fn onward(say: &mut dyn FnMut(f64)) -> impl FnMut(f64) {
    let mut most = 0f64;
    move |x| {
        most = most.max(x);
        say(most);
    }
}

/// Times a song's written lyrics by listening to it (`time_lines`).
pub fn time_lyrics(song: &Path, text: &str, duration: f64, title: &str, say: &mut dyn FnMut(f64), skip_parens: bool) -> Result<(String, f64), String> {
    let lines = lyrics::written_lines(text, skip_parens);
    if lines.is_empty() {
        return Ok((String::new(), 0.));
    }
    if !speech::ready() {
        return Err("the speech model is not downloaded".into());
    }
    let say = &mut onward(say);
    if let Some(done) = listener::time_lines(song, text, &lines, duration, title, say) {
        return Ok(done);
    }
    eprintln!("{title}: listening did not work: again, on the processor only");
    let mut ear = listen::Listener::new(&speech::library(), None, &speech::model(), song, text)?;
    time_lines(&mut ear, &lines, duration, title, say)
}

/// The lines whose timing is in doubt, for the app's timing editor to point at. `heard`: each word's time as the model
/// heard it; `placed`: the line was put to the sound again; `full`: the final times.
pub fn doubts(lines: &[String], heard: &[Option<Span>], placed: &[bool], full: &[Span]) -> Checks {
    const HEARD: f64 = 0.5; // unheard: fewer than this share of a line's words heard
    const FAST: f64 = 0.15; // odd: under this many seconds a word (3 words or more) ...
    const SLOW: (f64, f64) = (2., 4.); // ... over 2 s a word and 4 s ...
    const CLOSE: f64 = 0.3; // ... or this soon after the line before
    let mut out = Vec::new();
    let (mut k, mut previous) = (0, None);
    for (i, line) in lines.iter().enumerate() {
        let n = words(line);
        let known = heard[k..k + n].iter().flatten().count() as f64;
        let (start, end) = (full[k].0, full[k + n - 1].1);
        let count = n as f64;
        if known < HEARD * count || !(heard[k].is_some() || placed[i]) {
            out.push((i + 1, "unheard".to_string()));
        } else if (n >= 3 && end - start < FAST * count) || end - start > SLOW.0 * count + SLOW.1 || previous.is_some_and(|p| start - p < CLOSE) {
            out.push((i + 1, "odd".to_string()));
        }
        previous = Some(start);
        k += n;
    }
    out
}

fn seconds(value: &Value) -> Result<Option<f64>, String> {
    let bad = || format!("{value} is not a time in seconds");
    match value {
        Value::Null => Ok(None),
        Value::String(text) => text.trim().parse().map(Some).map_err(|_| bad()),
        _ => value.as_f64().map(Some).ok_or_else(bad),
    }
}

/// The LRC of a timing set by hand (the app's editor): every line in song order. A line without a time is kept as
/// [--:--.--] (not in the video); word times and the end only when every word has one. A line left out keeps its time
/// and is listed in an [out:] header. Times never go back (two lines may start together: a timing by listening can
/// place them so). `clears` are the times without words of the timing it replaces (`lyrics::clears`): each one stays while the
/// line it takes away is the one before it and is over by then.
pub fn hand_lrc(title: &str, lines: &Value, clears: &[(String, f64)]) -> Result<String, String> {
    let lines = lines.as_array().filter(|l| !l.is_empty()).ok_or("\"timing\" needs \"lines\": a list of {\"t0\", \"text\", ...}")?;
    let (mut body, mut checks, mut outs) = (Vec::new(), Vec::new(), Vec::new());
    let mut previous: Option<f64> = None;
    let mut clears = clears.iter().peekable();
    let mut cleared = |until: f64, before: &(String, f64)| -> Vec<String> {
        let due = std::iter::from_fn(|| clears.next_if(|c| c.1 < until));
        due.filter(|(of, t)| key(of) == before.0 && rounded(*t, 2) >= rounded(before.1, 2)).map(|(_, t)| format!("[{}]", stamp(*t))).collect()
    };
    let mut before = (String::new(), 0.);
    for (k, line) in (1..).zip(lines) {
        let line = line.as_object().ok_or_else(|| format!("timing line {k} is not an object"))?;
        let get = |name: &str| line.get(name).unwrap_or(&Value::Null);
        let text = match get("text") {
            Value::String(text) => collapsed(text),
            Value::Number(text) => text.to_string(),
            _ => String::new(),
        };
        if text.is_empty() {
            return Err(format!("timing line {k} has no words"));
        }
        if let Some(check) = get("check").as_str().filter(|c| CHECKS.contains(c)) {
            checks.push((k, check.to_string()));
        }
        if get("out") == &Value::Bool(true) {
            outs.push(k.to_string());
        }
        let Some(t0) = seconds(get("t0"))? else {
            body.push(format!("[--:--.--]{text}"));
            continue;
        };
        let t0 = t0.max(0.);
        if previous.is_some_and(|p| rounded(t0, 2) < rounded(p, 2)) {
            return Err(format!("timing line {k} ({}) starts before the line before it", text.chars().take(40).collect::<String>()));
        }
        previous = Some(t0);
        body.extend(cleared(t0, &before));
        before = (key(&text), t0 + 0.01);
        let starts = get("words").as_array().into_iter().flatten().map(|w| seconds(w)?.ok_or_else(|| "a word has no time".into()));
        let starts: Vec<f64> = starts.collect::<Result<_, String>>()?;
        if starts.len() == words(&text) {
            let timed: Vec<String> = text.split(' ').zip(&starts).map(|(w, t)| format!("<{}>{w}", stamp(*t))).collect();
            let end = seconds(get("end"))?;
            before.1 = end.unwrap_or(before.1);
            let end = end.map(|t| format!(" <{}>", stamp(t))).unwrap_or_default();
            body.push(format!("[{}]{}{end}", stamp(t0), timed.join(" ")));
        } else {
            body.push(format!("[{}]{text}", stamp(t0)));
        }
    }
    body.extend(cleared(f64::INFINITY, &before));
    let mut head = vec![format!("[ti:{title}]"), format!("[re:{HAND}]")];
    if !checks.is_empty() {
        head.push(check_header(&checks));
    }
    if !outs.is_empty() {
        head.push(format!("[out:{}]", outs.join(",")));
    }
    head.extend(body);
    Ok(head.join("\n") + "\n")
}

/// Writes `text` to `path` unless the file changed since it was read as `seen` (None: it was not there). Timing by
/// listening takes minutes, and the app's editor may save a timing by hand meanwhile: that is never written over. True
/// when written.
pub fn write_if_unchanged(path: &Path, text: &str, seen: Option<&str>) -> Result<bool, String> {
    let now = if path.is_file() {
        match lyrics::read_text_any(path) {
            Ok(now) => Some(now),
            Err(_) => return Ok(false), // cannot be read: not written over blind
        }
    } else {
        None
    };
    if now.as_deref() != seen {
        return Ok(false);
    }
    config::write_atomic(path, text.as_bytes()).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Before a render: the song's lyrics timed, when they show and are not timed yet. Timed again: an automatic timing
/// made under older rules, or one that lacks lines of the song's words. What it did, in a few words, or why the lyrics
/// have no times: the video is made all the same. None: nothing was needed.
pub fn prepare(root: &Path, song: &Path, cfg: &Value, duration: f64, say: &mut dyn FnMut(f64)) -> Option<String> {
    let title = config::stem_str(song);
    let file = lyrics::path_for(root, &title);
    if !lyrics::wanted(cfg, &title) {
        return None;
    }
    let skip = lyrics::skip_parens(cfg, &title);
    let text = LazyCell::new(|| lyrics::written(root, song).0);
    let mut seen = None;
    if file.is_file() {
        let old = lyrics::read_text_any(&file).ok()?;
        let complete = || {
            let new = text.as_deref().filter(|t| !lyrics::is_lrc(t));
            new.is_none_or(|t| times_lines(&lyrics::editor_lines(&old), &lyrics::written_lines(t, skip)))
        };
        // The owner's own, or timed already: as it is.
        let old_rules = lyrics::rules_of(&old).is_some_and(|r| r < RULES);
        if !speech::ready() || !(old_rules || (lyrics::is_auto(&old) && !complete())) {
            return None;
        }
        seen = Some(old);
    }
    let text = text.clone()?;
    let done = if lyrics::is_lrc(&text) {
        Ok((text, "timed lyrics from the song's tags".to_string()))
    } else if !speech::ready() {
        return Some("lyrics not timed: the speech model is not downloaded (Settings, Lyrics)".into());
    } else {
        time_lyrics(song, &text, duration, &title, say, skip)
            .map(|(lrc, share)| (lrc, format!("lyrics timed by listening ({:.0}% of the words heard)", share * 100.)))
    };
    Some(match done.and_then(|(lrc, note)| Ok((write_if_unchanged(&file, &lrc, seen.as_deref())?, note))) {
        Ok((true, note)) => note,
        Ok((false, _)) => "lyrics changed while they were being timed by listening (a timing by hand?): kept as they are. \
                           If they are still being timed, make the video again afterwards"
            .into(),
        Err(e) => format!("lyrics not timed: {e}"),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_timing_by_hand_keeps_the_times_that_take_a_line_away() {
        let old = "[offset:+500]\n[00:01.50]\n[00:10.50]<00:10.50>Now... <00:11.50>burn. <00:12.50>\n[00:13.50]\n[00:20.50]Higher\n[00:24.50]\n";
        let clears = lyrics::clears(old);
        assert_eq!(clears, [("Now... burn.".to_string(), 13.), ("Higher".to_string(), 24.)]);
        let save = |words: &str, end: f64, next: f64| {
            let lines = json!([{ "t0": 10., "text": words, "words": [10., 11.], "end": end }, { "t0": next, "text": "Higher" }]);
            hand_lrc("Song", &lines, &clears).unwrap().lines().skip(2).map(str::to_string).collect::<Vec<_>>()
        };
        let now = "[00:10.00]<00:10.00>Now... <00:11.00>burn. <00:12.00>";
        assert_eq!(save("Now... burn.", 12., 20.), [now, "[00:13.00]", "[00:20.00]Higher", "[00:24.00]"]);
        assert_eq!(save("Now, BURN", 13., 20.)[1], "[00:13.00]", "the same words, written another way");
        // It is still sung then, the next line has come by then, or other words are there: it goes.
        assert_eq!(save("Now... burn.", 13.4, 20.)[1], "[00:20.00]Higher");
        assert_eq!(save("Now... burn.", 12., 12.5), [now, "[00:12.50]Higher", "[00:24.00]"]);
        assert_eq!(save("Not yet", 12., 20.)[1], "[00:20.00]Higher");
    }

    #[test]
    fn a_second_try_does_not_move_the_bar_back() {
        let mut seen = Vec::new();
        [0.35, 0.92, 0.35, 0.92, 1.].into_iter().for_each(onward(&mut |x| seen.push(x)));
        assert_eq!(seen, [0.35, 0.92, 0.92, 0.92, 1.]);
    }

    /// `python -m stviz.timing`: a short song as it might be heard.
    #[test]
    fn python_self_check() {
        let text = "\"Intro\"\n[Chorus]\nAbove the clouds, a sea of white (white)\n(Oh-oh, oh-oh)\n\nUp here (up here), I’m safe as I can be\nUnstoppable (Unstop-\npable)\n";
        assert_eq!(lyrics::written_lines(text, false)[0], "Above the clouds, a sea of white (white)");
        let lines = lyrics::written_lines(text, true);
        assert_eq!(lines, ["Above the clouds, a sea of white", "Up here, I’m safe as I can be", "Unstoppable"]);
        let all: Vec<&str> = lines.iter().flat_map(|l| l.split_whitespace()).collect();
        // A made-up word in the intro, "sea" misheard as "see", "of white" missed, an extra "oh", "I’m" as "Im".
        let heard = [
            ("Thanks", 1., 1.4),
            ("above", 10., 10.4),
            ("the", 10.4, 10.5),
            ("clouds", 10.5, 11.),
            ("a", 11., 11.1),
            ("see", 11.1, 11.5),
            ("oh", 13., 13.2),
            ("up", 15., 15.3),
            ("here", 15.3, 15.8),
            ("Im", 16., 16.2),
            ("safe", 16.2, 16.6),
            ("as", 16.6, 16.7),
            ("I", 16.7, 16.8),
            ("can", 16.8, 17.),
            ("be", 17., 17.5),
            ("unstoppable", 20., 21.),
            ("unstoppable", 22., 23.),
        ]
        .map(|(word, start, end)| Heard { word: word.into(), start, end });
        let (times, hits) = match_words(&all, &heard);
        assert_eq!(hits, 14);
        assert_eq!((times[0], times[4], times[5]), (Some((10., 10.4)), Some((11.1, 11.5)), None));
        assert_eq!((times[9], times[15]), (Some((16., 16.2)), Some((20., 21.))));
        let full = fill(&all, &times, 30.);
        assert!(11.5 <= full[5].0 && full[5].0 < full[6].0 && full[6].0 < full[6].1 && full[6].1 <= 15., "\"of white\" goes between \"sea\" and \"Up\"");
        assert!(full.is_sorted_by_key(|t| t.0));

        // Line 4: nothing was heard of it and it was not placed again.
        let lines4 = [&lines[..], &["never heard here".to_string()]].concat();
        let marks = doubts(&lines4, &[&times[..], &[None; 3]].concat(), &[false; 4], &[&full[..], &[(25., 25.3), (25.3, 25.6), (25.6, 26.)]].concat());
        assert_eq!(marks, [(4, "unheard".to_string())]);
        let fast = [(1., 1.05), (1.05, 1.1), (1.1, 1.15), (1.15, 1.2)];
        assert_eq!(doubts(&["a b c d".to_string()], &[Some((1., 1.1)); 4], &[false], &fast), [(1, "odd".to_string())]);

        let lrc = to_lrc(&lines, &full, "Song", &format!("{AUTO} ({RULES})"), &[(2, "odd".into())]);
        let parsed = lyrics::parse_lrc(&lrc, Some(30.));
        assert!(parsed.iter().map(|l| &l.text).eq(&lines) && parsed.iter().all(|l| l.timed_words));
        assert!((parsed[0].t0 - 10.).abs() < 0.01 && parsed[0].t1 <= parsed[1].t0);
        let checks: Vec<_> = lyrics::editor_lines(&lrc).into_iter().map(|l| l.check).collect();
        assert_eq!(checks, [None, Some("odd".to_string()), None]);

        let hand = json!([{ "t0": 10.0, "text": "One two", "words": [10.0, 10.4], "end": 11.0 }, { "t0": null, "text": "Not yet" },
                          { "t0": 12.5, "text": "Three four", "words": [12.5], "check": "moved" }]);
        let expected =
            format!("[ti:Song]\n[re:{HAND}]\n[check:3 moved]\n[00:10.00]<00:10.00>One <00:10.40>two <00:11.00>\n[--:--.--]Not yet\n[00:12.50]Three four\n");
        assert_eq!(hand_lrc("Song", &hand, &[]), Ok(expected));
        for bad in [json!([{ "t0": 5.0, "text": "a" }, { "t0": 4.9, "text": "b" }]), json!([{ "t0": 1.0, "text": " " }]), json!([])] {
            assert!(hand_lrc("Song", &bad, &[]).is_err(), "accepted {bad}");
        }
    }

    #[test]
    fn a_file_that_changed_meanwhile_is_kept() {
        let file = std::env::temp_dir().join(format!("wf-timing-{}.lrc", std::process::id()));
        assert_eq!(write_if_unchanged(&file, "one", None), Ok(true));
        assert_eq!(write_if_unchanged(&file, "two", None), Ok(false), "it was not there before");
        assert_eq!(write_if_unchanged(&file, "two", Some("other")), Ok(false));
        assert_eq!(write_if_unchanged(&file, "two", Some("one")), Ok(true));
        assert_eq!(std::fs::read_to_string(&file).expect("the file"), "two");
        std::fs::remove_file(file).expect("removed");
    }
}
