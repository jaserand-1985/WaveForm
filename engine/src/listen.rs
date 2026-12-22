//! Listening to a song: the words the speech model hears and when each is sung, and written lines placed in the sound
//! (port of `timing._Ear` and of the parts of faster-whisper it uses).

use std::collections::HashMap;
use std::ffi::CString;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use realfft::RealFftPlanner;
use regex::Regex;

use crate::encode;
use crate::timing::{Ear, Heard, english};
use crate::whisper::{BANDS, Model, WINDOW};

const RATE: usize = 16000;
const FFT: usize = 400;
const HOP: usize = 160;
/// Frames in a second of the spectrogram.
const FPS: f64 = (RATE / HOP) as f64;
/// The model's own times count in steps of this many seconds: two frames.
const STEP: f64 = 0.02;

const PUNCTUATION: &str = "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~";
const BEFORE_A_WORD: &str = "\"'“¿([{-";
const AFTER_A_WORD: &str = "\"'.。,，!！?？:：”)]}、";
const SENTENCE_ENDS: &str = ".。!！?？";
/// Languages written without spaces: any whole character can start a word.
const UNSPACED: [&str; 6] = ["zh", "ja", "th", "lo", "my", "yue"];

fn round2(x: f64) -> f64 {
    (x * 100.).round_ties_even() / 100.
}

/// The song's sound, mono, 16000 samples a second.
fn decode(song: &Path) -> Result<Vec<f32>, String> {
    let mut cmd = encode::quiet_command("ffmpeg");
    cmd.args(["-v", "error", "-i"]).arg(song).args(["-vn", "-ac", "1", "-ar", "16000", "-f", "f32le", "-"]);
    let out = encode::run_with_timeout(cmd, Duration::from_secs(300)).map_err(|e| match e.as_str() {
        "timed out" => "the song could not be read in five minutes: is the drive it is on still there?".to_string(),
        _ => e,
    })?;
    if !out.status.success() {
        return Err(format!("ffmpeg could not read the song: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect())
}

/// The spectrogram the model listens to: `BANDS` loudnesses a frame, a frame every 10 ms.
pub struct Mel(Vec<[f32; BANDS]>);

impl Mel {
    pub fn of(sound: &[f32]) -> Self {
        // The sound with 10 ms of silence after it, mirrored by half a window at both ends.
        let padded = sound.len() + HOP;
        let at = |i: isize| {
            let last = padded as isize - 1;
            let i = if i < 0 { -i } else { i };
            let i = if i > last { 2 * last - i } else { i };
            sound.get(i as usize).copied().unwrap_or(0.)
        };
        let window: Vec<_> = (0..FFT).map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / FFT as f64).cos()) as f32).collect();
        let filters = filters();
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FFT);
        let (mut frame, mut spectrum, mut scratch) = (fft.make_input_vec(), fft.make_output_vec(), fft.make_scratch_vec());
        let mut frames: Vec<[f32; BANDS]> = (0..padded / HOP)
            .map(|k| {
                for (i, x) in frame.iter_mut().enumerate() {
                    *x = at((k * HOP + i) as isize - (FFT / 2) as isize) * window[i];
                }
                fft.process_with_scratch(&mut frame, &mut spectrum, &mut scratch).expect("buffers made by the planner");
                std::array::from_fn(|band| {
                    let (first, weights) = &filters[band];
                    let power: f32 = weights.iter().zip(&spectrum[*first..]).map(|(w, z)| w * z.norm_sqr()).sum();
                    power.max(1e-10).log10()
                })
            })
            .collect();
        let floor = frames.as_flattened().iter().copied().fold(f32::MIN, f32::max) - 8.;
        for x in frames.as_flattened_mut() {
            *x = (x.max(floor) + 4.) / 4.;
        }
        Self(frames)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `frames` frames from `start` on, a row for each band.
    pub fn window(&self, start: usize, frames: usize) -> Vec<f32> {
        let part = &self.0[start..start + frames];
        (0..BANDS).flat_map(|band| part.iter().map(move |frame| frame[band])).collect()
    }
}

