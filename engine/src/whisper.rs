//! whisper.cpp, the program that runs the speech model. Its library is loaded while the engine runs (`speech` downloads
//! it), so the engine builds, starts and does everything else without it.
//!
//! One window of at most 30 s goes in, as the spectrogram `listen` makes. Out come the words' tokens, each with the
//! moment it has been said: whisper.cpp follows the model's attention across the sound and gives a token the time where
//! the attention moves on to the next one.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr::null;
use std::sync::{Once, OnceLock};

/// Frames of 10 ms in a window, and mel bands in a frame.
pub const WINDOW: usize = 3000;
pub const BANDS: usize = 128;

const GREEDY: c_int = 0;
const BEAM_SEARCH: c_int = 1;
/// The attention heads of large-v3-turbo that follow the sound.
const LARGE_V3_TURBO: c_int = 14;
/// ggml-backend.h's type of a graphics card with its own memory.
const DEDICATED: c_int = 1;

/// The layouts below are whisper.h's at the release `speech` pins; `Library::load` checks them against known defaults.
#[repr(C)]
#[derive(Clone, Copy)]
struct ContextParams {
    use_gpu: bool,
    flash_attn: bool,
    gpu_device: c_int,
    dtw_token_timestamps: bool,
    dtw_aheads_preset: c_int,
    dtw_n_top: c_int,
    dtw_heads: usize,
    dtw_head_list: *const c_void,
    dtw_mem_size: usize,
}

type LogitsFilter = unsafe extern "C" fn(*mut c_void, *mut c_void, *const TokenData, c_int, *mut f32, *mut c_void);

#[repr(C)]
#[derive(Clone, Copy)]
struct FullParams {
    strategy: c_int,
    n_threads: c_int,
    n_max_text_ctx: c_int,
    offset_ms: c_int,
    duration_ms: c_int,
    translate: bool,
    no_context: bool,
    no_timestamps: bool,
    single_segment: bool,
    print_special: bool,
    print_progress: bool,
    print_realtime: bool,
    print_timestamps: bool,
    token_timestamps: bool,
    thold_pt: f32,
    thold_ptsum: f32,
    max_len: c_int,
    split_on_word: bool,
    max_tokens: c_int,
    debug_mode: bool,
    audio_ctx: c_int,
    tdrz_enable: bool,
    suppress_regex: *const c_char,
    initial_prompt: *const c_char,
    carry_initial_prompt: bool,
    prompt_tokens: *const i32,
    prompt_n_tokens: c_int,
    language: *const c_char,
    detect_language: bool,
    suppress_blank: bool,
    suppress_nst: bool,
    temperature: f32,
    max_initial_ts: f32,
    length_penalty: f32,
    temperature_inc: f32,
    entropy_thold: f32,
    logprob_thold: f32,
    no_speech_thold: f32,
    best_of: c_int,
    beam_size: c_int,
    patience: f32,
    callbacks: [*const c_void; 8],
    logits_filter: Option<LogitsFilter>,
    logits_filter_data: *mut c_void,
    grammar_rules: *const c_void,
    n_grammar_rules: usize,
    i_start_rule: usize,
    grammar_penalty: f32,
    vad: bool,
    vad_model_path: *const c_char,
    vad_threshold: f32,
    vad_min_speech_ms: c_int,
    vad_min_silence_ms: c_int,
    vad_max_speech_s: f32,
    vad_speech_pad_ms: c_int,
    vad_samples_overlap: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TokenData {
    id: i32,
    tid: i32,
    p: f32,
    plog: f32,
    pt: f32,
    ptsum: f32,
    t0: i64,
    t1: i64,
    t_dtw: i64,
    vlen: f32,
}

type Context = *mut c_void;

struct Library {
    init: unsafe extern "C" fn(*const c_char, ContextParams) -> Context,
    free: unsafe extern "C" fn(Context),
    full: unsafe extern "C" fn(Context, FullParams, *const f32, c_int) -> c_int,
    set_mel: unsafe extern "C" fn(Context, *const f32, c_int, c_int) -> c_int,
    lang_detect: unsafe extern "C" fn(Context, c_int, c_int, *mut f32) -> c_int,
    lang_max_id: unsafe extern "C" fn() -> c_int,
    lang_str: unsafe extern "C" fn(c_int) -> *const c_char,
    n_vocab: unsafe extern "C" fn(Context) -> c_int,
    n_mels: unsafe extern "C" fn(Context) -> c_int,
    token_str: unsafe extern "C" fn(Context, i32) -> *const c_char,
    token_eot: unsafe extern "C" fn(Context) -> i32,
    token_beg: unsafe extern "C" fn(Context) -> i32,
    n_segments: unsafe extern "C" fn(Context) -> c_int,
    n_tokens: unsafe extern "C" fn(Context, c_int) -> c_int,
    token_data: unsafe extern "C" fn(Context, c_int, c_int) -> TokenData,
    context_defaults: ContextParams,
    full_defaults: [FullParams; 2],
}

/// Libraries loaded while the engine runs.
#[cfg(windows)]
mod dll {
    use std::ffi::CStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};

