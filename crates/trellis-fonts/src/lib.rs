//! The system's fonts for an interface:
//! fonts for Chinese, Japanese and Korean, which an interface library's own fonts do not
//! have, and, when a program wants them, the system's interface font (Segoe UI, San
//! Francisco, Noto Sans …) and code font (Cascadia Mono, Consolas, Menlo, DejaVu Sans Mono).
//! No font is shipped: each system has one.
//!
//! The interface language's own CJK font comes first, then general Chinese, Japanese and
//! Korean ones ([`fallbacks`]): a list of languages shows each language's name in its own
//! script, and files and output may be in any. A collection's face for the language is
//! chosen ([`face`]), and each font's metrics say how far to move it onto the Latin font's
//! baseline ([`line_metrics`], [`baseline_shift`]). [`resolve`] does all of it and gives the
//! bytes; an interface library installs them (`trellis_egui::fonts` for egui). Nothing
//! here depends on one, so a program that draws text into images uses the same fonts.
//!
//! A file is used only when it reads and is a font to draw with: an empty, damaged or
//! truncated file, or a web font (WOFF, WOFF2), is passed over for the next one tried
//! ([`first_readable`]), and where none is left the interface library's own fonts draw.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// What a program asks for: the interface `language`, a CJK font file to
/// try first (`named`, the program's own setting), the general CJK fonts to
/// try (its own list, [`GENERAL`] by default), whether the system's
/// interface and code fonts go before the interface library's own, and how files are read.
///
/// Made with [`Choice::new`] and its setters, so a field added later breaks no program:
///
/// ```
/// use trellis_fonts::Choice;
/// let choice = Choice::new("zh-Hans").system_text(false);
/// assert_eq!((choice.language, choice.named, choice.system_text), ("zh-Hans", None, false));
/// ```
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Choice<'a> {
    /// The interface language, whose own CJK font comes first.
    pub language: &'a str,
    /// A CJK font file to try before any other: the program's own setting.
    pub named: Option<&'a Path>,
    /// The general CJK fonts to try after the language's own.
    pub general: &'a [&'a str],
    /// Whether the system's interface and code fonts go before the interface library's own.
    pub system_text: bool,
    /// How the font files are read.
    pub files: &'a dyn FontFiles,
}

impl<'a> Choice<'a> {
    /// The fonts for `language`: no named file, the [`GENERAL`] list, the system's interface
    /// and code fonts, read from this computer's disk ([`LocalFiles`]).
    pub fn new(language: &'a str) -> Choice<'a> {
        Choice { language, named: None, general: GENERAL, system_text: true, files: &LocalFiles }
    }

    /// A CJK font file to try before any other (`None`: none).
    pub fn named(mut self, named: Option<&'a Path>) -> Choice<'a> {
        self.named = named;
        self
    }

    /// The general CJK fonts to try, instead of [`GENERAL`].
    pub fn general(mut self, general: &'a [&'a str]) -> Choice<'a> {
        self.general = general;
        self
    }

    /// Whether the system's interface and code fonts go before the interface library's own.
    pub fn system_text(mut self, system_text: bool) -> Choice<'a> {
        self.system_text = system_text;
        self
    }

    /// How the font files are read, instead of from this computer's disk.
    pub fn files(mut self, files: &'a dyn FontFiles) -> Choice<'a> {
        self.files = files;
        self
    }
}

/// How the program reads the system's font files: the lookup itself reads
/// nothing but through this, so a program may pass its own source (an
/// archive, a test's fixtures). [`LocalFiles`] is the one that reads this
/// computer's disk.
pub trait FontFiles {
    /// The bytes of the file at `path`, when it can be read. They are kept for as long as
    /// the program runs (an interface library holds fonts that long anyway), so a source
    /// that reads a disk keeps each file once, as [`LocalFiles`] does.
    fn read(&self, path: &Path) -> Option<&'static [u8]>;
    /// The entries of the folder `dir`, none when it cannot be read.
    fn list(&self, dir: &Path) -> Vec<PathBuf>;
}