/// Each mel band's weights and the first bin of the spectrum they start at (Slaney's scale, as librosa makes them).
fn filters() -> Vec<(usize, Vec<f32>)> {
    let edge = |k: usize| {
        let mel = 45.245640471924965 * k as f64 / (BANDS + 1) as f64;
        if mel >= 15. { 1000. * (6.4f64.ln() / 27. * (mel - 15.)).exp() } else { 200. / 3. * mel }
    };
    (0..BANDS)
        .map(|k| {
            let [lo, mid, hi] = [edge(k), edge(k + 1), edge(k + 2)];
            let weight = |bin: usize| {
                let hz = (bin * RATE) as f64 / FFT as f64;
                (((hz - lo) / (mid - lo)).min((hi - hz) / (hi - mid)).max(0.) * 2. / (hi - lo)) as f32
            };
            let first = (0..=FFT / 2).find(|&bin| weight(bin) > 0.).unwrap_or(0);
            (first, (first..=FFT / 2).map(weight).take_while(|w| *w > 0.).collect())
        })
        .collect()
}

/// The model's vocabulary: text to tokens and back.
pub struct Tokens {
    bytes: Vec<Vec<u8>>,
    numbers: HashMap<Vec<u8>, i32>,
}

/// A word and the tokens it is written with.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub tokens: usize,
}

impl Tokens {
    pub fn new(bytes: Vec<Vec<u8>>) -> Self {
        let numbers = bytes.iter().enumerate().map(|(k, b)| (b.clone(), k as i32)).collect();
        Self { bytes, numbers }
    }

    /// Text as tokens. Tokens are numbered in the order they are joined in, so the lowest number joins first.
    pub fn encode(&self, text: &str) -> Vec<i32> {
        static PIECE: OnceLock<Regex> = OnceLock::new();
        let piece = PIECE.get_or_init(|| Regex::new(r"'s|'t|'re|'ve|'m|'ll|'d| ?\p{L}+| ?\p{N}+| ?[^\s\p{L}\p{N}]+|\s+").expect("valid regex"));
        let mut out = Vec::new();
        for piece in piece.find_iter(text) {
            let bytes = piece.as_str().as_bytes();
            let mut ends: Vec<usize> = (0..=bytes.len()).collect();
            while let Some((_, k)) = (2..ends.len()).filter_map(|k| Some((*self.numbers.get(&bytes[ends[k - 2]..ends[k]])?, k))).min() {
                ends.remove(k - 1);
            }
            out.extend(ends.windows(2).filter_map(|w| self.numbers.get(&bytes[w[0]..w[1]])));
        }
        out
    }

