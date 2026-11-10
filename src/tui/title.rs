//! The title of a reasoning summary part.

const NO_TITLE: &str = "Thought";

/// The inner text of a leading `**…**` heading, else the first non-empty line without its
/// leading `#`. `Thought` if there is no text, or only an HTML comment placeholder after the
/// heading.
pub(super) fn reasoning_title(text: &str) -> String {
    let text = text.trim();
    let heading = bold_heading(text);
    let body = heading.map_or(text, |(_, rest)| rest.trim());

    if is_placeholder(body) {
        return NO_TITLE.to_owned();
    }
    match heading {
        Some((title, _)) => title.to_owned(),
        None => first_line_title(text),
    }
}

/// The inner text of a `**…**` heading on one line at the start of `text`, and what follows it.
fn bold_heading(text: &str) -> Option<(&str, &str)> {
    let (inner, rest) = text.strip_prefix("**")?.split_once("**")?;
    let inner = inner.trim();
    (!inner.is_empty() && !inner.contains('\n')).then_some((inner, rest))
}

fn is_placeholder(text: &str) -> bool {
    text.starts_with("<!--") && text.ends_with("-->")
}

fn first_line_title(text: &str) -> String {
    text.lines()
        .map(|line| line.trim_start_matches('#').trim())
        .find(|line| !line.is_empty())
        .unwrap_or(NO_TITLE)
        .to_owned()
}
