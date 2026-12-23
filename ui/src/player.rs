//! A whole song in memory, played through waveOut: it starts anywhere at once, and its position is the sound's own
//! clock (the samples the device has played), not the app's. The lyric timing editor uses it
//! (docs/LYRIC_TIMING_PLAN.md section 10), and the live preview; the Drops sheet keeps its short clips.

use std::path::{Path, PathBuf};
use std::ptr::{addr_of, null_mut};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui;
use windows_sys::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEOUT, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveOutClose, waveOutGetPosition, waveOutOpen,
    waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader, waveOutWrite,
};
use windows_sys::Win32::Media::{MMTIME, TIME_BYTES, TIME_MS, TIME_SAMPLES};

use crate::engine::Engine;

/// 16-bit PCM, interleaved.
pub struct Sound {
    pub samples: Vec<i16>,
    pub rate: u32,
    pub channels: u16,
}

impl Sound {
    /// A WAV file's 16-bit PCM (what `stviz.api audio` writes).
    pub fn read_wav(path: &Path) -> Result<Sound, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::parse_wav(&bytes)
    }

    pub fn parse_wav(bytes: &[u8]) -> Result<Sound, String> {
        if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err("not a WAV file".into());
        }
        let u16_at = |p: usize| u16::from_le_bytes([bytes[p], bytes[p + 1]]);
        let u32_at = |p: usize| u32::from_le_bytes([bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]]);
        let (mut pos, mut format) = (12usize, None);
        while pos + 8 <= bytes.len() {
            let (id, size) = (&bytes[pos..pos + 4], u32_at(pos + 4) as usize);
            let body = pos + 8;
            if id == b"fmt " && body + 16 <= bytes.len() {
                format = Some((u16_at(body), u16_at(body + 2), u32_at(body + 4), u16_at(body + 14)));
            } else if id == b"data" {
                let Some((tag, channels, rate, bits)) = format else { return Err("a WAV file without its format".into()) };
                if !(tag == 1 || tag == 0xFFFE) || bits != 16 || channels == 0 || rate == 0 {
                    return Err(format!("a WAV file this player does not read ({bits}-bit, format {tag})"));
                }
                // A size the writer could not fill in (a pipe) runs to the end of the file.
                let end = if size == 0 || size == u32::MAX as usize { bytes.len() } else { (body + size).min(bytes.len()) };
                let samples = bytes[body..end].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                return Ok(Sound { samples, rate, channels });
            }
            pos = body + size + (size & 1);
        }
        Err("a WAV file without sound".into())
    }

    pub fn seconds(&self) -> f64 {
        self.samples.len() as f64 / self.channels.max(1) as f64 / self.rate.max(1) as f64
    }

    /// The loudness in `points` columns, 0..1: each column's RMS, over the song's loud end (its 98th percentile).
    pub fn level(&self, points: usize) -> Vec<f32> {
        let ch = self.channels.max(1) as usize;
        let frames = self.samples.len() / ch;
        if frames == 0 || points == 0 {
            return Vec::new();
        }
        let mut out: Vec<f32> = (0..points)
            .map(|k| {
                let (a, b) = (k * frames / points, ((k + 1) * frames / points).max(k * frames / points + 1).min(frames));
                let mut sum = 0.0f64;
                for f in a..b {
                    let s: f64 = self.samples[f * ch..f * ch + ch].iter().map(|&x| x as f64).sum::<f64>() / ch as f64;
                    sum += s * s;
                }
                ((sum / (b - a).max(1) as f64).sqrt() / 32768.0) as f32
            })
            .collect();
        let mut sorted = out.clone();
        sorted.sort_by(f32::total_cmp);
        let top = sorted[(sorted.len() as f32 * 0.98) as usize].max(1e-4);
        for v in &mut out {
            *v = (*v / top).clamp(0.0, 1.0);
        }
        out
    }
}

/// Plays a `Sound` from any second. One device, opened at the first play; dropped, it stops and closes.
pub struct Player {
    sound: Sound,
    out: HWAVEOUT,
    /// The one buffer queued: the samples from `from` to the end. Boxed: the device holds its address while it plays.
    header: Box<WAVEHDR>,
    queued: bool,
    from: f64,
    /// When it was queued: the clock of a device that cannot say how much it has played.
    started: Option<Instant>,
    /// Where it stopped (paused, or not started yet).
    at: f64,
}