    pub fn decode(&self, tokens: &[i32]) -> String {
        let bytes: Vec<u8> = tokens.iter().filter_map(|&t| self.bytes.get(t as usize)).flatten().copied().collect();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// The words that text tokens make, each with its own spaces and punctuation as the model wrote them.
    pub fn words(&self, tokens: &[i32], language: &str) -> Vec<Word> {
        let whole: Vec<char> = self.decode(tokens).chars().collect();
        let mut characters: Vec<Word> = Vec::new();
        let (mut start, mut offset) = (0, 0);
        for end in 1..=tokens.len() {
            // A token can hold part of a character: then it goes with the next one.
            let text = self.decode(&tokens[start..end]);
            let broken = text.chars().position(|c| c == char::REPLACEMENT_CHARACTER);
            if broken.is_none_or(|k| whole.get(offset + k) == Some(&char::REPLACEMENT_CHARACTER)) {
                offset += text.chars().count();
                characters.push(Word { text, tokens: end - start });
                start = end;
            }
        }
        if UNSPACED.contains(&language) {
            return characters;
        }
        let mut words: Vec<Word> = Vec::new();
        for part in characters {
            match words.last_mut() {
                Some(word) if !part.text.starts_with(' ') && !PUNCTUATION.contains(part.text.trim()) => {
                    word.text += &part.text;
                    word.tokens += part.tokens;
                }
                _ => words.push(part),
            }
        }
        words
    }
}

/// A word in the sound: seconds from the start of its window, or of the song.
#[derive(Clone, Debug, PartialEq)]
pub struct Timed {
    pub word: Word,
    pub start: f64,
    pub end: f64,
}

/// Words with the times their tokens give them. `ends`: when each token has been said.
pub fn timed(words: Vec<Word>, ends: &[f64]) -> Vec<Timed> {
    let mut said = 0;
    let at = |k: usize| if k == 0 { 0. } else { ends[k - 1] };
    words
        .into_iter()
        .map(|word| {
            let start = at(said);
            said += word.tokens;
            Timed { word, start, end: at(said) }
        })
        .collect()
}

/// A stretch the model wrote between two of its own times.
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub start: f64,
    pub end: f64,
    /// How many text tokens it has, and which of the window's tokens they are among.
    pub tokens: usize,
    pub words: Vec<Heard>,
}

/// A window's tokens parted at the model's own times: the stretches, where to listen next (a frame), and whether
/// nothing is said after the last of them.
pub fn stretches(tokens: &[i32], first_time: i32, seek: usize, frames: usize) -> (Vec<Stretch>, usize, bool) {
    let offset = seek as f64 * (HOP as f64 / RATE as f64);
    let is_time = |t: i32| t >= first_time;
    let position = |t: i32| (t - first_time) as f64;
    let ends_in_time = tokens.len() >= 2 && !is_time(tokens[tokens.len() - 2]) && is_time(tokens[tokens.len() - 1]);
    let mut cuts: Vec<usize> = (1..tokens.len()).filter(|&i| is_time(tokens[i]) && is_time(tokens[i - 1])).collect();
    let spoken = |part: &[i32]| part.iter().filter(|t| !is_time(**t)).count();
    if cuts.is_empty() {
        let last = tokens.iter().rev().find(|t| is_time(**t)).filter(|t| **t != first_time);
        let length = last.map_or(frames as f64 * (HOP as f64 / RATE as f64), |t| position(*t) * STEP);
        return (vec![Stretch { start: offset, end: offset + length, tokens: spoken(tokens), words: Vec::new() }], seek + frames, ends_in_time);
    }
    if ends_in_time {
        cuts.push(tokens.len());
    }
    let mut last = 0;
    let parts = cuts
        .iter()
        .map(|&cut| {
            let part = &tokens[last..cut];
            last = cut;
            let [start, end] = [part[0], part[part.len() - 1]].map(|t| offset + position(t) * STEP);
            Stretch { start, end, tokens: spoken(part), words: Vec::new() }
        })
        .collect();
    let next = if ends_in_time { seek + frames } else { seek + 2 * (tokens[last - 1] - first_time).max(0) as usize };
    (parts, next, ends_in_time)
}

/// Punctuation goes with the word it belongs to: an opening mark with the next one, a closing one with the last.
fn merge_punctuation(words: &mut [Timed]) {
    let take = |word: &mut Word| std::mem::replace(word, Word { text: String::new(), tokens: 0 });
    let mut following = words.len().saturating_sub(1);
    for i in (0..words.len().saturating_sub(1)).rev() {
        if words[i].word.text.starts_with(' ') && BEFORE_A_WORD.contains(words[i].word.text.trim()) {
            let mark = take(&mut words[i].word);
            let next = &mut words[following].word;
            next.text.insert_str(0, &mark.text);
            next.tokens += mark.tokens;
        } else {
            following = i;
        }
    }
    let mut previous = 0;
    for j in 1..words.len() {
        if !words[previous].word.text.ends_with(' ') && AFTER_A_WORD.contains(words[j].word.text.as_str()) {
            let mark = take(&mut words[j].word);
            let word = &mut words[previous].word;
            word.text += &mark.text;
            word.tokens += mark.tokens;
        } else {
            previous = j;
        }
    }
}