    /// Never unloaded: the library's own threads may still wait in it.
    pub struct File(HMODULE);

    impl File {
        pub fn open(file: &Path) -> Result<Self, String> {
            let wide: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
            // SAFETY: a null-terminated path. The library's own folder is searched for the libraries it needs.
            let module = unsafe { LoadLibraryExW(wide.as_ptr(), null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
            if module.is_null() {
                let why = std::io::Error::last_os_error();
                let hint = if why.raw_os_error() == Some(126) { " (this PC may lack the Microsoft Visual C++ runtime)" } else { "" };
                return Err(format!("{} cannot be loaded{hint}: {why}", file.display()));
            }
            Ok(Self(module))
        }

        /// # Safety
        /// `F` must be the type of the function called `name`.
        pub unsafe fn function<F: Copy>(&self, name: &CStr) -> Result<F, String> {
            const { assert!(size_of::<F>() == size_of::<unsafe extern "system" fn() -> isize>()) };
            // SAFETY: a loaded library and a null-terminated name; the caller vouches for the type.
            unsafe { GetProcAddress(self.0, name.as_ptr().cast()).map(|f| std::mem::transmute_copy(&f)) }
                .ok_or_else(|| format!("the speech program has no {}", name.to_string_lossy()))
        }
    }
}

#[cfg(not(windows))]
mod dll {
    pub struct File;

    impl File {
        pub fn open(_: &std::path::Path) -> Result<Self, String> {
            Err("lyrics are timed by listening on Windows only".into())
        }

        pub unsafe fn function<F: Copy>(&self, _: &std::ffi::CStr) -> Result<F, String> {
            Err("lyrics are timed by listening on Windows only".into())
        }
    }
}

/// The library needs Microsoft's Visual C++ runtime, which not every PC has, or has old. An installed copy carries it in
/// `runtime\vc` beside the program. Loaded first, it is what the library gets; without it, the PC's own.
fn bring_runtime() {
    let folder = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("runtime").join("vc")));
    for file in folder.and_then(|f| std::fs::read_dir(f).ok()).into_iter().flatten().flatten().map(|f| f.path()) {
        if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) {
            let _ = dll::File::open(&file); // the library says what is missing
        }
    }
}

unsafe extern "C" fn quiet(_level: c_int, _text: *const c_char, _data: *mut c_void) {}

