//! Videos in pieces. A video being made is a folder beside it (`Song.part`), written so that all but its last moment is
//! good if the render is stopped: the next render goes on from there. And some seconds of a finished video can be made
//! again: they are set between the others, which are copied as they are.
//!
//! The encoders begin a new block at least every half second (`-g`), and nothing in a block needs another one. So a video
//! can be cut where a block begins and joined there, and nothing is encoded twice.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::config;
use crate::encode;
use crate::flash::CELLS;

/// A stopped render that got less far than this, in seconds, is begun again.
const WORTH: usize = 2;

/// Where the blocks of a video begin.
#[derive(Debug)]
pub struct Blocks {
    /// The frames it has, up to the first that is missing.
    pub frames: usize,
    /// No frame is missing or there twice.
    pub complete: bool,
    /// The first frame of each block, and when that is decoded, in seconds.
    starts: Vec<(usize, f64)>,
    /// When its first frame shows. In a video that was begun before that was known it is not 0.
    first: f64,
}

impl Blocks {
    pub fn read(video: &Path, fps: u32) -> Result<Self, String> {
        let mut cmd = encode::quiet_command("ffprobe");
        cmd.args(["-v", "error", "-select_streams", "v:0", "-show_entries", "packet=pts_time,dts_time,flags", "-of", "csv=p=0"]).arg(video);
        // It fails at the end of a file that was cut short, after it has told of what is there.
        let out = encode::run_with_timeout(cmd, Duration::from_secs(300)).map_err(|e| format!("{} could not be read ({e})", name(video)))?;
        Ok(Self::parse(&String::from_utf8_lossy(&out.stdout), fps))
    }

    fn parse(packets: &str, fps: u32) -> Self {
        let times = |line: &str| {
            let mut fields = line.split(',');
            let mut time = || fields.next()?.trim().parse::<f64>().ok();
            Some((time()?, time()?, fields.next()?.contains('K')))
        };
        let packets: Vec<Option<(f64, f64, bool)>> = packets.lines().map(times).collect();
        let first = packets.iter().flatten().map(|packet| packet.0).fold(f64::INFINITY, f64::min);
        let (mut seen, mut starts, mut even) = (vec![], vec![], true);
        for packet in packets {
            let frame = |shown: f64| Some((shown - first) * f64::from(fps)).filter(|frame| (frame - frame.round()).abs() < 0.1);
            let Some((frame, decoded, begins)) = packet.and_then(|(shown, decoded, key)| Some((frame(shown)?.round() as usize, decoded, key))) else {
                even = false;
                continue;
            };
            seen.push(frame);
            if begins {
                starts.push((frame, decoded));
            }
        }
        seen.sort_unstable();
        let frames = seen.iter().enumerate().position(|(i, &frame)| i != frame).unwrap_or(seen.len());
        starts.retain(|&(frame, _)| frame < frames);
        Self { frames, complete: even && frames == seen.len(), starts, first }
    }

    /// The first frame of the block that frame `i` is in.
    pub fn before(&self, i: usize) -> usize {
        self.starts.iter().rev().find(|(frame, _)| *frame <= i).map_or(0, |(frame, _)| *frame)
    }

    /// The first block from frame `i` on, or the end of the video.
    pub fn after(&self, i: usize) -> usize {
        self.starts.iter().find(|(frame, _)| *frame >= i).map_or(self.frames, |(frame, _)| *frame)
    }

    /// The frames in blocks that another one follows. The last block of a file may have been cut short.
    fn whole(&self) -> usize {
        self.starts.last().map_or(0, |(frame, _)| *frame)
    }

    /// Some of the video's frames. They begin and end where blocks do.
    pub fn piece(&self, file: &Path, frames: Range<usize>) -> Option<Piece> {
        let begins = |i: usize| self.starts.iter().find(|(frame, _)| *frame == i);
        begins(frames.start)?;
        let ends = if frames.end == self.frames { None } else { Some(begins(frames.end)?.1) };
        Some(Piece { file: file.to_path_buf(), frames, first: self.first, ends })
    }
}

/// Some frames of a video file.
#[derive(Clone, Debug)]
pub struct Piece {
    file: PathBuf,
    frames: Range<usize>,
    /// When the file's first frame shows.
    first: f64,
    /// When the first frame after them is decoded. `None`: they are the file's last.
    ends: Option<f64>,
}