/// The words of a window given to its stretches, with times in the song. Words the model held far too long (over a
/// pause, at a sentence's end) are cut to about twice the usual length. `spoken`: when the last word before ended.
pub fn assign(parts: &mut [Stretch], mut words: Vec<Timed>, seek: usize, mut spoken: f64) {
    let mut lengths: Vec<f64> = words.iter().map(|w| w.end - w.start).filter(|d| *d != 0.).collect();
    lengths.sort_by(f64::total_cmp);
    let n = lengths.len();
    let usual = if n == 0 { 0. } else { ((lengths[(n - 1) / 2] + lengths[n / 2]) / 2.).min(0.7) };
    let longest = usual * 2.;
    if n > 0 {
        for i in 1..words.len() {
            if words[i].end - words[i].start > longest {
                if SENTENCE_ENDS.contains(words[i].word.text.as_str()) {
                    words[i].end = words[i].start + longest;
                } else if SENTENCE_ENDS.contains(words[i - 1].word.text.as_str()) {
                    words[i].start = words[i].end - longest;
                }
            }
        }
    }
    merge_punctuation(&mut words);
    let offset = seek as f64 / FPS;
    let mut words = words.into_iter();
    for part in parts {
        let mut taken = 0;
        let mut own: Vec<Heard> = Vec::new();
        while taken < part.tokens
            && let Some(w) = words.next()
        {
            taken += w.word.tokens;
            if !w.word.text.is_empty() {
                own.push(Heard { word: w.word.text, start: round2(offset + w.start), end: round2(offset + w.end) });
            }
        }
        if let [first, rest @ ..] = &mut own[..] {
            // The first words after a pause.
            let second = rest.first_mut();
            let too_long = first.end - first.start > longest || second.as_ref().is_some_and(|w| w.end - first.start > longest * 2.);
            if first.end - spoken > usual * 4. && too_long {
                if let Some(second) = second
                    && second.end - second.start > longest
                {
                    second.start = (second.end / 2.).max(second.end - longest);
                    first.end = second.start;
                }
                first.start = (first.end - longest).max(0.);
            }
            // The model's own times win over a word that is much too long.
            if part.start < first.end && part.start - 0.5 > first.start {
                first.start = (first.end - usual).min(part.start).max(0.);
            } else {
                part.start = first.start;
            }
            let last = own.last_mut().expect("it has a first word");
            if part.end > last.start && part.end + 0.5 < last.end {
                last.end = (last.start + usual).max(part.end);
            } else {
                part.end = last.end;
            }
            spoken = part.end;
        }
        part.words = own;
    }
}

/// The model and one song's sound, kept for both passes: hearing the words, then placing written lines.
pub struct Listener {
    model: Model,
    tokens: Tokens,
    language: CString,
    mel: Mel,
    seconds: f64,
}

impl Listener {
    /// `library`, `card` (None: listen on the processor) and `model`: where `speech` keeps them. `text`: the song's
    /// written lyrics, to know their language.
    pub fn new(library: &Path, card: Option<&Path>, model: &Path, song: &Path, text: &str) -> Result<Self, String> {
        let sound = decode(song)?;
        let mut model = Model::load(library, card, model)?;
        let language = if english(text) { c"en".to_owned() } else { language(&mut model, &sound)? };
        let tokens = Tokens::new(model.vocabulary());
        Ok(Self { model, tokens, language, mel: Mel::of(&sound), seconds: sound.len() as f64 / RATE as f64 })
    }
}