impl Player {
    pub fn new(sound: Sound) -> Player {
        Player { sound, out: null_mut(), header: Box::default(), queued: false, from: 0.0, started: None, at: 0.0 }
    }

    pub fn seconds(&self) -> f64 {
        self.sound.seconds()
    }

    fn open(&mut self) -> Result<(), String> {
        if !self.out.is_null() {
            return Ok(());
        }
        let (ch, rate) = (self.sound.channels, self.sound.rate);
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: ch,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * ch as u32 * 2,
            nBlockAlign: ch * 2,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut out: HWAVEOUT = null_mut();
        // SAFETY: format lives through the call; no callback.
        let err = unsafe { waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
        if err != 0 || out.is_null() {
            return Err(format!("no sound device (waveOut error {err})"));
        }
        self.out = out;
        Ok(())
    }

    /// Stops the buffer that plays and gives it back (the device lets go of its address).
    fn release(&mut self) {
        if self.out.is_null() || !self.queued {
            return;
        }
        // SAFETY: the header was prepared on this device; after the reset the device no longer uses it.
        unsafe {
            waveOutReset(self.out);
            waveOutUnprepareHeader(self.out, &mut *self.header, size_of::<WAVEHDR>() as u32);
        }
        self.queued = false;
    }

    /// Plays from `t` seconds to the end.
    pub fn play_from(&mut self, t: f64) -> Result<(), String> {
        self.open()?;
        self.release();
        let ch = self.sound.channels.max(1) as usize;
        let frames = self.sound.samples.len() / ch;
        let first = ((t.max(0.0) * self.sound.rate as f64) as usize).min(frames);
        self.from = first as f64 / self.sound.rate as f64;
        self.at = self.from;
        if first >= frames {
            return Ok(());
        }
        let data = &self.sound.samples[first * ch..frames * ch];
        *self.header = WAVEHDR { lpData: data.as_ptr() as *mut u8, dwBufferLength: (data.len() * 2) as u32, ..WAVEHDR::default() };
        // SAFETY: the samples and the boxed header stay put until release() (a new play, a pause, or the drop).
        unsafe {
            let size = size_of::<WAVEHDR>() as u32;
            let err = waveOutPrepareHeader(self.out, &mut *self.header, size);
            if err != 0 {
                return Err(format!("the sound device refused the song (waveOut error {err})"));
            }
            self.queued = true;
            self.started = Some(Instant::now());
            let err = waveOutWrite(self.out, &mut *self.header, size);
            if err != 0 {
                self.release();
                return Err(format!("the sound device refused the song (waveOut error {err})"));
            }
        }
        Ok(())
    }

    pub fn pause(&mut self) {
        if self.playing() {
            self.at = self.position();
        }
        self.release();
    }

    /// Playing, and not at the end yet.
    pub fn playing(&self) -> bool {
        // SAFETY: the device sets the flag in the boxed header; read it as it is now.
        self.queued && unsafe { std::ptr::read_volatile(addr_of!(self.header.dwFlags)) } & WHDR_DONE == 0
    }

    /// Where the sound is, in seconds of the song: while it plays, by the device's count of what it has played (in
    /// samples; a driver that does not count them answers in bytes or milliseconds), else by the wall clock.
    pub fn position(&self) -> f64 {
        if !self.queued {
            return self.at;
        }
        if !self.playing() {
            return self.seconds();
        }
        let mut time = MMTIME { wType: TIME_SAMPLES, ..MMTIME::default() };
        // SAFETY: a plain out-parameter.
        let err = unsafe { waveOutGetPosition(self.out, &mut time, size_of::<MMTIME>() as u32) };
        let rate = self.sound.rate.max(1) as f64;
        // SAFETY: wType says which member of the union the device filled in.
        let played = match time.wType {
            _ if err != 0 => None,
            TIME_SAMPLES => Some(unsafe { time.u.sample } as f64 / rate),
            TIME_BYTES => Some(unsafe { time.u.cb } as f64 / (rate * self.sound.channels.max(1) as f64 * 2.0)),
            TIME_MS => Some(unsafe { time.u.ms } as f64 / 1000.0),
            _ => None,
        };
        let played = played.unwrap_or_else(|| self.started.map_or(0.0, |t| t.elapsed().as_secs_f64()));
        (self.from + played).min(self.seconds())
    }

    /// Its time goes by without a sound (a development aid).
    pub fn mute(&mut self) {
        self.sound.samples.fill(0);
    }

    /// Where it stopped, for the playhead of a paused song.
    pub fn set_position(&mut self, t: f64) {
        if !self.playing() {
            self.release();
            self.at = t.clamp(0.0, self.seconds());
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.release();
        if !self.out.is_null() {
            // SAFETY: nothing is queued any more.
            unsafe { waveOutClose(self.out) };
        }
    }
}

/// In the name of the file a whole song is cut to.
pub const WHOLE: &str = "-whole-";

/// A whole song on its way from the engine, which cuts it to a WAV file, into a player.
#[derive(Default)]
pub enum Whole {
    #[default]
    None,
    /// Asked of the engine, as this file, and when.
    Asked(PathBuf, Instant),
    /// Read into memory off the window's thread, with its loudness.
    Reading(Receiver<Result<(Sound, Vec<f32>), String>>),
    Ready(Player),
    Failed(String),
}

impl Whole {
    /// All of `song`, asked of the engine.
    pub fn ask(engine: &Engine, song: &str) -> Whole {
        let key: String = song.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
        // Each ask its own file: a song chosen again while its first cut is still coming is not written over meanwhile.
        static ASKED: AtomicU64 = AtomicU64::new(0);
        let n = ASKED.fetch_add(1, Ordering::Relaxed);
        let out = crate::cache::data_dir().join("audio").join(format!("{key}{WHOLE}{}-{n}.wav", std::process::id()));
        engine.audio(song, 0.0, 1800.0, &out); // the engine cuts what there is, up to 30 minutes
        Whole::Asked(out, Instant::now())
    }

    /// The engine's answer about the file `asked`. False: another one is waited for here.
    pub fn arrived(&mut self, asked: &Path, result: &Result<(PathBuf, f64), String>, ctx: &egui::Context) -> bool {
        if !matches!(self, Whole::Asked(out, _) if out == asked) {
            return false;
        }
        *self = match result {
            Ok((path, _)) => {
                let (tx, rx) = channel();
                let (path, ctx) = (path.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let read = Sound::read_wav(&path).map(|s| {
                        let level = s.level(2400);
                        (s, level)
                    });
                    let _ = std::fs::remove_file(&path);
                    let _ = tx.send(read);
                    ctx.request_repaint();
                });
                Whole::Reading(rx)
            }
            Err(message) => Whole::Failed(message.clone()),
        };
        true
    }

    /// What time brings: the song read into its player, whose loudness it then gives once; or a cut that never came.
    pub fn tick(&mut self, ctx: &egui::Context) -> Option<Vec<f32>> {
        match self {
            // The engine cuts a song in seconds. Stuck (a drive gone, a broken file): said, with Try again.
            Whole::Asked(_, since) if since.elapsed() > Duration::from_secs(150) => *self = Whole::Failed("the song took too long to cut".into()),
            Whole::Asked(..) => ctx.request_repaint_after(Duration::from_secs(1)),
            Whole::Reading(rx) => match rx.try_recv() {
                Ok(Ok((sound, level))) => {
                    *self = Whole::Ready(Player::new(sound));
                    return Some(level);
                }
                Ok(Err(message)) => *self = Whole::Failed(message),
                Err(TryRecvError::Disconnected) => *self = Whole::Failed("the song could not be read".into()),
                Err(TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(50)),
            },
            _ => {}
        }
        None
    }

    /// True: the engine answered about a whole song nobody waits for any more (another was chosen, a sheet closed). It is
    /// tens of MB, and goes.
    pub fn unwanted(asked: &Path, result: &Result<(PathBuf, f64), String>) -> bool {
        let whole = asked.file_name().is_some_and(|n| n.to_string_lossy().contains(WHOLE));
        if let (true, Ok((path, _))) = (whole, result) {
            let _ = std::fs::remove_file(path);
        }
        whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(frames: usize, rate: u32) -> Vec<u8> {
        let data: Vec<u8> = (0..frames * 2).flat_map(|k| (((k / 2) % 100) as i16 * 300).to_le_bytes()).collect();
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + data.len() as u32 + 12).to_le_bytes());
        out.extend(b"WAVE");
        out.extend(b"LIST");
        out.extend(4u32.to_le_bytes());
        out.extend(b"INFO");
        out.extend(b"fmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(1u16.to_le_bytes());
        out.extend(2u16.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * 4).to_le_bytes());
        out.extend(4u16.to_le_bytes());
        out.extend(16u16.to_le_bytes());
        out.extend(b"data");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn a_wav_is_read_past_its_other_chunks_and_measured() {
        let s = Sound::parse_wav(&wav(48000 * 3, 48000)).unwrap();
        assert_eq!((s.rate, s.channels), (48000, 2));
        assert!((s.seconds() - 3.0).abs() < 1e-9);
        let level = s.level(30);
        assert_eq!(level.len(), 30);
        assert!(level.iter().all(|v| (0.0..=1.0).contains(v)) && level.iter().any(|v| *v > 0.9));
        assert!(Sound::parse_wav(b"RIFF\0\0\0\0WAVEdata").is_err());
    }

    /// Plays 4 s of silence through the sound device: its clock gains what the wall clock does (needs a device).
    #[test]
    #[ignore]
    fn the_player_keeps_time_with_the_sound() {
        let mut p = Player::new(Sound { samples: vec![0; 48000 * 2 * 4], rate: 48000, channels: 2 });
        p.play_from(1.0).unwrap();
        let start = std::time::Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(2000));
        let (heard, wall) = (p.position() - 1.0, start.elapsed().as_secs_f64());
        assert!(p.playing() && (heard - wall).abs() < 0.1, "clock {heard:.3} s, wall {wall:.3} s");
        p.pause();
        let at = p.position();
        assert!(!p.playing() && (at - 1.0 - heard).abs() < 0.1, "paused at {at}");
        p.play_from(3.5).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(800));
        assert!(!p.playing() && p.position() == 4.0, "it stops at the end: {}", p.position());
    }

    /// The engine's answer goes to the one that waits for it. A whole song nobody waits for any more is deleted, and a
    /// clip of the Drops sheet is left alone.
    #[test]
    fn a_whole_song_reaches_the_one_who_asked() {
        let (ctx, dir) = (egui::Context::default(), std::env::temp_dir().join(format!("waveform-whole-{}", std::process::id())));
        std::fs::create_dir_all(&dir).unwrap();
        let (mine, other) = (dir.join(format!("Mine{WHOLE}1.wav")), dir.join(format!("Other{WHOLE}2.wav")));
        let clip = dir.join("drop-clip.wav");
        for file in [&mine, &other, &clip] {
            std::fs::write(file, wav(48000, 48000)).unwrap();
        }
        let answer = |file: &PathBuf| Ok((file.clone(), 0.0));
        let mut whole = Whole::Asked(mine.clone(), Instant::now());
        assert!(!whole.arrived(&other, &answer(&other), &ctx) && matches!(whole, Whole::Asked(..)));
        assert!(whole.arrived(&mine, &answer(&mine), &ctx));
        let since = Instant::now();
        let level = loop {
            if let Some(level) = whole.tick(&ctx) {
                break level;
            }
            assert!(since.elapsed() < Duration::from_secs(20), "the song was never read");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(level.len(), 2400);
        assert!(matches!(&whole, Whole::Ready(p) if (p.seconds() - 1.0).abs() < 1e-9));
        assert!(!mine.exists(), "its file goes once it is in memory");
        assert!(Whole::unwanted(&other, &answer(&other)) && !other.exists());
        assert!(!Whole::unwanted(&clip, &answer(&clip)) && clip.exists());
        let mut late = Whole::Asked(mine.clone(), Instant::now());
        assert!(late.arrived(&mine, &Err("no such song".into()), &ctx) && matches!(late, Whole::Failed(why) if why == "no such song"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_paused_player_keeps_its_place() {
        let mut p = Player::new(Sound::parse_wav(&wav(48000, 48000)).unwrap());
        assert!(!p.playing());
        p.set_position(0.5);
        assert_eq!(p.position(), 0.5);
        p.set_position(9.0);
        assert_eq!(p.position(), 1.0);
    }
}
