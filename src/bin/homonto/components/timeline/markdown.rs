use ratatui::text::Line;
use tui_markdown::{
    Options,
    pulldown_cmark::{self, Event, Parser},
};

/// The lines of `text` rendered from markdown, with tables at most `width` columns wide.
/// A single line break stays a line break, since models often end lines without a blank one.
pub(super) fn lines(text: &str, width: u16) -> Vec<Line<'_>> {
    // Only tables and strikethrough: the rest of what `tui-markdown` turns on (footnotes,
    // metadata blocks, sub- and superscript, ...) is rare in answers and stays plain text. Not
    // math either: it would take `$HOME` in a command for a formula.
    let extensions = pulldown_cmark::Options::ENABLE_TABLES
        .union(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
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