impl Piece {
    /// Its entry in a list for ffmpeg's `concat`.
    fn entry(&self, fps: u32) -> String {
        let at = |frame: usize| frame as f64 / f64::from(fps);
        // In quotes, where only a quote means something else than itself.
        let mut lines = format!("file '{}'\n", self.file.to_string_lossy().replace('\'', r"'\''"));
        if self.frames.start > 0 {
            lines += &format!("inpoint {:.6}\n", self.first + at(self.frames.start));
        }
        if let Some(ends) = self.ends {
            // A little sooner: rounded up, it would let that frame in.
            lines += &format!("outpoint {:.6}\n", ends - 0.25 / f64::from(fps));
        }
        lines + &format!("duration {:.6}\n", at(self.frames.len()))
    }
}

/// Join pieces to one video with the sound of `sound`. Nothing is encoded again. `list` is a file to write for ffmpeg.
pub fn join(pieces: &[Piece], sound: &Path, fps: u32, list: &Path, out: &Path) -> Result<(), String> {
    let text: String = std::iter::once("ffconcat version 1.0\n".to_string()).chain(pieces.iter().map(|p| p.entry(fps))).collect();
    fs::write(list, text).map_err(|e| format!("{}: {e}", list.display()))?;
    let mut cmd = encode::quiet_command("ffmpeg");
    // Its own clock would move the picture by the moment of silence every AAC sound begins with.
    cmd.args(["-y", "-v", "error", "-copyts", "-f", "concat", "-safe", "0", "-i"]).arg(list).arg("-i").arg(sound);
    cmd.args(["-map", "0:v:0", "-map", "1:a:0", "-c", "copy", "-movflags", "+faststart"]).arg(out);
    let done = encode::run_with_timeout(cmd, Duration::from_secs(3600)).map_err(|e| format!("the video could not be put together ({e})"))?;
    if !done.status.success() {
        return Err(format!("the video could not be put together (disk full?): {}", String::from_utf8_lossy(&done.stderr).trim()));
    }
    let (made, asked) = (Blocks::read(out, fps)?, pieces.iter().map(|p| p.frames.len()).sum::<usize>());
    if made.complete && made.frames == asked { Ok(()) } else { Err(format!("the video could not be put together: it has {} of {asked} frames", made.frames)) }
}

/// The folder of a video that is being made.
pub struct Unfinished {
    dir: PathBuf,
    fps: u32,
    /// What there is of it already, in order.
    pieces: Vec<Piece>,
    /// How many frames that is.
    pub begun: usize,
    /// Each frame's light (`flash::luminance`): the flash check needs those of the whole video.
    light: File,
}

const MADE_OF: &str = "made of.json";
const LIGHT: &str = "light";
const SOUND: &str = "sound.mp4";
const LIST: &str = "pieces.txt";
const WHOLE: &str = "whole.mp4";

impl Unfinished {
    /// Where the video `out` is while it is made.
    pub fn place(out: &Path) -> PathBuf {
        out.with_extension("part")
    }

    /// Begin the video `out`, or go on with it. `made_of` says what it is made of. What a stopped render left is used if
    /// its "key" is the same one, and goes if it is not.
    pub fn open(out: &Path, made_of: &Value, fps: u32) -> Result<Self, String> {
        let dir = Self::place(out);
        let trouble = |e: std::io::Error| format!("{}: {e}", dir.display());
        let same = made_of["key"].is_string() && note(&dir).is_some_and(|had| had["key"] == made_of["key"]);
        let left = if same { left_in(&dir, fps) } else { None };
        if left.is_none() {
            discard(&dir)?;
            fs::create_dir_all(&dir).map_err(trouble)?;
        }
        config::write_atomic(&dir.join(MADE_OF), made_of.to_string().as_bytes()).map_err(trouble)?;
        let light = File::options().read(true).write(true).create(true).truncate(false).open(dir.join(LIGHT)).map_err(trouble)?;
        let (pieces, begun) = left.unwrap_or_default();
        light.set_len((begun * CELLS * 4) as u64).map_err(trouble)?;
        Ok(Self { dir, fps, pieces, begun, light })
    }

    /// The file for the frames from the first missing one on.
    pub fn next(&self) -> PathBuf {
        self.dir.join(format!("{}.mp4", self.begun))
    }

    /// The song's sound as the video has it, and the file it is until it is whole.
    pub fn sound(&self) -> [PathBuf; 2] {
        [self.dir.join(SOUND), self.dir.join("sound.part.mp4")]
    }