/// The system's interface fonts, by system, in order.
#[rustfmt::skip] // One font a line reads as the list it is.
pub const INTERFACE: &[&str] = &[
    "C:/Windows/Fonts/segoeui.ttf",
    "/System/Library/Fonts/SFNS.ttf",
    "/System/Library/Fonts/HelveticaNeue.ttc",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
];

/// The system's code fonts, by system, in order.
#[rustfmt::skip] // One font a line reads as the list it is.
pub const CODE: &[&str] = &[
    "C:/Windows/Fonts/CascadiaMono.ttf",
    "C:/Windows/Fonts/consola.ttf",
    "/System/Library/Fonts/Menlo.ttc",
    "/System/Library/Fonts/SFNSMono.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
    "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf",
    "/usr/share/fonts/truetype/ubuntu/UbuntuMono-R.ttf",
];

/// The fonts a language's own script is drawn best with: its system fonts, then where
/// macOS 15 and later keeps the one it downloads on demand ([`mac_font_asset`]). PingFang,
/// Chinese's font on macOS, is such an asset there, for Traditional and Simplified Chinese
/// and the general list (`""`) alike; Japanese and Korean keep theirs as system fonts.
#[rustfmt::skip] // One font a line reads as the list it is.
fn preferred(language: &str, files: &dyn FontFiles) -> Vec<PathBuf> {
    let (paths, asset): (&[&str], Option<&str>) = match language {
        "ja" => (&[
            "C:/Windows/Fonts/YuGothR.ttc",
            "C:/Windows/Fonts/YuGothM.ttc",
            "C:/Windows/Fonts/meiryo.ttc",
            "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ], None),
        "ko" => (&[
            "C:/Windows/Fonts/malgun.ttf",
            "/System/Library/Fonts/AppleSDGothicNeo.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ], None),
        "zh-Hant-TW" => (&[
            "C:/Windows/Fonts/msjh.ttc",
            "C:/Windows/Fonts/mingliu.ttc",
            "/System/Library/Fonts/PingFang.ttc",
        ], Some("PingFang.ttc")),
        // Simplified Chinese, the general list and the other languages, whose CJK font is
        // the general list's: its own system fonts come there.
        _ => (&[], Some("PingFang.ttc")),
    };
    let mut paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    paths.extend(asset.into_iter().flat_map(|file| mac_font_asset(file, files)));
    paths
}

/// Where `file` may be among the fonts macOS downloads on demand
/// (`/System/Library/AssetsV2/com_apple_MobileAsset_Font*/<hash>.asset/AssetData/`).
fn mac_font_asset(file: &str, files: &dyn FontFiles) -> Vec<PathBuf> {
    let mut sets: Vec<PathBuf> = files
        .list(Path::new("/System/Library/AssetsV2"))
        .into_iter()
        .filter(|path| {
            path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("com_apple_MobileAsset_Font"))
        })
        .collect();
    sets.sort();
    // Where it may be, the newest set first: the first that reads as a font is used.
    sets.iter().rev().flat_map(|set| files.list(set)).map(|asset| asset.join("AssetData").join(file)).collect()
}

/// General CJK fonts, by system, in the order they are tried: what [`Choice::general`] is
/// unless a program keeps its own list. One list for every program: two
/// programs' lists merged, the fonts only one had kept in its place.
#[rustfmt::skip] // One font a line reads as the list it is.
pub const GENERAL: &[&str] = &[
    // Windows
    "C:/Windows/Fonts/msyh.ttc",
    "C:/Windows/Fonts/msyh.ttf",
    "C:/Windows/Fonts/simhei.ttf",
    "C:/Windows/Fonts/simsun.ttc",
    // macOS
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/System/Library/Fonts/STHeiti Medium.ttc",
    "/Library/Fonts/Arial Unicode.ttf",
    // Linux
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/wqy-microhei/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
];

/// The faces a font collection should use for a language, by PostScript
/// name: the interface faces of Yu Gothic, Meiryo and Microsoft YaHei /
/// JhengHei, PingFang's for the script, Noto Sans CJK's for the language.
fn faces_for(language: &str) -> &'static [&'static str] {
    match language {
        "ja" => &["YuGothicUI-Regular", "MeiryoUI", "HiraginoSans-W3", "NotoSansCJKjp-Regular"],
        "ko" => &["AppleSDGothicNeo-Regular", "NotoSansCJKkr-Regular"],
        "zh-Hant-TW" => &["MicrosoftJhengHeiUIRegular", "PingFangTC-Regular", "NotoSansCJKtc-Regular"],
        _ => &["MicrosoftYaHeiUI", "PingFangSC-Regular", "HiraginoSansGB-W3", "NotoSansCJKsc-Regular"],
    }
}

/// The CJK fonts to add for `choice`, in order: each one's name, the files
/// to try and the language whose face of a collection it takes. The
/// language's own first (the variable's file before it), so its shapes win;
/// then general Chinese, Japanese and Korean, for what the language's own
/// font does not draw.
pub fn fallbacks(choice: &Choice<'_>) -> [(&'static str, Vec<PathBuf>, String); 4] {
    let tried = |language: &str| -> Vec<PathBuf> {
        preferred(language, choice.files).into_iter().chain(choice.general.iter().map(PathBuf::from)).collect()
    };
    let own = choice.named.map(Path::to_path_buf).into_iter().chain(tried(choice.language)).collect();
    [
        ("cjk", own, choice.language.to_string()),
        ("cjk-general", tried(""), String::new()),
        ("cjk-japanese", tried("ja"), "ja".to_string()),
        ("cjk-korean", tried("ko"), "ko".to_string()),
    ]
}

/// The first of `paths` that `files` can read as a font: its path and bytes. A file that
/// cannot be read is passed over, and so is one that reads but is no font to draw with
/// (empty, damaged, truncated, a web font): the next path is tried, and none is given when
/// no path is left. Every font [`resolve`] gives, the program's named one too, comes from
/// here.
pub fn first_readable<'a>(
    paths: impl IntoIterator<Item = &'a Path>,
    files: &dyn FontFiles,
) -> Option<(PathBuf, &'static [u8])> {
    let font = |path: &Path| files.read(path).filter(|bytes| font_at(bytes, 0).is_some());
    paths.into_iter().find_map(|path| font(path).map(|bytes| (path.to_path_buf(), bytes)))
}