impl Library {
    /// The library in `dir`, and which graphics card to use, if `card`, the part of it that does, finds one. Not one
    /// that is part of the processor: a laptop may list that first, and it is not sure to be faster than the processor.
    fn load(dir: &Path, card: Option<&Path>) -> Result<(Self, Option<c_int>), String> {
        bring_runtime();
        let ggml = dll::File::open(&dir.join("ggml.dll"))?;
        let base = dll::File::open(&dir.join("ggml-base.dll"))?;
        let whisper = dll::File::open(&dir.join("whisper.dll"))?;
        let folder = CString::new(dir.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        // SAFETY: names and types are whisper.h's and ggml-backend.h's.
        unsafe {
            type Log = unsafe extern "C" fn(unsafe extern "C" fn(c_int, *const c_char, *mut c_void), *mut c_void);
            whisper.function::<Log>(c"whisper_log_set")?(quiet, std::ptr::null_mut());
            // The library comes with one build for each kind of processor; this picks the best for this one, once.
            static PICKED: Once = Once::new();
            let pick: unsafe extern "C" fn(*const c_char) = ggml.function(c"ggml_backend_load_all_from_path")?;
            PICKED.call_once(|| pick(folder.as_ptr()));
            static CARD: OnceLock<Option<c_int>> = OnceLock::new();
            let add: unsafe extern "C" fn(*const c_char) -> *mut c_void = ggml.function(c"ggml_backend_load")?;
            let count: unsafe extern "C" fn(*mut c_void) -> usize = base.function(c"ggml_backend_reg_dev_count")?;
            let get: unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void = base.function(c"ggml_backend_reg_dev_get")?;
            let kind: unsafe extern "C" fn(*mut c_void) -> c_int = base.function(c"ggml_backend_dev_type")?;
            let find = |file: &Path| {
                let file = CString::new(file.to_string_lossy().as_bytes()).ok()?;
                let cards = add(file.as_ptr());
                let count = if cards.is_null() { 0 } else { count(cards) };
                (0..count).position(|k| kind(get(cards, k)) == DEDICATED).map(|k| k as c_int)
            };
            let card = card.and_then(|file| *CARD.get_or_init(|| find(file)));
            let context_defaults = whisper.function::<unsafe extern "C" fn() -> ContextParams>(c"whisper_context_default_params")?();
            let full: unsafe extern "C" fn(c_int) -> FullParams = whisper.function(c"whisper_full_default_params")?;
            let library = Self {
                init: whisper.function(c"whisper_init_from_file_with_params")?,
                free: whisper.function(c"whisper_free")?,
                full: whisper.function(c"whisper_full")?,
                set_mel: whisper.function(c"whisper_set_mel")?,
                lang_detect: whisper.function(c"whisper_lang_auto_detect")?,
                lang_max_id: whisper.function(c"whisper_lang_max_id")?,
                lang_str: whisper.function(c"whisper_lang_str")?,
                n_vocab: whisper.function(c"whisper_n_vocab")?,
                n_mels: whisper.function(c"whisper_model_n_mels")?,
                token_str: whisper.function(c"whisper_token_to_str")?,
                token_eot: whisper.function(c"whisper_token_eot")?,
                token_beg: whisper.function(c"whisper_token_beg")?,
                n_segments: whisper.function(c"whisper_full_n_segments")?,
                n_tokens: whisper.function(c"whisper_full_n_tokens")?,
                token_data: whisper.function(c"whisper_full_get_token_data")?,
                context_defaults,
                full_defaults: [full(GREEDY), full(BEAM_SEARCH)],
            };
            let [greedy, beam] = &library.full_defaults;
            let known = (greedy.best_of, beam.beam_size, greedy.max_initial_ts, greedy.entropy_thold, greedy.grammar_penalty, greedy.vad_min_speech_ms)
                == (5, 5, 1.0, 2.4, 100.0, 250);
            if !known {
                return Err("the speech program is not the version this engine knows".into());
            }
            Ok((library, card))
        }
    }
}

/// A token the model wrote. `end` is when it has been said, in seconds from the window's start (words only).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Token {
    pub id: i32,
    pub end: f64,
}

pub struct Model {
    library: Library,
    context: Context,
    /// It runs on the graphics card.
    pub on_card: bool,
    threads: c_int,
    /// Tokens below this are text; the ones from `first_time` on are times.
    pub end_of_text: i32,
    pub first_time: i32,
}

impl Drop for Model {
    fn drop(&mut self) {
        // SAFETY: made by `init`, freed once.
        unsafe { (self.library.free)(self.context) };
    }
}

/// The tokens a line must be written with, one a step.
struct Script<'a> {
    tokens: &'a [i32],
    vocabulary: usize,
}

unsafe extern "C" fn follow(_: *mut c_void, _: *mut c_void, _: *const TokenData, step: c_int, logits: *mut f32, data: *mut c_void) {
    // SAFETY: `data` is the `Script` that `place` passes and keeps for the call; there is one logit a token.
    unsafe {
        let script = &*data.cast::<Script>();
        let logits = std::slice::from_raw_parts_mut(logits, script.vocabulary);
        logits.fill(f32::NEG_INFINITY);
        logits[*script.tokens.get(step as usize).unwrap_or(script.tokens.last().unwrap_unchecked()) as usize] = 0.;
    }
}

/// The model in memory: that of graphics card `card`, or the computer's.
fn open(library: &Library, file: &CStr, card: Option<c_int>) -> Result<Context, String> {
    let params = ContextParams {
        use_gpu: card.is_some(),
        gpu_device: card.unwrap_or(0),
        flash_attn: false, // it hides the attention the word times are read from
        dtw_token_timestamps: true,
        dtw_aheads_preset: LARGE_V3_TURBO,
        ..library.context_defaults
    };
    // SAFETY: a null-terminated path and whisper.h's own parameters.
    let context = unsafe { (library.init)(file.as_ptr(), params) };
    if context.is_null() { Err("the speech model cannot be loaded: it is damaged, or there is not enough memory".into()) } else { Ok(context) }
}

