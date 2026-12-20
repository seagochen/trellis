//! Reading and drawing Markdown: the blocks read, every theme, links and their clicks, a
//! disabled document, the host's hooks and the sizes taken from the look.

use egui::{Pos2, Rect};
use pulldown_cmark::HeadingLevel;
use trellis_egui::look::markdown::MARKDOWN_CODE_MARGIN;
use trellis_egui::look::{BODY_SIZE, HEADLINE_SIZE, SECTION_SIZE, TITLE_SIZE, Theme};
use trellis_egui::testing::{click, frame_ctx, in_theme, themed};

use super::*;

/// What the host was asked, and what it answers.
#[derive(Default)]
struct Recorder {
    opened: Vec<String>,
    highlighted: Vec<String>,
    diagrams: Vec<(String, bool)>,
    /// Whether it draws diagrams itself.
    draws: bool,
}

impl Host for Recorder {
    fn open_link(&mut self, _ctx: &egui::Context, url: &str) {
        self.opened.push(url.to_string());
    }

    fn highlight(&mut self, _ui: &Ui, language: &str, _code: &str, _font: &FontId) -> Option<LayoutJob> {
        self.highlighted.push(language.to_string());
        None
    }

    fn diagram(&mut self, ui: &mut Ui, diagram: &Diagram<'_>) -> bool {
        self.diagrams.push((diagram.source.to_string(), diagram.complete));
        if self.draws {
            ui.label("drawn by the host");
        }
        self.draws
    }
}

/// `source` clicked at its first line's left end, the document `enabled` or not: the links
/// the host was asked to open.
fn clicked(source: &str, enabled: bool) -> Vec<String> {
    let ctx = themed(false);
    let mut host = Recorder::default();
    let top_left = std::cell::Cell::new(Pos2::ZERO);
    let draw = |ui: &mut Ui, host: &mut Recorder| {
        if !enabled {
            ui.disable();
        }
        top_left.set(ui.cursor().min);
        Markdown::new(source).show(ui, host);
    };
    frame_ctx(&ctx, Vec::new(), |ui| draw(ui, &mut host));
    let at = top_left.get() + egui::vec2(4.0, 8.0);
    for event in click(at) {
        frame_ctx(&ctx, vec![event], |ui| draw(ui, &mut host));
    }
    host.opened
}

