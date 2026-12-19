//! The Trellis gallery: every part of Trellis, a page per kind, in either theme
//! and any of the eight languages, drawn in the window frame Trellis gives a program (its title
//! bar, menu bar, command centre and workbench).
//!
//! - `cargo run -p trellis-gallery` opens the window.
//! - `cargo run -p trellis-gallery -- --shots <folder>` opens none: it draws every page in the
//!   light and the dark theme off screen (egui_kittest's wgpu renderer) and writes each as
//!   `<nn>-<page>-<theme>.png` into the folder. `--only <page>` draws one page; `--themes all`
//!   draws all six themes (light, dark, glass-light, glass-dark, contrast-light,
//!   contrast-dark), `--themes <name>,<name>` the ones named. Glass is drawn over a backdrop
//!   the gallery paints in place of a desktop.

mod app;
mod backdrop;
mod scheme;
mod sections;
mod shots;
mod words;

use std::path::PathBuf;
use std::process::ExitCode;

/// What to run, read from the command line.
enum Run {
    /// The window.
    Window,
    /// The pages as PNG files in a folder, all or one, in the themes named.
    Shots { folder: PathBuf, only: Option<String>, themes: Vec<trellis::egui::look::Theme> },
}

/// What the command line asks for, or why it is not understood.
fn read_args(mut args: impl Iterator<Item = String>) -> Result<Run, String> {
    let mut folder = None;
    let mut only = None;
    let mut themes = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--shots" => folder = Some(args.next().ok_or("--shots needs a folder")?),
            "--only" => only = Some(args.next().ok_or("--only needs a page")?),
            "--themes" => themes = Some(args.next().ok_or("--themes needs all or theme names")?),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    match (folder, only, themes) {
        (Some(folder), only, themes) => {
            let themes = shots::themes(themes.as_deref().unwrap_or(shots::DEFAULT_THEMES))?;
            Ok(Run::Shots { folder: PathBuf::from(folder), only, themes })
        }
        (None, Some(_), _) => Err("--only goes with --shots".to_string()),
        (None, None, Some(_)) => Err("--themes goes with --shots".to_string()),
        (None, None, None) => Ok(Run::Window),
    }
}

fn main() -> ExitCode {
    let run = match read_args(std::env::args().skip(1)) {
        Ok(run) => run,
        Err(problem) => {
            eprintln!(
                "trellis-gallery: {problem}\nusage: trellis-gallery [--shots <folder> [--only <page>] [--themes all|<theme>,…]]"
            );
            return ExitCode::FAILURE;
        }
    };
    let done = match run {
        Run::Window => app::run_window().map_err(|error| error.to_string()),
        Run::Shots { folder, only, themes } => shots::write_all(&folder, only.as_deref(), &themes).map(|written| {
            println!("{written} PNG files written to {}", folder.display());
        }),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("trellis-gallery: {problem}");
            ExitCode::FAILURE
        }
    }
}