impl Model {
    /// `card`: the library that runs it on the graphics card, which is many times faster. None: on the processor.
    pub fn load(library: &Path, card: Option<&Path>, model: &Path) -> Result<Self, String> {
        let (library, card) = Library::load(library, card)?;
        let file = CString::new(model.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        // A card without enough free memory: then the processor.
        let (context, on_card) = match open(&library, &file, card) {
            Err(_) if card.is_some() => (open(&library, &file, None)?, false),
            context => (context?, card.is_some()),
        };
        let threads = std::thread::available_parallelism().map_or(8, |n| n.get()).div_ceil(2).max(4) as c_int;
        // SAFETY: a loaded context.
        let (end_of_text, first_time) = unsafe { ((library.token_eot)(context), (library.token_beg)(context)) };
        let model = Self { library, context, on_card, threads, end_of_text, first_time };
        // SAFETY: as above.
        if unsafe { (model.library.n_mels)(context) } as usize != BANDS {
            return Err("the speech model is not the one this engine knows".into());
        }
        Ok(model)
    }

    /// The bytes each text token stands for, by its number.
    pub fn vocabulary(&self) -> Vec<Vec<u8>> {
        // SAFETY: token numbers below the vocabulary's size; the library keeps the strings.
        (0..self.end_of_text).map(|id| unsafe { CStr::from_ptr((self.library.token_str)(self.context, id)) }.to_bytes().to_vec()).collect()
    }

    /// `mel`: `BANDS` rows of the window's frames. What follows them up to 30 s is silence.
    fn show(&mut self, mel: &[f32]) -> Result<(), String> {
        let frames = mel.len() / BANDS;
        assert!(mel.len() == frames * BANDS && frames <= WINDOW);
        // SAFETY: the library copies `frames * BANDS` numbers.
        match unsafe { (self.library.set_mel)(self.context, mel.as_ptr(), frames as c_int, BANDS as c_int) } {
            0 => Ok(()),
            code => Err(format!("the speech model could not take the sound ({code})")),
        }
    }

    fn run(&mut self, mel: &[f32], params: FullParams) -> Result<Vec<Token>, String> {
        self.show(mel)?;
        let library = &self.library;
        // SAFETY: no samples: it uses the spectrogram set above. What `params` points to outlives the call.
        unsafe {
            match (library.full)(self.context, params, null(), 0) {
                0 => {}
                code => return Err(format!("the speech model stopped ({code})")),
            }
            let segments = 0..(library.n_segments)(self.context);
            Ok(segments
                .flat_map(|s| (0..(library.n_tokens)(self.context, s)).map(move |t| (s, t)))
                .map(|(s, t)| (library.token_data)(self.context, s, t))
                .filter(|t| t.id != self.end_of_text)
                .map(|t| Token { id: t.id, end: t.t_dtw as f64 / 100. })
                .collect())
        }
    }

    fn params(&self, strategy: c_int, language: &CStr) -> FullParams {
        FullParams {
            n_threads: self.threads,
            single_segment: true,
            print_progress: false,
            print_timestamps: false,
            language: language.as_ptr(),
            ..self.library.full_defaults[strategy as usize]
        }
    }

    /// What is said in the window: words and the model's own times, in order. Empty: nothing.
    pub fn hear(&mut self, mel: &[f32], language: &CStr) -> Result<Vec<Token>, String> {
        self.run(mel, FullParams { best_of: 5, suppress_nst: true, ..self.params(BEAM_SEARCH, language) })
    }

    /// The same for text that is given: only the times are the model's. None when it is too long for one window.
    pub fn place(&mut self, mel: &[f32], language: &CStr, text: &[i32]) -> Result<Option<Vec<Token>>, String> {
        let tokens: Vec<i32> = text.iter().copied().chain([self.end_of_text]).collect();
        // SAFETY: a loaded context.
        let vocabulary = unsafe { (self.library.n_vocab)(self.context) } as usize;
        let mut script = Script { tokens: &tokens, vocabulary };
        let params = FullParams {
            no_timestamps: true,
            suppress_blank: false,
            best_of: 1,
            temperature_inc: 0.,
            logits_filter: Some(follow),
            logits_filter_data: (&raw mut script).cast(),
            ..self.params(GREEDY, language)
        };
        let said = self.run(mel, params)?;
        Ok(said.iter().map(|t| t.id).eq(text.iter().copied()).then_some(said))
    }

    /// The language spoken in the window, and how sure the model is (0 to 1).
    pub fn language(&mut self, mel: &[f32]) -> Result<(CString, f32), String> {
        self.show(mel)?;
        let library = &self.library;
        // SAFETY: room for every language; the names are the library's own.
        unsafe {
            let mut sure = vec![0f32; (library.lang_max_id)() as usize + 1];
            let best = (library.lang_detect)(self.context, 0, self.threads, sure.as_mut_ptr());
            if best < 0 {
                return Err(format!("the speech model could not tell the language ({best})"));
            }
            Ok((CStr::from_ptr((library.lang_str)(best)).to_owned(), sure[best as usize]))
        }
    }
}