/// Face `index` of the font file `bytes`, when it is a font to draw with: it parses as an
/// interface library parses it (skrifa, epaint's own parser, which stops the program on a
/// font it cannot parse), and its table directory and every table it lists are in the file,
/// so a truncated file is not one. A web font (WOFF, WOFF2) is compressed, and is not one
/// either.
fn font_at(bytes: &[u8], index: u32) -> Option<skrifa::FontRef<'_>> {
    let font = skrifa::FontRef::from_index(bytes, index).ok()?;
    let directory = font.table_directory();
    let records = directory.table_records();
    let whole = records.len() == usize::from(directory.num_tables())
        && records.iter().all(|record| font.table_data(record.tag()).is_some());
    whole.then_some(font)
}

/// The face of the font file `bytes` to use for `language`: the first named
/// by `faces_for`, else the first face.
pub fn face(bytes: &[u8], language: &str) -> u32 {
    use skrifa::MetadataProvider;
    let names: Vec<String> = (0..)
        .map_while(|index| font_at(bytes, index))
        .map(|font| {
            font.localized_strings(skrifa::string::StringId::POSTSCRIPT_NAME)
                .english_or_first()
                .map(|name| name.to_string())
                .unwrap_or_default()
        })
        .collect();
    pick_face(&names, language)
}

/// Of a font file's faces by PostScript name, the first [`faces_for`]
/// `language` names, else the first.
fn pick_face(names: &[String], language: &str) -> u32 {
    faces_for(language)
        .iter()
        .find_map(|wanted| names.iter().position(|name| name == wanted))
        .and_then(|index| u32::try_from(index).ok())
        .unwrap_or(0)
}

