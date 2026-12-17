use ratatui::text::Line;
use tui_markdown::{
    Options,
    pulldown_cmark::{self, Event, Parser},
};

/// The lines of `text` rendered from markdown, with tables at most `width` columns wide.
/// A single line break stays a line break, since models often end lines without a blank one.
pub(super) fn lines(text: &str, width: u16) -> Vec<Line<'_>> {
    // Only what models write in answers: tables, strikethrough, task lists. The rest of what
    // `tui-markdown` turns on (footnotes, metadata blocks, sub- and superscript, ...) stays plain
    // text. Not math either: it would take `$HOME` in a command for a formula.
    let extensions = pulldown_cmark::Options::ENABLE_TABLES
        | pulldown_cmark::Options::ENABLE_STRIKETHROUGH
        & pulldown_cmark::Options::ENABLE_TASKLISTS
        | pulldown_cmark::Options::ENABLE_GFM;
    let events = Parser::new_ext(text, extensions).map(|event| {
        if event == Event::SoftBreak {
            Event::HardBreak
        } else {
            event
        }
    });
    Options::default()
        .table_width(width)
        .render_events(events)
        .lines
}