    /// The light of the frames that are there.
    pub fn light(&mut self) -> Result<Vec<[f32; CELLS]>, String> {
        let mut bytes = Vec::new();
        self.light.seek(SeekFrom::Start(0)).and_then(|_| self.light.read_to_end(&mut bytes)).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let number = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        Ok(bytes.chunks_exact(CELLS * 4).map(|frame| std::array::from_fn(|k| number(&frame[k * 4..]))).collect())
    }

    /// Keep the light of the frame that comes next.
    pub fn keep(&mut self, light: &[f32; CELLS]) -> Result<(), String> {
        let bytes: Vec<u8> = light.iter().flat_map(|x| x.to_le_bytes()).collect();
        self.light.write_all(&bytes).map_err(|e| format!("{}: {e}", self.dir.display()))
    }

    /// Put the video together from what was there and what `next` holds now, `frames` in all.
    pub fn whole(&self, frames: usize) -> Result<PathBuf, String> {
        let (next, out) = (self.next(), self.dir.join(WHOLE));
        let made = Blocks::read(&next, self.fps)?;
        let last = Some(made).filter(|m| m.complete && self.begun + m.frames == frames).and_then(|m| m.piece(&next, 0..m.frames));
        let last = last.ok_or("ffmpeg did not write every frame")?;
        let pieces: Vec<_> = self.pieces.iter().cloned().chain([last]).collect();
        join(&pieces, &self.sound()[0], self.fps, &self.dir.join(LIST), &out)?;
        Ok(out)
    }

    /// Set the frames that `next` holds into the video `old`, from its frame `at` on, in place of its own.
    pub fn inserted(&self, old: &Path, blocks: &Blocks, at: Range<usize>) -> Result<PathBuf, String> {
        let (next, out) = (self.next(), self.dir.join(WHOLE));
        let made = Blocks::read(&next, self.fps)?;
        let new = Some(made).filter(|m| m.complete && m.frames == at.len()).and_then(|m| m.piece(&next, 0..m.frames));
        let new = new.ok_or("ffmpeg did not write every frame")?;
        let mut pieces = vec![new];
        let kept = |frames| blocks.piece(old, frames).ok_or("the video cannot be cut there");
        if at.start > 0 {
            pieces.insert(0, kept(0..at.start)?);
        }
        if at.end < blocks.frames {
            pieces.push(kept(at.end..blocks.frames)?);
        }
        join(&pieces, old, self.fps, &self.dir.join(LIST), &out)?;
        Ok(out)
    }

    /// Take the folder away.
    pub fn discard(self) -> Result<(), String> {
        let Self { dir, light, .. } = self;
        drop(light);
        discard(&dir)
    }
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// What the video in this folder is made of.
fn note(dir: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(dir.join(MADE_OF)).ok()?).ok()
}

/// The pieces in a folder and how many frames they are, if they are worth going on with. Each file is named by the first
/// of its frames. The last one ends with its last whole block, the others where the next one goes on.
fn left_in(dir: &Path, fps: u32) -> Option<(Vec<Piece>, usize)> {
    let lit = fs::metadata(dir.join(LIGHT)).ok()?.len() as usize / (CELLS * 4);
    let mut files: Vec<(usize, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| Some((config::stem_str(&entry.path()).parse().ok()?, entry.path())))
        .filter(|(_, file)| file.extension().is_some_and(|e| e == "mp4"))
        .collect();
    files.sort();
    let (mut pieces, mut begun) = (vec![], 0);
    for (k, (from, file)) in files.iter().enumerate() {
        if *from != begun {
            return None;
        }
        let blocks = Blocks::read(file, fps).ok()?;
        let frames = match files.get(k + 1) {
            Some((next, _)) => next.checked_sub(*from)?,
            None => blocks.before(blocks.whole().min(lit.checked_sub(*from)?)),
        };
        if frames == 0 {
            break; // the last file: the next one takes its name
        }
        pieces.push(blocks.piece(file, 0..frames)?);
        begun += frames;
    }
    // The end of a file may not have reached the disk when the computer lost its power.
    let sound = pieces.last().is_some_and(|piece| shows(piece, fps));
    (begun >= WORTH * fps as usize && sound).then_some((pieces, begun))
}