/// A font's ascent and row height (ascent − descent + line gap) in ems, as
/// epaint reads them; none when face `index` of `bytes` is no font to draw with.
pub fn line_metrics(bytes: &[u8], index: u32) -> Option<(f32, f32)> {
    use skrifa::MetadataProvider;
    let font = font_at(bytes, index)?;
    let metrics = font.metrics(skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default());
    let em = f32::from(metrics.units_per_em);
    (em > 0.0).then(|| (metrics.ascent / em, (metrics.ascent - metrics.descent + metrics.leading) / em))
}

/// How far down (in ems) to shift a fallback font's glyphs so its baseline
/// meets the primary font's. epaint puts a fallback glyph's baseline at the
/// fallback's own ascent plus half the difference in row heights, so a font
/// with other metrics sits higher or lower than the text around it.
pub fn baseline_shift(primary: (f32, f32), fallback: (f32, f32)) -> f32 {
    let (primary_ascent, primary_height) = primary;
    let (ascent, height) = fallback;
    primary_ascent - (ascent + 0.5 * (primary_height - height))
}

/// The files of this computer, read with the standard library: what a program passes as
/// [`Choice::files`] to read the system's fonts from disk. It reads only fonts: a file
/// that is none (empty, damaged, truncated, a web font) reads as `None`. The fonts it has
/// read are kept for the whole process, shared by every caller.
pub struct LocalFiles;

/// The fonts [`LocalFiles`] has read: each once, however often the language changes.
static READ: Mutex<BTreeMap<PathBuf, &'static [u8]>> = Mutex::new(BTreeMap::new());

/// The fonts [`LocalFiles`] has read, locked; a lock poisoned by a panic elsewhere is still
/// the map, to which an entry is only ever added whole.
fn read_fonts() -> MutexGuard<'static, BTreeMap<PathBuf, &'static [u8]>> {
    READ.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FontFiles for LocalFiles {
    /// The file at `path` when it is a font to draw with: read without holding the other
    /// callers back, and kept for the process only once it is known to be a font (a file
    /// that is none is read again if asked for again, and nothing of it is kept).
    fn read(&self, path: &Path) -> Option<&'static [u8]> {
        if let Some(bytes) = read_fonts().get(path) {
            return Some(bytes);
        }
        let bytes = std::fs::read(path).ok()?;
        font_at(&bytes, 0)?;
        // Another caller may have read it meanwhile: its copy is kept, this one dropped.
        let mut read = read_fonts();
        Some(*read.entry(path.to_path_buf()).or_insert_with(|| Box::leak(bytes.into_boxed_slice())))
    }

    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.path()).collect()).unwrap_or_default()
    }
}

/// A font file found: where, and its bytes (read once for the process).
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    /// Its path.
    pub path: PathBuf,
    /// Its bytes.
    pub bytes: &'static [u8],
}

/// A CJK font to add after the interface's own: its name, its file and the face of it.
#[derive(Clone, Debug, PartialEq)]
pub struct CjkFont {
    /// Its name among a program's fonts: `cjk`, `cjk-general`, `cjk-japanese`, `cjk-korean`.
    pub name: &'static str,
    /// Its file.
    pub font: Font,
    /// The face of the file (of a collection) for its language.
    pub index: u32,
}

/// What [`resolve`] found for a [`Choice`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resolved {
    /// The system's interface font, when the choice asks for it and one is there.
    pub interface: Option<Font>,
    /// The system's code font, likewise.
    pub code: Option<Font>,
    /// The CJK fonts, in order: the language's own first. A face of a file is in it once
    /// (Noto Sans CJK's one file may be all four).
    pub cjk: Vec<CjkFont>,
}