/// The language most of the first two minutes are in, or the first the model is sure of.
fn language(model: &mut Model, sound: &[f32]) -> Result<CString, String> {
    const WINDOWS: usize = 4;
    let mel = Mel::of(&sound[..sound.len().min(WINDOWS * WINDOW * HOP)]);
    let mut votes: Vec<(CString, usize)> = Vec::new();
    for start in (0..mel.len().min(WINDOWS * WINDOW)).step_by(WINDOW) {
        let (language, sure) = model.language(&mel.window(start, WINDOW.min(mel.len() - start)))?;
        if sure > 0.5 {
            return Ok(language);
        }
        match votes.iter_mut().find(|(l, _)| *l == language) {
            Some((_, n)) => *n += 1,
            None => votes.push((language, 1)),
        }
    }
    let most = votes.iter().map(|(_, n)| *n).max().unwrap_or(0);
    votes.into_iter().find(|(_, n)| *n == most).map(|(l, _)| l).ok_or_else(|| "the song has no sound".into())
}

impl Listener {
    pub fn on_card(&self) -> bool {
        self.model.on_card
    }
}

impl Ear for Listener {
    fn seconds(&self) -> f64 {
        self.seconds
    }

    /// Not told the lyrics: told, the model can write them into an instrumental stretch, and a wrong word does no harm
    /// here (`place` fixes the line).
    fn hear(&mut self, say: &mut dyn FnMut(f64)) -> Result<Vec<Heard>, String> {
        let frames = self.mel.len().saturating_sub(1);
        let mut out = Vec::new();
        let (mut seek, mut spoken) = (0, 0.);
        while seek < frames {
            let size = WINDOW.min(frames - seek);
            let said = self.model.hear(&self.mel.window(seek, size), &self.language)?;
            if said.is_empty() {
                seek += size;
                continue;
            }
            let ids: Vec<i32> = said.iter().map(|t| t.id).collect();
            let (mut parts, mut next, ends_in_time) = stretches(&ids, self.model.first_time, seek, size);
            let text: Vec<_> = said.iter().filter(|t| t.id < self.model.end_of_text).take(parts.iter().map(|p| p.tokens).sum()).collect();
            let ids: Vec<i32> = text.iter().map(|t| t.id).collect();
            let ends: Vec<f64> = text.iter().map(|t| t.end).collect();
            let words = timed(self.tokens.words(&ids, &self.language.to_string_lossy()), &ends);
            assign(&mut parts, words, seek, spoken);
            let end = parts.iter().rev().find_map(|p| p.words.last()).map(|w| w.end).or(parts.last().map(|p| p.end));
            if let Some(end) = end {
                if !ends_in_time && end > seek as f64 / FPS {
                    next = (end * FPS).round_ties_even() as usize;
                }
                spoken = end;
            }
            seek = if next > seek { next } else { seek + size };
            for part in parts.into_iter().filter(|p| p.start != p.end && p.tokens > 0) {
                say((part.end / self.seconds.max(1e-3)).min(1.));
                out.extend(part.words.into_iter().map(|w| Heard { word: w.word.trim().to_string(), ..w }).filter(|w| !w.word.is_empty()));
            }
        }
        Ok(out)
    }

    fn place(&mut self, text: &str, t0: f64, t1: f64) -> Result<Option<Vec<(f64, f64)>>, String> {
        let first = (t0 * FPS) as usize;
        let last = ((t1 * FPS) as usize).min(self.mel.len()).min(first + WINDOW);
        if last < first + 20 {
            return Ok(None);
        }
        let ids = self.tokens.encode(&format!(" {text}"));
        let Some(said) = self.model.place(&self.mel.window(first, last - first), &self.language, &ids)? else { return Ok(None) };
        let ends: Vec<f64> = said.iter().map(|t| t.end).collect();
        let words = timed(self.tokens.words(&ids, &self.language.to_string_lossy()), &ends);
        let offset = first as f64 / FPS;
        Ok((words.len() == text.split_whitespace().count()).then(|| words.iter().map(|w| (offset + w.start, offset + w.end)).collect()))
    }
}