/// Whether the last second of a piece can be decoded.
fn shows(piece: &Piece, fps: u32) -> bool {
    let frames = piece.frames.len().min(fps as usize);
    let from = (piece.frames.end - frames) as f64 / f64::from(fps);
    let mut cmd = encode::quiet_command("ffmpeg");
    cmd.args(["-v", "error", "-ss", &format!("{from:.4}"), "-i"]).arg(&piece.file);
    cmd.args(["-map", "0:v:0", "-frames:v", &frames.to_string(), "-f", "framecrc", "-"]);
    let decoded = |text: &[u8]| String::from_utf8_lossy(text).lines().filter(|line| !line.starts_with('#')).count();
    encode::run_with_timeout(cmd, Duration::from_secs(60)).is_ok_and(|out| decoded(&out.stdout) == frames)
}

/// Take the folder of an unfinished video away. Only what a render writes there goes.
pub fn discard(dir: &Path) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(dir) else { return Ok(()) };
    let trouble = |e: std::io::Error| format!("{}: {e}", dir.display());
    let own = |file: &Path| file.extension().is_some_and(|e| e == "mp4") || [MADE_OF, LIGHT, LIST].contains(&name(file).as_str());
    for file in entries.flatten().map(|entry| entry.path()).filter(|file| own(file)) {
        // ffmpeg lets go of a file a moment after it is stopped.
        let mut tries = 0;
        while let Err(e) = fs::remove_file(&file) {
            tries += 1;
            if e.kind() == std::io::ErrorKind::NotFound {
                break;
            } else if tries > 40 {
                return Err(trouble(e));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    match fs::remove_dir(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound && fs::read_dir(dir).is_ok_and(|mut left| left.next().is_none()) => Err(trouble(e)),
        _ => Ok(()),
    }
}

/// What stopped renders of the song `title` left in the videos folder: each folder with what it says it is made of.
pub fn left_of(out_dir: &Path, title: &str) -> Vec<(PathBuf, Value)> {
    let Ok(entries) = fs::read_dir(out_dir) else { return vec![] };
    let folders = entries.flatten().map(|entry| entry.path()).filter(|p| p.extension().is_some_and(|e| e == "part") && p.is_dir());
    folders.filter_map(|dir| note(&dir).filter(|note| note["title"] == title).map(|note| (dir, note))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("waveform-pieces-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn ffmpeg(args: &[&str], out: &Path) -> String {
        let mut cmd = encode::quiet_command("ffmpeg");
        cmd.args(["-v", "error", "-y"]).args(args).arg(out);
        let done = encode::run_with_timeout(cmd, Duration::from_secs(60)).unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        String::from_utf8_lossy(&done.stdout).into_owned()
    }

    /// The checksum of each frame of a video, or of each packet of its sound.
    fn sums(video: &Path, stream: &str) -> Vec<String> {
        let copy: &[&str] = if stream == "0:a" { &["-c", "copy"] } else { &[] };
        let args = [&["-copyts", "-i", video.to_str().unwrap(), "-map", stream], copy, &["-f", "framemd5"]].concat();
        ffmpeg(&args, Path::new("-")).lines().filter(|l| !l.starts_with('#')).map(|l| l.rsplit(',').next().unwrap().trim().to_string()).collect()
    }

    #[test]
    fn blocks_are_read_from_the_packets() {
        // In the order they are stored: a block's first frame, then those after it, not in turn.
        let packets = "0.000000,-0.033333,K__\n0.033333,-0.016667,___\n0.016667,0.000000,___\n0.050000,0.016667,K__\n0.066667,0.033333,___\n";
        let blocks = Blocks::parse(packets, 60);
        assert_eq!((blocks.frames, blocks.complete, blocks.whole()), (5, true, 3));
        assert_eq!([0, 2, 3, 4].map(|i| blocks.before(i)), [0, 0, 3, 3]);
        assert_eq!([0, 1, 3, 4].map(|i| blocks.after(i)), [0, 3, 3, 5]);
        let file = Path::new("Don't.mp4");
        assert!(blocks.piece(file, 0..2).is_none() && blocks.piece(file, 1..5).is_none());
        assert_eq!(blocks.piece(file, 0..3).unwrap().entry(60), "file 'Don'\\''t.mp4'\noutpoint 0.012500\nduration 0.050000\n");
        assert_eq!(blocks.piece(file, 3..5).unwrap().entry(60), "file 'Don'\\''t.mp4'\ninpoint 0.050000\nduration 0.033333\n");

        // Cut short in its last block: frame 4 is there, frame 3 is not.
        let short = Blocks::parse("0.000000,-0.033333,K__\n0.016667,0.000000,___\n0.033333,0.016667,K__\n0.066667,0.033333,___\n", 60);
        assert_eq!((short.frames, short.complete, short.whole()), (3, false, 2));
        assert!(!Blocks::parse("0.000000,0.000000,K__\n0.025000,0.016667,___\n", 60).complete, "a frame between two");
        assert_eq!(Blocks::parse("", 60).whole(), 0);

        // Its first frame shows two frames late, as in a video that is still being written.
        let late = Blocks::parse("0.033333,0.000000,K__\n0.050000,0.016667,___\n0.066667,0.033333,K__\n", 60);
        assert_eq!((late.frames, late.complete, late.whole()), (3, true, 2));
        assert_eq!(late.piece(file, 2..3).unwrap().entry(60), "file 'Don'\\''t.mp4'\ninpoint 0.066666\nduration 0.016667\n");
    }

    #[test]
    fn only_what_a_render_wrote_goes() {
        let dir = folder("discard");
        let part = Unfinished::place(&dir.join("Song (v1.2).mp4"));
        assert!(part.ends_with("Song (v1.2).part"));
        fs::create_dir_all(&part).unwrap();
        for file in ["0.mp4", "480.mp4", "sound.mp4", LIGHT, LIST] {
            fs::write(part.join(file), "x").unwrap();
        }
        fs::write(part.join(MADE_OF), json!({ "title": "Song", "key": "k" }).to_string()).unwrap();
        assert_eq!(left_of(&dir, "Song"), [(part.clone(), json!({ "title": "Song", "key": "k" }))]);
        assert!(left_of(&dir, "Other").is_empty());
        fs::write(part.join("mine.txt"), "x").unwrap();
        discard(&part).unwrap();
        assert_eq!(fs::read_dir(&part).unwrap().count(), 1, "a file someone else put there stays");
        fs::remove_file(part.join("mine.txt")).unwrap();
        discard(&part).unwrap();
        assert!(!part.exists());
        discard(&part).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Every frame stays at its time and every packet of the sound where it was, whatever is cut out.
    #[test]
    #[ignore = "needs ffmpeg"]
    fn frames_are_set_into_a_video_and_the_others_stay_as_they_are() {
        for fps in [30, 60] {
            let dir = folder(&format!("insert-{fps}"));
            let (old, out) = (dir.join("It's old.mp4"), dir.join("New.mp4"));
            let video = |filter: &str, seconds: f64| format!("testsrc2=s=128x72:r={fps}:d={seconds},{filter}format=yuv420p");
            let (gop, tone) = ((fps / 2).to_string(), "sine=f=300:r=48000:d=8");
            let x264 = ["-c:v", "libx264", "-crf", "20", "-g", &gop, "-bf", "2"];
            let whole = video("", 8.);
            ffmpeg(&[&["-f", "lavfi", "-i", &whole, "-f", "lavfi", "-i", tone], &x264[..], &["-c:a", "aac", "-aac_coder", "twoloop"]].concat(), &old);
            let (blocks, before, heard) = (Blocks::read(&old, fps).unwrap(), sums(&old, "0:v"), sums(&old, "0:a"));
            assert!(blocks.complete && blocks.frames == 8 * fps as usize && before.len() == blocks.frames);
            let second = fps as usize;
            for (from, to) in [(0, second), (3 * second + 7, 4 * second + 2), (7 * second, blocks.frames)] {
                let at = blocks.before(from)..blocks.after(to);
                let work = Unfinished::open(&out, &json!({ "title": "New" }), fps).unwrap();
                let new = video("negate,", at.len() as f64 / f64::from(fps));
                let fragments = ["-movflags", encode::FRAGMENTS];
                ffmpeg(&[&["-f", "lavfi", "-i", &new], &x264[..], &fragments].concat(), &work.next());
                let new = sums(&work.next(), "0:v");
                let made = work.inserted(&old, &blocks, at.clone()).unwrap();
                let after = sums(&made, "0:v");
                assert_eq!((&after[..at.start], &after[at.end..]), (&before[..at.start], &before[at.end..]), "{fps} fps, {at:?}");
                assert_eq!(after[at], new, "{fps} fps");
                assert_eq!(sums(&made, "0:a"), heard);
                work.discard().unwrap();
            }
            fs::remove_dir_all(&dir).unwrap();
        }
    }
}