#[test]
fn headings_lists_tables_code_and_mermaid_blocks_are_read() {
    let source = "\
# Title

Paragraph with **bold**, *italic*, `inline`, and [link](https://example.com).

- first
- [x] done

| Col A | Col B |
| --- | ---: |
| 1 | 2 |

```rust
fn main() {}
```

```mermaid
graph TD
    A --> B
```
";
    let blocks = parse(source);
    assert!(matches!(&blocks[0], Block::Heading { level: 1, .. }));
    assert!(matches!(&blocks[1], Block::Paragraph(pieces) if pieces.len() >= 6));
    assert!(
        matches!(&blocks[2], Block::List { ordered: None, items } if items.len() == 2 && items[1].checked == Some(true))
    );
    assert!(matches!(&blocks[3], Block::Table { header, rows, .. } if header.len() == 2 && rows.len() == 1));
    assert!(matches!(
        &blocks[4],
        Block::Code { language, code, closed: true } if language == "rust" && code == "fn main() {}"
    ));
    assert!(matches!(
        &blocks[5],
        Block::Code { language, code, closed: true } if language == "mermaid" && code.contains("A --> B")
    ));
}

#[test]
fn an_unclosed_fence_is_told_while_streaming() {
    let blocks = parse("```mermaid\ngraph TD\n    A --> B");
    assert!(matches!(blocks.as_slice(), [Block::Code { language, closed: false, .. }] if language == "mermaid"));
    let blocks = parse("~~~~mermaid\ngraph TD\n    A --> B\n~~~~");
    assert!(matches!(blocks.as_slice(), [Block::Code { language, closed: true, .. }] if language == "mermaid"));
    assert!(
        matches!(parse("    indented").as_slice(), [Block::Code { language, closed: true, .. }] if language.is_empty())
    );
}

#[test]
fn maths_html_images_and_nesting_are_read() {
    let blocks =
        parse("a $x^2$ b\n\n$$\\frac{1}{2}$$\n\n<div>raw</div>\n\n![alt](x.png)\n\n> - one\n>   1. two\n\n---");
    let Block::Paragraph(first) = &blocks[0] else { panic!("{blocks:?}") };
    assert!(first.contains(&Inline::Math { source: "x^2".into(), display: false }));
    assert!(
        matches!(&blocks[1], Block::Paragraph(pieces) if pieces.contains(&Inline::Math { source: "\\frac{1}{2}".into(), display: true }))
    );
    assert_eq!(blocks[2], Block::Paragraph(vec![Inline::Html("<div>raw</div>".into())]));
    assert!(
        matches!(&blocks[3], Block::Paragraph(pieces) if matches!(&pieces[0], Inline::Link { text, url, .. } if text == "alt" && url == "x.png"))
    );
    let Block::Quote(quoted) = &blocks[4] else { panic!("{blocks:?}") };
    let Block::List { items, .. } = &quoted[0] else { panic!("{quoted:?}") };
    assert!(matches!(items[0].blocks.as_slice(), [Block::Paragraph(_), Block::List { ordered: Some(1), .. }]));
    assert_eq!(blocks[5], Block::Rule);
}

#[test]
fn a_link_without_text_shows_its_address_and_styles_reach_it() {
    let blocks = parse("**[](https://a.example)** ~~[b](https://b.example)~~");
    let Block::Paragraph(pieces) = &blocks[0] else { panic!("{blocks:?}") };
    assert!(matches!(&pieces[0], Inline::Link { text, style, .. } if text == "https://a.example" && style.bold));
    assert!(matches!(&pieces[2], Inline::Link { text, style, .. } if text == "b" && style.struck));
}

#[test]
fn heading_levels_are_numbers() {
    assert_eq!(heading_level(HeadingLevel::H1), 1);
    assert_eq!(heading_level(HeadingLevel::H6), 6);
}

#[test]
fn only_web_and_mail_links_open() {
    for url in ["https://example.com/a", "HTTP://x", "mailto:a@b.c", " https://x"] {
        assert!(opens(url), "{url}");
    }
    for url in [
        "file:///etc/passwd", "javascript:alert(1)", "JavaScript:alert(1)", "data:text/html,x", "vscode://x",
        "docs/readme.md", "smb://host/share", "",
    ] {
        assert!(!opens(url), "{url}");
    }
}

#[test]
fn every_kind_of_block_is_drawn_in_every_theme() {
    let source = "# 数据\n\n段落 **粗** *斜* ~~删~~ `code` [链接](https://example.com) $L = -\\sum_i y_i \\log p_i$\n\n\
                  - 一\n  1. 二\n  2. 三\n- [ ] 任务\n\n> 引用\n\n---\n\n| a | b | c |\n|:-:|--:|---|\n| 1 | $x^2$ |\n\n\
                  $$\\frac{1}{\\sqrt{2\\pi}}$$\n\n```mermaid\nflowchart LR\nA --> B\n```\n\n```mermaid\npie\n```\n\n\
                  ```python\nprint(1)\n```\n\n![图](x.png)\n\n<b>html</b>\n\nline  \nbreak\n";
    for theme in Theme::ALL {
        let ctx = in_theme(theme);
        let mut host = Recorder::default();
        let mut height = 0.0;
        frame_ctx(&ctx, Vec::new(), |ui| {
            Markdown::new(source).id_salt(theme.name()).show(ui, &mut host);
            Markdown::new("").show(ui, &mut host);
            Markdown::new("$$\\frac{$$ ``` \n> > >").show(ui, &mut host);
            height = ui.min_rect().height();
        });
        assert!(height > 300.0, "{height}");
        // A pass egui may repeat draws it all again.
        assert_eq!(host.highlighted[..2], ["mermaid", "python"], "the mermaid block it cannot draw is code");
        assert_eq!(host.diagrams.len(), host.highlighted.len());
    }
}

#[test]
fn a_web_link_clicked_is_opened_by_the_host() {
    assert_eq!(clicked("[site](https://example.com/a)", true), ["https://example.com/a"]);
}

#[test]
fn a_link_that_may_not_open_or_a_disabled_document_opens_nothing() {
    assert!(clicked("[file](file:///etc/passwd)", true).is_empty());
    assert!(clicked("[site](https://example.com/a)", false).is_empty());
}

#[test]
fn the_host_draws_diagrams_first_and_sees_whether_they_are_complete() {
    let ctx = themed(true);
    let mut host = Recorder { draws: true, ..Recorder::default() };
    frame_ctx(&ctx, Vec::new(), |ui| {
        Markdown::new("```mermaid\ngraph TD\nA --> B\n```").show(ui, &mut host);
        Markdown::new("```mermaid\ngraph TD\nA --> B").streaming(true).show(ui, &mut host);
        Markdown::new("```mermaid\ngraph TD\nA --> B").show(ui, &mut host);
    });
    let complete: Vec<bool> = host.diagrams.iter().map(|(_, complete)| *complete).collect();
    assert_eq!(complete[..3], [true, false, true]);
    assert!(host.highlighted.is_empty(), "the host drew them all");

    let mut host = Recorder::default();
    frame_ctx(&ctx, Vec::new(), |ui| {
        Markdown::new("```mermaid\ngraph TD\nA --> B").streaming(true).show(ui, &mut host);
    });
    assert_eq!(host.highlighted[0], "mermaid", "still streaming: its source");
}

#[test]
fn the_copy_button_copies_the_code() {
    let ctx = themed(false);
    let mut host = Recorder::default();
    let corner = std::cell::Cell::new(Pos2::ZERO);
    let mut draw = |ui: &mut Ui| {
        corner.set(Pos2::new(ui.max_rect().right(), ui.cursor().top()));
        Markdown::new("```sh\necho hi\n```").show(ui, &mut host);
    };
    frame_ctx(&ctx, Vec::new(), &mut draw);
    let corner = corner.get();
    let at = Pos2::new(
        corner.x - f32::from(MARKDOWN_CODE_MARGIN.right) - 12.0,
        corner.y + f32::from(MARKDOWN_CODE_MARGIN.top) + 10.0,
    );
    let mut copied = false;
    for event in click(at) {
        let output = frame_ctx(&ctx, vec![event], &mut draw);
        copied |= output
            .platform_output
            .commands
            .iter()
            .any(|command| matches!(command, egui::OutputCommand::CopyText(text) if text == "echo hi"));
    }
    assert!(copied);
}

#[test]
fn sizes_come_from_the_look() {
    assert_eq!([1, 2, 3, 4, 6].map(heading_size), [TITLE_SIZE, HEADLINE_SIZE, SECTION_SIZE, BODY_SIZE, BODY_SIZE]);
    let ctx = themed(false);
    frame_ctx(&ctx, Vec::new(), |ui| {
        let frame = code_frame(ui);
        assert_eq!(frame.inner_margin, MARKDOWN_CODE_MARGIN);
        assert_eq!(frame.fill, trellis_egui::look::Palette::of(ui).surface);
    });
}

/// A flowchart's links are drawn in the look's flow width in every theme, bolder than a line
/// under high contrast.
#[test]
fn flowchart_links_take_the_look_s_width_and_thicken_under_high_contrast() {
    use trellis_egui::look::LINE_WIDTH_HIGH;
    use trellis_egui::look::markdown::{MARKDOWN_FLOW_LINE_WIDTH, MARKDOWN_FLOW_LINE_WIDTH_HIGH};
    for theme in Theme::ALL {
        let palette = theme.palette();
        let output = frame_ctx(&in_theme(theme), Vec::new(), |ui| {
            mermaid::show(ui, "graph TD\nA --> B\nB -.-> C");
        });
        let ink = palette.text_muted;
        let widths: Vec<f32> = trellis_egui::testing::shapes(&output.shapes)
            .into_iter()
            .filter_map(|shape| match shape {
                egui::Shape::LineSegment { stroke, .. } if stroke.color == ink => Some(stroke.width),
                egui::Shape::Path(path) if path.stroke.color == egui::epaint::ColorMode::Solid(ink) => {
                    Some(path.stroke.width)
                }
                _ => None,
            })
            .collect();
        assert!(!widths.is_empty(), "{theme:?}: links drawn");
        let expected =
            if palette.is_high_contrast() { MARKDOWN_FLOW_LINE_WIDTH_HIGH } else { MARKDOWN_FLOW_LINE_WIDTH };
        assert!(widths.iter().all(|width| *width == expected), "{theme:?}: {widths:?}");
        if palette.is_high_contrast() {
            assert!(expected >= LINE_WIDTH_HIGH);
        }
    }
}

/// Where each run of text `shapes` paint sits: its text and its baseline, one entry a row.
fn baselines(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, f32)> {
    let mut found = Vec::new();
    for shape in trellis_egui::testing::shapes(shapes) {
        let egui::Shape::Text(text) = shape else { continue };
        for row in &text.galley.rows {
            if let Some(glyph) = row.glyphs.first() {
                found.push((row.text(), text.pos.y + row.pos.y + glyph.pos.y));
            }
        }
    }
    found
}

/// The baseline of the first painted row whose text starts with `text`.
fn baseline_of(found: &[(String, f32)], text: &str) -> f32 {
    found
        .iter()
        .find(|(row, _)| row.trim_start().starts_with(text))
        .map(|(_, y)| *y)
        .unwrap_or_else(|| panic!("{text:?} in {found:?}"))
}

/// Body text, bold and code, a link and formulas (scripts, a fraction taller than the line) set
/// in a run share one baseline in every theme: on one line, and on a later row of a run that
/// wraps.
#[test]
fn inline_links_and_maths_sit_on_the_text_s_baseline() {
    let line = "Body **bold** `code`, a [link](https://example.com) and $e^{i\\pi}+1=0$ then $x$ or $y_i$ \
                and $\\frac{a}{b}$ end.";
    let wrapped = "Body text that goes on and on so that it wraps over the line, and then some more words \
                   here, then a [link](https://example.com) and $e^{i\\pi}$ and $x$ end.";
    for theme in Theme::ALL {
        for (source, width, first, pieces) in [
            (line, 900.0, "Body", &["link", "e", "x", "y", "then", "end."][..]),
            (wrapped, 300.0, "then a", &["link", "e", "x", "end."][..]),
        ] {
            let output = frame_ctx(&in_theme(theme), Vec::new(), |ui| {
                ui.set_max_width(width);
                Markdown::new(source).show(ui, &mut Recorder::default());
            });
            let found = baselines(&output.shapes);
            let text = baseline_of(&found, first);
            for piece in pieces {
                let at = baseline_of(&found, piece);
                assert!((at - text).abs() <= 0.5, "{theme:?}: {piece:?} at {at}, the text at {text}: {found:?}");
            }
        }
    }
}

/// In a column narrower than a long link or formula, nothing is painted past the column: the
/// link breaks onto rows of its own text, still one baseline with the text on each row, and a
/// formula too wide for any row scrolls sideways within the column, in every theme.
#[test]
fn a_link_or_a_formula_wider_than_the_column_stays_within_it() {
    let url = "https://example.com/a/very/long/path/that/never/fits/a/narrow/panel";
    let source = format!(
        "See [{url}]({url}) then [a link whose words are too many for one row](https://example.com) and \
         $a_1+a_2+a_3+a_4+a_5+a_6+a_7+a_8+a_9+a_{{10}}+a_{{11}}+a_{{12}}+a_{{13}}$ end."
    );
    for theme in Theme::ALL {
        let column = std::cell::Cell::new(Rect::NOTHING);
        let output = frame_ctx(&in_theme(theme), Vec::new(), |ui| {
            ui.set_max_width(160.0);
            column.set(ui.max_rect());
            Markdown::new(&source).show(ui, &mut Recorder::default());
        });
        let column = column.get();
        for clipped in &output.shapes {
            let drawn = clipped.shape.visual_bounding_rect().intersect(clipped.clip_rect);
            if drawn.is_positive() {
                assert!(
                    drawn.left() >= column.left() - 0.5 && drawn.right() <= column.right() + 0.5,
                    "{theme:?}: {drawn:?} past the column {column:?}"
                );
            }
        }
        let found = baselines(&output.shapes);
        assert!(found.iter().filter(|(row, _)| url.contains(row.trim())).count() > 1, "the address breaks: {found:?}");
        let row_of_then = baseline_of(&found, "then");
        assert!(found.iter().any(|(row, y)| row.contains("a link") && (y - row_of_then).abs() <= 0.5), "{found:?}");
    }
}

/// Each kind of nesting a document can hold, `depth` levels deep: quotes, lists (bulleted and
/// numbered), lists in quotes, and maths in braces, roots, fractions, scripts and accents.
fn nested(depth: usize) -> Vec<String> {
    let mut sources: Vec<String> =
        ["> ", "- ", "1. ", "> - "].iter().map(|level| format!("{}x\n", level.repeat(depth))).collect();
    sources.push(format!("$${}x{}$$", "{".repeat(depth), "}".repeat(depth)));
    for command in ["\\sqrt", "\\frac", "\\hat", "x^"] {
        sources.push(format!("$${}x$$", command.repeat(depth)));
    }
    sources.push(format!("$${}x$$", "x^{".repeat(depth)));
    sources
}

/// The body of [`every_nesting_is_drawn_on_a_small_stack`], run in a process of its own so a
/// stack overflowing aborts that process, not the tests: each kind of nesting 100 000 levels
/// deep drawn on a thread with a 2 MiB stack, as a program's other threads have.
#[test]
#[ignore = "run in a child process by every_nesting_is_drawn_on_a_small_stack"]
fn nesting_drawn_on_a_small_stack() {
    let drawn = std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(|| {
            let ctx = themed(false);
            for source in nested(100_000) {
                frame_ctx(&ctx, Vec::new(), |ui| {
                    Markdown::new(&source).show(ui, &mut Recorder::default());
                });
            }
        })
        .expect("a thread for the document");
    assert!(drawn.join().is_ok(), "drawn without a panic");
}

/// However deeply quotes, lists and maths nest, the document is drawn on a thread with a 2 MiB
/// stack: past the nesting limit the rest is shown as written.
#[test]
fn every_nesting_is_drawn_on_a_small_stack() {
    let child = std::process::Command::new(std::env::current_exe().expect("the test binary"))
        .args(["--exact", "tests::nesting_drawn_on_a_small_stack", "--ignored", "--test-threads=1"])
        .output()
        .expect("the test binary runs");
    assert!(child.status.success(), "{:?}: {}", child.status, String::from_utf8_lossy(&child.stderr));
}

/// A flowchart of 20 000 or 100 000 linked nodes and the heaviest formulas the limits let through
/// (as long as [`math::SOURCE_LIMIT`], every piece nested to [`NESTING_LIMIT`]) are each drawn
/// within a second, a generous budget for one frame of a debug build (before the limits, such
/// input took from 1.7 s to 56 s); and while they stay the same, a document holding one is drawn
/// again within it. A formula past the limits is shown as written
/// (`nesting_or_length_past_the_limit_is_kept_as_written`): drawing it is laying out that much
/// text, which this budget does not measure.
#[test]
fn a_huge_flowchart_or_formula_is_drawn_within_a_frame_s_budget() {
    let budget = std::time::Duration::from_secs(1);
    let chains = [20_000, 100_000].map(|nodes| {
        let links: String = (0..nodes).map(|node| format!("N{node} --> N{}\n", node + 1)).collect();
        format!("flowchart TD\n{links}")
    });
    let filled = |piece: String| {
        let piece = format!("{piece} + ");
        piece.repeat(math::SOURCE_LIMIT / piece.len())
    };
    let formulas = [
        filled(format!("{}x", r"\sqrt ".repeat(NESTING_LIMIT))),
        filled(format!("{}x{}", "x^{".repeat(NESTING_LIMIT), "}".repeat(NESTING_LIMIT))),
    ];
    let ctx = themed(false);
    let timed = |draw: &mut dyn FnMut(&mut Ui)| {
        let started = std::time::Instant::now();
        frame_ctx(&ctx, Vec::new(), draw);
        started.elapsed()
    };
    for chain in &chains {
        let took = timed(&mut |ui| assert!(mermaid::show(ui, chain).is_none(), "too large to draw"));
        assert!(took < budget, "{took:?} for a flowchart of {} bytes", chain.len());
    }
    for formula in &formulas {
        assert!(formula.len() <= math::SOURCE_LIMIT);
        let took = timed(&mut |ui| {
            math::show(ui, formula, BODY_SIZE);
        });
        assert!(took < budget, "{took:?} for a formula of {} bytes", formula.len());
    }
    for source in [format!("```mermaid\n{}```\n", chains[0]), format!("$${}$$", formulas[0])] {
        let mut draw = |ui: &mut Ui| {
            Markdown::new(&source).show(ui, &mut Recorder::default());
        };
        timed(&mut draw);
        let took = timed(&mut draw);
        assert!(took < budget, "{took:?} for a document of {} bytes drawn again", source.len());
    }
}

/// How deep `blocks` nest, quotes and lists followed through each first block, and the blocks
/// innermost.
fn innermost(mut blocks: &[Block]) -> (usize, &[Block]) {
    let mut depth = 0;
    loop {
        blocks = match blocks.first() {
            Some(Block::Quote(inner)) => inner,
            Some(Block::List { items, .. }) if !items.is_empty() => &items[0].blocks,
            _ => return (depth, blocks),
        };
        depth += 1;
    }
}

/// Quotes and lists nest as deep as the limit; one deeper is shown as its source, as written,
/// in a code block where it stands.
#[test]
fn quotes_and_lists_past_the_nesting_limit_are_shown_as_written() {
    for level in ["> ", "- ", "1. ", "> - "] {
        let at_limit = format!("{}x\n", level.repeat(NESTING_LIMIT / level.split_whitespace().count()));
        let blocks = parse(&at_limit);
        let (depth, inner) = innermost(&blocks);
        assert_eq!(depth, NESTING_LIMIT, "{level:?}");
        assert!(matches!(inner, [Block::Paragraph(_)]), "{level:?}: {inner:?}");

        let past = format!("{}x\n", level.repeat(NESTING_LIMIT + 3));
        let blocks = parse(&past);
        let (depth, inner) = innermost(&blocks);
        assert_eq!(depth, NESTING_LIMIT, "{level:?}");
        let [Block::Code { language, code, closed: true }] = inner else { panic!("{level:?}: {inner:?}") };
        assert!(language.is_empty() && code.ends_with('x') && past.contains(code.as_str()), "{level:?}: {code:?}");
    }
}

/// A document is read the first frame it is drawn and not again while its source stays the
/// same; another source is read anew.
#[test]
fn a_document_is_read_once_while_its_source_stays_the_same() {
    use egui::cache::{CacheTrait, FrameCache};
    let ctx = themed(false);
    let mut read_in = Vec::new();
    let mut kept = Vec::new();
    for source in ["# Title\n\nText", "# Title\n\nText", "# Title\n\nText", "# Other"] {
        frame_ctx(&ctx, Vec::new(), |ui| {
            Markdown::new(source).show(ui, &mut Recorder::default());
            kept.push(ui.ctx().memory_mut(|memory| memory.caches.cache::<FrameCache<Arc<[Block]>, Reading>>().len()));
            read_in.push(read(ui.ctx(), source));
        });
    }
    assert_eq!(kept[0], 1, "drawing it kept what it read");
    assert!(Arc::ptr_eq(&read_in[0], &read_in[1]) && Arc::ptr_eq(&read_in[1], &read_in[2]));
    assert!(!Arc::ptr_eq(&read_in[2], &read_in[3]));
}

/// Where each run of text `shapes` paint sits: its text and the box it is laid out in (its
/// advance, not its ink).
fn text_boxes(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
    trellis_egui::testing::shapes(shapes)
        .into_iter()
        .filter_map(|shape| match shape {
            egui::Shape::Text(text) => {
                Some((text.galley.text().to_string(), text.galley.rect.translate(text.pos.to_vec2())))
            }
            _ => None,
        })
        .collect()
}

/// The box of the painted text that is `text`.
fn box_of(found: &[(String, Rect)], text: &str) -> Rect {
    found
        .iter()
        .find(|(run, _)| run.trim() == text)
        .map(|(_, at)| *at)
        .unwrap_or_else(|| panic!("{text:?} in {found:?}"))
}

/// In a table whose columns are aligned left, centred, right and not at all, every cell's text
/// lies within its own column, under its header and clear of the next column, set as its column
/// says, and level with the rest of its row, in every theme.
#[test]
fn table_cells_keep_to_their_columns_and_alignment() {
    let source = "\
| Left | Centre | Right | Plain |
|:-----|:------:|------:|-------|
| l1 | c1 | 1 | p1 |
| a longer left | [centred link](https://example.com) | 4210 | plain text |
";
    let columns = [
        (["Left", "l1", "a longer left"], 0.0),
        (["Centre", "c1", "centred link"], 0.5),
        (["Right", "1", "4210"], 1.0),
        (["Plain", "p1", "plain text"], 0.0),
    ];
    for theme in Theme::ALL {
        let output = frame_ctx(&in_theme(theme), Vec::new(), |ui| {
            Markdown::new(source).show(ui, &mut Recorder::default());
        });
        let found = text_boxes(&output.shapes);
        let spans: Vec<Rect> = columns
            .iter()
            .map(|(texts, _)| texts.iter().map(|text| box_of(&found, text)).fold(Rect::NOTHING, Rect::union))
            .collect();
        for pair in spans.windows(2) {
            assert!(pair[0].right() < pair[1].left(), "{theme:?}: columns overlap or swap: {spans:?}");
        }
        for ((texts, share), span) in columns.iter().zip(&spans) {
            let anchor = |at: Rect| at.left() + at.width() * share;
            let anchors: Vec<f32> = texts.iter().map(|text| anchor(box_of(&found, text))).collect();
            let first = anchors[0];
            assert!(
                anchors.iter().all(|at| (at - first).abs() <= 1.0),
                "{theme:?}: {texts:?} set at {anchors:?} in {span:?}"
            );
        }
        for row in 0..3 {
            let middles: Vec<f32> = columns.iter().map(|(texts, _)| box_of(&found, texts[row]).center().y).collect();
            assert!(middles.iter().all(|y| (y - middles[0]).abs() <= 1.0), "{theme:?}: row {row} set at {middles:?}");
        }
    }
}

/// Display maths wider than the column scrolls sideways within it rather than spilling past
/// it, in every theme.
#[test]
fn display_maths_wider_than_the_column_stays_within_it() {
    let source = "Before\n\n$$a_1+a_2+a_3+a_4+a_5+a_6+a_7+a_8+a_9+a_{10}+a_{11}+a_{12}+a_{13}+a_{14}$$\n\nAfter";
    for theme in Theme::ALL {
        let column = std::cell::Cell::new(Rect::NOTHING);
        let output = frame_ctx(&in_theme(theme), Vec::new(), |ui| {
            ui.set_max_width(160.0);
            column.set(ui.max_rect());
            Markdown::new(source).show(ui, &mut Recorder::default());
        });
        let column = column.get();
        for clipped in &output.shapes {
            let drawn = clipped.shape.visual_bounding_rect().intersect(clipped.clip_rect);
            if drawn.is_positive() {
                assert!(
                    drawn.left() >= column.left() - 0.5 && drawn.right() <= column.right() + 0.5,
                    "{theme:?}: {drawn:?} past the column {column:?}"
                );
            }
        }
    }
}

/// Every byte of text held in `blocks`: what drawing them lays out.
fn text_bytes(blocks: &[Block]) -> usize {
    fn inline(pieces: &[Inline]) -> usize {
        pieces
            .iter()
            .map(|piece| match piece {
                Inline::Text(text, _) | Inline::Code(text, _) | Inline::Html(text) => text.len(),
                Inline::Link { text, url, .. } => text.len() + url.len(),
                Inline::Math { source, .. } => source.len(),
                Inline::LineBreak => 0,
            })
            .sum()
    }
    blocks
        .iter()
        .map(|block| match block {
            Block::Heading { inline: pieces, .. } | Block::Paragraph(pieces) => inline(pieces),
            Block::Code { language, code, .. } => language.len() + code.len(),
            Block::Quote(inner) => text_bytes(inner),
            Block::List { items, .. } => items.iter().map(|item| text_bytes(&item.blocks)).sum(),
            Block::Table { header, rows, .. } => {
                std::iter::once(header).chain(rows).flatten().map(|cell| inline(cell)).sum()
            }
            Block::Rule | Block::Omitted { .. } => 0,
        })
        .sum()
}

/// Sources twice [`DOCUMENT_LIMIT`] long, each shaped as a document a model or a file might
/// send: a list nested ever deeper (past the nesting limit, shown as written), a code block,
/// paragraphs.
fn past_the_document_limit() -> Vec<String> {
    let lines = |line: &dyn Fn(usize) -> String| {
        let mut source = String::new();
        let mut at = 0;
        while source.len() < 2 * DOCUMENT_LIMIT {
            source.push_str(&line(at));
            at += 1;
        }
        source
    };
    vec![
        lines(&|depth| format!("{}- x\n", "  ".repeat(depth))),
        format!("```\n{}```\n", lines(&|at| format!("let line_{at} = {at};\n"))),
        lines(&|at| format!("Paragraph {at}, *some* words and `code`.\n\n")),
    ]
}

/// However long the source, what is read of it, and so what drawing it lays out (egui keeps
/// some 170 bytes a byte of text laid out), is at most [`DOCUMENT_LIMIT`] bytes of text; the
/// rest, cut after a line, is said to be left.
#[test]
fn a_document_is_read_up_to_the_limit() {
    for source in past_the_document_limit() {
        let blocks = parse(&source);
        let read = text_bytes(&blocks);
        assert!(read <= DOCUMENT_LIMIT, "{read} bytes of text read from {} bytes", source.len());
        let Some(Block::Omitted { bytes }) = blocks.last() else { panic!("no note of what is left") };
        let head = source.len() - bytes;
        assert!(head <= DOCUMENT_LIMIT && source[..head].ends_with('\n'), "cut at {head}");
        assert_eq!(blocks.iter().filter(|block| matches!(block, Block::Omitted { .. })).count(), 1);
    }
}

/// A source at the limit is read whole; one with no line break past it is cut on a character.
#[test]
fn the_limit_cuts_after_a_line_or_on_a_character() {
    let whole = format!("{}\n", "x".repeat(DOCUMENT_LIMIT - 1));
    assert!(!parse(&whole).iter().any(|block| matches!(block, Block::Omitted { .. })));
    let unbroken = "é".repeat(DOCUMENT_LIMIT);
    let Some(Block::Omitted { bytes }) = parse(&unbroken).last().cloned() else { panic!("no note") };
    assert_eq!(bytes, unbroken.len() - DOCUMENT_LIMIT, "two-byte characters, cut at the limit");
    let odd = format!("a{unbroken}");
    let Some(Block::Omitted { bytes }) = parse(&odd).last().cloned() else { panic!("no note") };
    assert_eq!(bytes, odd.len() - (DOCUMENT_LIMIT - 1), "a character not split");
}

/// What is left of a long document is said in a note, in every language.
#[test]
fn what_is_left_is_said() {
    let blocks = [Block::Paragraph(vec![Inline::Text("read".into(), Style::default())]), Block::Omitted { bytes: 9 }];
    let ctx = themed(false);
    let output = frame_ctx(&ctx, Vec::new(), |ui| {
        let mut host = Recorder::default();
        render::show(ui, &blocks, &mut render::Context::new(&mut host, egui::Id::new("doc"), false));
    });
    let found = text_boxes(&output.shapes);
    let note = trellis_egui::words().text("trellis-markdown-too-long");
    assert!(!note.starts_with("trellis-"), "{note}");
    assert!(box_of(&found, &note).top() > box_of(&found, "read").bottom(), "{found:?}");
}

/// The first paragraph of `source`, its pieces.
fn paragraph(source: &str) -> Vec<Inline> {
    match parse(source).into_iter().next() {
        Some(Block::Paragraph(pieces)) => pieces,
        other => panic!("not a paragraph: {other:?}"),
    }
}

/// A badge, an image in a link, is one link to the outer target, its text the image's.
#[test]
fn a_badge_link_goes_to_its_outer_target() {
    let link = |text: &str, url: &str| Inline::Link { text: text.into(), url: url.into(), style: Style::default() };
    assert_eq!(
        paragraph("[![build](https://a.example/badge.svg)](https://b.example/ci)"),
        [link("build", "https://b.example/ci")]
    );
    assert_eq!(paragraph("[go ![icon](i.png) now](https://b.example)"), [link("go icon now", "https://b.example")]);
    assert_eq!(
        paragraph("[![](https://a.example/badge.svg)](https://b.example)"),
        [link("https://a.example/badge.svg", "https://b.example")]
    );
}

/// Emphasis of one kind nested in itself keeps the outer one's style after the inner closes.
#[test]
fn nested_emphasis_of_one_kind_keeps_its_style() {
    let italic = Style { italic: true, ..Style::default() };
    let bold = Style { bold: true, ..Style::default() };
    let struck = Style { struck: true, ..Style::default() };
    for (source, style) in [("*a *b* c*", italic), ("**a __b__ c**", bold), ("~~a ~~b~~ c~~", struck)] {
        let pieces = paragraph(source);
        assert_eq!(pieces.last(), Some(&Inline::Text(" c".into(), style)), "{source}: {pieces:?}");
    }
    assert_eq!(paragraph("**a** b").last(), Some(&Inline::Text(" b".into(), Style::default())));
}

/// A task list's boxes are read whether its items are tight or loose.
#[test]
fn a_loose_task_list_keeps_its_boxes() {
    for source in ["- [x] a\n- [ ] b\n", "- [x] a\n\n- [ ] b\n", "1. [ ] a\n\n   more\n2. [x] b\n"] {
        let blocks = parse(source);
        let [Block::List { items, .. }] = blocks.as_slice() else { panic!("{blocks:?}") };
        let checked: Vec<Option<bool>> = items.iter().map(|item| item.checked).collect();
        let expected = if source.starts_with('-') { [Some(true), Some(false)] } else { [Some(false), Some(true)] };
        assert_eq!(checked, expected, "{source:?}");
    }
}

/// A fence closed in a quote, or in a list in a quote, is closed; one left open is not, and a
/// line that only looks like a closing fence in a quote does not close a block outside one.
#[test]
fn a_fence_closed_in_a_quote_is_closed() {
    let closed = |source: &str| {
        let mut blocks = parse(source);
        loop {
            blocks = match blocks.into_iter().next() {
                Some(Block::Quote(inner)) => inner,
                Some(Block::List { items, .. }) => items.into_iter().next().map(|item| item.blocks).unwrap_or_default(),
                Some(Block::Code { closed, .. }) => return closed,
                other => panic!("{source:?}: {other:?}"),
            };
        }
    };
    assert!(closed("> ```mermaid\n> graph TD\n> A-->B\n> ```\n"));
    assert!(closed(">> ~~~\n>> x\n>> ~~~"));
    assert!(closed("> - ```\n>   x\n>   ```\n"));
    assert!(!closed("> ```mermaid\n> graph TD\n> A-->B\n"));
    assert!(!closed("```\nx\n> ```"));
}

/// Links by reference repeat their address wherever they are used, the address standing in
/// for the text of one that has none: however many there are, the text read is at most
/// [`DOCUMENT_LIMIT`] bytes and the rest is said to be left.
#[test]
fn references_expand_within_the_document_limit() {
    let address = format!("https://example.com/{}", "a".repeat(1000));
    for uses in ["[x] ", "[][x] ", "[x][] "] {
        // Within the limit of the source, so all of it is read.
        let source = format!("[x]: {address}\n\n{}\n", uses.repeat(80_000));
        assert!(source.len() < DOCUMENT_LIMIT);
        let blocks = parse(&source);
        let read = text_bytes(&blocks);
        assert!(read <= DOCUMENT_LIMIT, "{uses:?}: {read} bytes of text read from {} bytes", source.len());
        let Some(Block::Omitted { bytes }) = blocks.last() else { panic!("{uses:?}: no note of what is left") };
        assert!(*bytes > 0 && *bytes < source.len());
        assert_eq!(blocks.iter().filter(|block| matches!(block, Block::Omitted { .. })).count(), 1);
        let [Block::Paragraph(pieces), Block::Omitted { .. }] = blocks.as_slice() else { panic!("{uses:?}") };
        assert!(pieces.len() > 100, "what fits is kept: {}", pieces.len());
    }
}

/// Records the keys of the diagrams it is offered.
#[derive(Default)]
struct Keys(Vec<egui::Id>);

impl Host for Keys {
    fn diagram(&mut self, _ui: &mut Ui, diagram: &Diagram<'_>) -> bool {
        self.0.push(diagram.id);
        false
    }
}

/// A block's key depends only on where it is in the document: formulas before it, wide enough to
/// scroll in a narrow column and not in a wide one, do not move it.
#[test]
fn block_ids_do_not_depend_on_the_width() {
    let maths = "x+y+z+w+x+y+z+w+x+y+z+w+x+y+z+w+x+y+z+w+x+y+z+w";
    let source = format!(
        "Text ${maths}$ here.\n\n```mermaid\ngraph TD\nA-->B\n```\n\n| a |\n|---|\n| ${maths}$ |\n\n$${maths}$$\n\n\
         ```mermaid\nflowchart LR\nC-->D\n```\n"
    );
    let ctx = themed(false);
    let mut salt = egui::Id::NULL;
    let keys = [2000.0, 120.0].map(|width| {
        let mut host = Keys::default();
        frame_ctx(&ctx, Vec::new(), |ui| {
            ui.set_max_width(width);
            salt = ui.make_persistent_id(("trellis-markdown", egui::Id::new("doc")));
            Markdown::new(&source).id_salt("doc").show(ui, &mut host);
        });
        // A pass egui may repeat offers them again.
        host.0.truncate(2);
        host.0
    });
    assert_eq!(keys[0], [salt.with(1), salt.with(3)], "the first block, then the third after the table");
    assert_eq!(keys[1], keys[0]);
}

/// A document's salt is salted with the `Ui` it is shown in: the same salt under two parents
/// keys its blocks apart.
#[test]
fn one_salt_under_two_parents_keys_two_documents_apart() {
    let ctx = themed(false);
    let mut keys = [Vec::new(), Vec::new()];
    frame_ctx(&ctx, Vec::new(), |ui| {
        for (at, parent) in ["first", "second"].into_iter().enumerate() {
            ui.push_id(parent, |ui| {
                let mut host = Keys::default();
                Markdown::new("```mermaid\ngraph TD\nA-->B\n```\n").id_salt("doc").show(ui, &mut host);
                keys[at] = host.0;
            });
        }
    });
    assert!(!keys[0].is_empty() && !keys[1].is_empty(), "both diagrams offered");
    assert_ne!(keys[0][0], keys[1][0]);
}
