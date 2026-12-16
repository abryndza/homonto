//! The horse's head in a bridle, as pixel art.

use ratatui::{
    style::{Color, Style},
    text::Span,
};

/// Ten pixel rows facing left, two per terminal row (see `cell`). The top two stay empty
/// so a frame can raise the head.
pub(super) type Horse = [&'static str; 10];

/// Empty columns before the horse, where the puff of a snort goes.
pub(super) const MARGIN: u16 = 3;
pub(super) const WIDTH: u16 = 10;

pub(super) const STILL: Horse = [
    "..........",
    "..........",
    "....L.L...",
    "...LLLLM..",
    "..LELLHMM.",
    ".LLLLHLMM.",
    "HHHHHdLLMM",
    "LLLL..LLMM",
    "nLLn...LLM",
    ".nn....LLM",
];

pub(super) const BLINK: Horse = [
    "..........",
    "..........",
    "....L.L...",
    "...LLLLM..",
    "..LLLLHMM.",
    ".LLLLHLMM.",
    "HHHHHdLLMM",
    "LLLL..LLMM",
    "nLLn...LLM",
    ".nn....LLM",
];

pub(super) const EAR_TWITCH: Horse = [
    "..........",
    "..........",
    "...L..L...",
    "...LLLLM..",
    "..LELLHMM.",
    ".LLLLHLMM.",
    "HHHHHdLLMM",
    "LLLL..LLMM",
    "nLLn...LLM",
    ".nn....LLM",
];

pub(super) const HEAD_UP: Horse = [
    "..........",
    "....L.L...",
    "...LLLLM..",
    "..LELLHMM.",
    ".LLLLHLMM.",
    "HHHHHdLLMM",
    "LLLL..LLMM",
    "nLLn...LLM",
    ".nn....LLM",
    ".......LLM",
];

/// The terminal rows of `horse`, one span per cell, `MARGIN` included.
pub(super) fn rows(horse: &Horse) -> impl Iterator<Item = Vec<Span<'static>>> {
    let (pairs, _) = horse.as_chunks::<2>();
    pairs.iter().map(|[top, bottom]| {
        let margin = (0..MARGIN).map(|_| Span::raw(" "));
        let pixels = top
            .bytes()
            .zip(bottom.bytes())
            .map(|(top, bottom)| cell(color(top), color(bottom)));
        margin.chain(pixels).collect()
    })
}

/// The upper half block shows the top pixel in its foreground and the bottom one in its
/// background, so one cell holds two square pixels.
fn cell(top: Option<Color>, bottom: Option<Color>) -> Span<'static> {
    match (top, bottom) {
        (None, None) => Span::raw(" "),
        (Some(top), None) => Span::styled("▀", Style::new().fg(top)),
        (None, Some(bottom)) => Span::styled("▄", Style::new().fg(bottom)),
        (Some(top), Some(bottom)) => Span::styled("▀", Style::new().fg(top).bg(bottom)),
    }
}

fn color(pixel: u8) -> Option<Color> {
    match pixel {
        b'L' => Some(Color::Rgb(150, 92, 48)),  // coat
        b'd' => Some(Color::Rgb(92, 56, 30)),   // shade under the cheek
        b'n' => Some(Color::Rgb(120, 74, 40)),  // muzzle
        b'M' => Some(Color::Rgb(70, 44, 26)),   // mane
        b'E' => Some(Color::Rgb(20, 20, 20)),   // eye
        b'H' => Some(Color::Rgb(232, 186, 84)), // bridle
        _ => None,
    }
}
