use ratatui::{buffer::Buffer, text::Line, widgets::Paragraph};

use crate::{
    components::timeline::{banner::Banner, conversation::Conversation, question::Question},
    framework::{Clock, Part},
    ui::{Items, render_in, wrapped},
};

/// The banner is the first item of the timeline.
pub(super) const BANNER: usize = 0;

/// What the timeline shows, as one list: the banner, the conversation, then the open question.
pub(super) struct TimelineItems<'a> {
    banner: &'a Banner,
    conversation: &'a Conversation,
    question: Option<&'a Question>,
}

enum Item {
    Banner,
    Conversation(usize),
    Question,
}

impl<'a> TimelineItems<'a> {
    pub(super) fn new(
        banner: &'a Banner,
        conversation: &'a Conversation,
        question: Option<&'a Question>,
    ) -> Self {
        Self {
            banner,
            conversation,
            question,
        }
    }

    /// Where item `index` of the conversation is in the timeline.
    pub(super) fn conversation(index: usize) -> usize {
        BANNER + 1 + index
    }

    /// Where the question is in a timeline that shows `conversation`.
    pub(super) fn question(conversation: &Conversation) -> usize {
        Self::conversation(conversation.count())
    }

    fn item(&self, index: usize) -> Item {
        match index.checked_sub(Self::conversation(0)) {
            None => Item::Banner,
            Some(index) if index < self.conversation.count() => Item::Conversation(index),
            Some(_) => Item::Question,
        }
    }
}

impl Items for TimelineItems<'_> {
    fn count(&self) -> usize {
        Self::question(self.conversation) + usize::from(self.question.is_some())
    }

    fn rows(&self, index: usize, width: u16) -> usize {
        match self.item(index) {
            Item::Banner => banner(self.banner, None).line_count(width),
            Item::Conversation(index) => self.conversation.rows(index, width),
            Item::Question => self.question.map_or(0, |question| question.height(width)),
        }
    }

    fn draw(&self, index: usize, part: Part, buf: &mut Buffer, clock: &mut Clock) {
        match self.item(index) {
            Item::Banner => render_in(banner(self.banner, Some(clock)), part, buf),
            Item::Conversation(index) => self.conversation.draw(index, part, buf, clock),
            Item::Question => {
                if let Some(question) = self.question {
                    render_in(question.paragraph(), part, buf);
                }
            }
        }
    }
}

/// The banner and a blank line under it. Without a clock the horse stands still, in as many rows.
fn banner(banner: &Banner, clock: Option<&mut Clock>) -> Paragraph<'static> {
    let mut lines = banner.lines(clock);
    lines.push(Line::default());
    wrapped(lines)
}