/// The fonts for `choice`: the system's interface and code fonts when it asks for them,
/// and the CJK fonts of [`fallbacks`] that are there, each with its face. Each is the first
/// of its list that reads as a font ([`first_readable`]): a named font that does not is
/// passed over like any other file, so the first CJK font may be another file than
/// [`Choice::named`]; a list with no font in it leaves its font out (`None`, or no CJK
/// font), and the interface library's own fonts draw instead.
pub fn resolve(choice: &Choice<'_>) -> Resolved {
    let found = |list: &[&str]| {
        first_readable(list.iter().map(Path::new), choice.files).map(|(path, bytes)| Font { path, bytes })
    };
    let (interface, code) = if choice.system_text { (found(INTERFACE), found(CODE)) } else { (None, None) };
    let mut cjk: Vec<CjkFont> = Vec::new();
    for (name, paths, language) in fallbacks(choice) {
        let Some((path, bytes)) = first_readable(paths.iter().map(PathBuf::as_path), choice.files) else { continue };
        let index = face(bytes, &language);
        if !cjk.iter().any(|added| added.font.path == path && added.index == index) {
            cjk.push(CjkFont { name, font: Font { path, bytes }, index });
        }
    }
    Resolved { interface, code, cjk }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The editor's own choice: its variable, the general list, the
    /// system's text fonts.
    fn editor(language: &str) -> Choice<'_> {
        Choice::new(language).files(&NoFiles)
    }

    /// No files at all: what is tried, not what is found (the tests that find fonts give
    /// stand-in files, egui's own fonts, so they run whatever fonts a computer has).
    struct NoFiles;

    impl FontFiles for NoFiles {
        fn read(&self, _path: &Path) -> Option<&'static [u8]> {
            None
        }
        fn list(&self, _dir: &Path) -> Vec<PathBuf> {
            Vec::new()
        }
    }

    #[test]
    fn a_fallback_with_a_taller_row_moves_down_onto_the_baseline() {
        // The same metrics: nothing to move.
        assert_eq!(baseline_shift((0.9, 1.2), (0.9, 1.2)), 0.0);
        // Hiragino Sans GB's half-em line gap put it 0.23 em too high.
        let shift = baseline_shift((0.93, 1.16), (0.86, 1.5));
        assert!((shift - 0.24).abs() < 0.01, "{shift}");
    }

    #[test]
    fn the_interface_face_of_a_collection_is_chosen() {
        let names: Vec<String> = ["YuGothic-Regular", "YuGothicUI-Regular"].map(String::from).to_vec();
        assert_eq!(pick_face(&names, "ja"), 1);
        assert_eq!(pick_face(&names, "ko"), 0, "none named: the first");
        let yahei: Vec<String> = ["MicrosoftYaHei", "MicrosoftYaHeiUI"].map(String::from).to_vec();
        assert_eq!(pick_face(&yahei, "zh-Hans"), 1);
    }

    /// Whatever the interface language, its own font comes first and
    /// Chinese, Japanese and Korean fonts follow: Yu Gothic, the
    /// Japanese interface's font, has neither 简 nor Hangul.
    #[test]
    fn every_language_has_fonts_for_every_language_s_name() {
        for language in trellis_i18n::LANGUAGES {
            let plan = fallbacks(&editor(language));
            assert_eq!(plan.each_ref().map(|(name, _, _)| *name), ["cjk", "cjk-general", "cjk-japanese", "cjk-korean"]);
            assert_eq!(plan[0].2, *language, "its own face first");
            let tried = |at: usize, file: &str| plan[at].1.iter().any(|path| path == Path::new(file));
            for (at, file) in [
                (1, "C:/Windows/Fonts/msyh.ttc"),
                (1, "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
                (2, "C:/Windows/Fonts/YuGothR.ttc"),
                (2, "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc"),
                (3, "C:/Windows/Fonts/malgun.ttf"),
                (3, "/System/Library/Fonts/AppleSDGothicNeo.ttc"),
            ] {
                assert!(tried(at, file), "{language}: {file}");
            }
            assert_eq!((plan[2].2.as_str(), plan[3].2.as_str()), ("ja", "ko"));
        }
        assert_eq!(
            fallbacks(&editor("ja"))[0].1.first().map(PathBuf::as_path),
            Some(Path::new("C:/Windows/Fonts/YuGothR.ttc"))
        );
    }

    #[test]
    fn nothing_is_resolved_where_no_font_is() {
        assert_eq!(resolve(&editor("zh-Hans")), Resolved::default());
    }

    #[test]
    fn a_source_never_sees_the_files_another_has_read() {
        // Any font will do: only that it was read matters, not what it draws.
        let files = OneFont(epaint_default_fonts::HACK_REGULAR);
        let one = editor("zh-Hans").files(&files);
        assert!(resolve(&one).code.is_some());
        assert_eq!(resolve(&editor("zh-Hans")), Resolved::default());
    }

    /// A stand-in file system holding one font, under the general list's first name.
    struct OneFont(&'static [u8]);

    impl FontFiles for OneFont {
        fn read(&self, path: &Path) -> Option<&'static [u8]> {
            (path == Path::new(GENERAL[0]) || path == Path::new(CODE[0])).then_some(self.0)
        }
        fn list(&self, _dir: &Path) -> Vec<PathBuf> {
            Vec::new()
        }
    }

    #[test]
    fn a_found_file_is_resolved_once_per_face_and_a_named_one_comes_first() {
        // Any parseable font will do, the test does not care what it draws: egui's own, so the
        // test runs on every computer whatever fonts it has.
        let files = OneFont(epaint_default_fonts::HACK_REGULAR);
        let choice = Choice::new("zh-Hans").files(&files);
        let resolved = resolve(&choice);
        assert_eq!(resolved.code.as_ref().map(|font| font.path.as_path()), Some(Path::new(CODE[0])));
        assert!(resolved.interface.is_none());
        // One file found for all four: each face of it once (a collection has several).
        assert_eq!(resolved.cjk.first().map(|font| font.name), Some("cjk"));
        assert!(resolved.cjk.iter().all(|font| font.font.path == Path::new(GENERAL[0])));
        let mut faces: Vec<u32> = resolved.cjk.iter().map(|font| font.index).collect();
        faces.sort_unstable();
        faces.dedup();
        assert_eq!(faces.len(), resolved.cjk.len(), "a face of a file is added once");
        let named = Path::new("/my/font.ttf");
        let plan = fallbacks(&choice.named(Some(named)));
        assert_eq!(plan[0].1.first().map(PathBuf::as_path), Some(named));
    }

    /// A web font's header: a WOFF2 file is compressed, no font to draw with as it is.
    const WOFF2: &[u8] = b"wOF2\x00\x01\x00\x00\x00\x00\x00\x30\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\
        \x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00";

    /// Files that read but are no font to draw with, by what is wrong with them.
    fn not_fonts() -> [(&'static str, &'static [u8]); 6] {
        let font = epaint_default_fonts::HACK_REGULAR;
        [
            ("empty", b""),
            ("not a font", b"not a font, only text in a file of the wrong kind"),
            ("woff2", WOFF2),
            ("cut in its header", &font[..12]),
            ("cut in its table directory", &font[..40]),
            ("cut in its tables", &font[..font.len() / 2]),
        ]
    }

    /// A stand-in file system: these files, and no folders.
    struct Files(Vec<(&'static str, &'static [u8])>);

    impl FontFiles for Files {
        fn read(&self, path: &Path) -> Option<&'static [u8]> {
            self.0.iter().find(|(at, _)| path == Path::new(at)).map(|(_, bytes)| *bytes)
        }
        fn list(&self, _dir: &Path) -> Vec<PathBuf> {
            Vec::new()
        }
    }

    /// Whichever list a file that is no font is first in, the program's named font too, the
    /// next file is used; and where none is left, nothing is.
    #[test]
    fn a_file_that_is_no_font_is_passed_over_for_the_next() {
        let font = epaint_default_fonts::HACK_REGULAR;
        for (what, bad) in not_fonts() {
            let named = "/settings/named.ttf";
            let files = Files(vec![
                (named, bad),
                (INTERFACE[0], bad),
                (INTERFACE[1], font),
                (CODE[0], bad),
                (CODE[1], font),
                (GENERAL[0], bad),
                (GENERAL[1], font),
            ]);
            let choice = Choice::new("en").named(Some(Path::new(named))).files(&files);
            assert_eq!(first_readable([Path::new(named)], &files), None, "{what}");
            let resolved = resolve(&choice);
            let path = |font: &Option<Font>| font.as_ref().map(|font| font.path.clone());
            assert_eq!(path(&resolved.interface), Some(PathBuf::from(INTERFACE[1])), "{what}");
            assert_eq!(path(&resolved.code), Some(PathBuf::from(CODE[1])), "{what}");
            assert_eq!(resolved.cjk.first().map(|cjk| cjk.name), Some("cjk"), "{what}");
            assert!(resolved.cjk.iter().all(|cjk| cjk.font.path == Path::new(GENERAL[1])), "{what}: {resolved:?}");
            let only_bad = Files(files.0.iter().copied().filter(|(_, bytes)| *bytes == bad).collect());
            assert_eq!(resolve(&choice.files(&only_bad)), Resolved::default(), "{what}");
        }
    }

    /// A Mac whose PingFang is a downloaded asset (macOS 15 and later): two font sets, the
    /// newer holding it, and an unrelated set.
    struct AssetMac;

    /// Where [`AssetMac`] keeps PingFang.
    const ASSET: &str = "/System/Library/AssetsV2/com_apple_MobileAsset_Font8/b2.asset/AssetData/PingFang.ttc";

    impl FontFiles for AssetMac {
        fn read(&self, _path: &Path) -> Option<&'static [u8]> {
            None
        }
        fn list(&self, dir: &Path) -> Vec<PathBuf> {
            let under = |names: &[&str]| names.iter().map(|name| dir.join(name)).collect();
            // Compared as paths, by component: joined on Windows, a path's separators differ.
            if dir == Path::new("/System/Library/AssetsV2") {
                under(&["com_apple_MobileAsset_Font7", "com_apple_MobileAsset_Font8", "com_apple_MobileAsset_Other"])
            } else if dir == Path::new("/System/Library/AssetsV2/com_apple_MobileAsset_Font8") {
                under(&["b2.asset"])
            } else {
                Vec::new()
            }
        }
    }

    /// Every Chinese list tries PingFang's asset, Simplified and the general one too, and
    /// before the macOS fonts that would otherwise draw it (Hiragino Sans GB).
    #[test]
    fn pingfang_s_asset_is_tried_for_every_chinese_list() {
        let choice = |language| editor(language).files(&AssetMac);
        let at = |paths: &[PathBuf], file: &str| paths.iter().position(|path| path == Path::new(file));
        let hiragino = "/System/Library/Fonts/Hiragino Sans GB.ttc";
        for language in ["zh-Hans", "zh-Hant-TW", "en"] {
            let plan = fallbacks(&choice(language));
            for (name, paths, _) in [&plan[0], &plan[1]] {
                let asset = at(paths, ASSET);
                assert!(asset.is_some(), "{language} {name}: {paths:?}");
                assert!(asset < at(paths, hiragino), "{language} {name}: before Hiragino Sans GB");
            }
        }
        let japanese = &fallbacks(&choice("ja"))[2].1;
        assert_eq!(at(japanese, ASSET), None, "Japanese keeps its system font: {japanese:?}");
    }

    /// The computer's own files: one that is no font (this crate's manifest) reads as none and
    /// is not kept for the process.
    #[test]
    fn a_local_file_that_is_no_font_is_not_kept() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(std::fs::read(&manifest).is_ok_and(|bytes| !bytes.is_empty()));
        assert_eq!(LocalFiles.read(&manifest), None);
        assert!(!read_fonts().contains_key(&manifest), "nothing of it is kept");
    }
}
