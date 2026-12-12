//! The banner at the top of the history: a horse's head in a bridle next to the app's name.

use ratatui::{
    style::{Color, Style, Stylize},
    text::{Line, Span},
};

/// Pixel art of the head, facing left. Each terminal row shows two pixel rows (see `cell`).
const HORSE: [&str; 12] = [
    "......L.L.....",
    ".....LLLLM....",
    "....LLLLLMM...",
    "....LELLLHMM..",
    "...LLLLLHLMM..",
    "..LLLLLLHLLMM.",
    ".HHHLLLHdLLMM.",
    "HLLLHHHH.dLLMM",
    "LLLLL.....LLMM",
    "nLLLn.....LLLM",
    ".nnn.......LLM",
    "..............",
];

/// Space between the horse and the text.
const GAP: &str = "   ";

pub(crate) fn lines() -> Vec<Line<'static>> {
    let text = [
        Line::default(),
        Line::from(vec![
            "homonto".bold(),
            concat!(" v", env!("CARGO_PKG_VERSION")).dark_gray(),
        ]),
        Line::from("an agent harness for LLMs".dark_gray()),
        Line::from("Ctrl+C to quit".dark_gray()),
        Line::default(),
        Line::default(),
    ];

    horse_rows()
        .zip(text)
        .map(|(horse, text)| {
            let mut spans = horse;
            spans.push(GAP.into());
            spans.extend(text.spans);
            Line::from(spans)
        })
        .collect()
}

fn horse_rows() -> impl Iterator<Item = Vec<Span<'static>>> {
    let (pairs, _) = HORSE.as_chunks::<2>();
    pairs.iter().map(|[top, bottom]| {
        top.bytes()
            .zip(bottom.bytes())
            .map(|(top, bottom)| cell(color(top), color(bottom)))
            .collect()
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
