//! The engine as a program of its own, for tests and the command line. The app answers the same commands itself.

fn main() {
    std::process::exit(waveform_engine::cli::run(std::env::args().skip(1)));
}
