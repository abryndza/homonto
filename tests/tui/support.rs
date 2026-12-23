//! Drives the real homonto binary in a terminal emulator, so a test reads as what the user
//! types and sees.

use std::{
    process,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use fake_responses_api::{API_KEY, FakeResponsesApi, Reply, Request, ResponseSteps, Scenario};
use tui_test::{
    AutomaticRecording, AutomaticRecordingMode, Backend, KeyAction, OpenOptions, Operation,
    OperationResult, RunOptions, Session,
};

const TIMEOUT_MS: u64 = 5_000;

pub(crate) struct Tui {
    session: Session,
    server: FakeResponsesApi,
}

impl Tui {
    /// Starts homonto with a fake model that gives the same short answer to every request.
    pub(crate) fn start(cols: u16, rows: u16) -> Self {
        let answer = Reply::stream(ResponseSteps::new().text(["Hi."]).build());
        Self::start_with(cols, rows, Scenario::new([answer]).repeating())
    }

    /// Starts homonto and waits until it has drawn the chat input.
    pub(crate) fn start_with(cols: u16, rows: u16, scenario: Scenario) -> Self {
        let server = FakeResponsesApi::start(scenario).expect("the fake server did not start");
        let session = Session::new(unique_session_name());
        let defaults = OpenOptions::default();
        session
            .run(RunOptions {
                backend: Backend::Alacritty,
                program: env!("CARGO_BIN_EXE_homonto").to_owned(),
                args: Vec::new(),
                profile: defaults.profile,
                cols,
                rows,
                cwd: None,
                env: vec![
                    ("AZURE_OPENAI_ENDPOINT".to_owned(), server.url().to_owned()),
                    ("AZURE_OPENAI_KEY".to_owned(), API_KEY.to_owned()),
                ],
                wait_ready: Some(false),
                restart: true,
                timeouts: defaults.timeouts,
                recording: AutomaticRecording {
                    mode: AutomaticRecordingMode::Disabled,
                    directory: None,
                },
                style: defaults.style,
            })
            .expect("homonto did not start");

        let tui = Self { session, server };
        tui.wait_for("Type a message");
        tui
    }

    pub(crate) fn type_text(&self, text: &str) {
        self.execute(Operation::Write {
            data: text.to_owned(),
        });
    }

    /// Pastes like a terminal with bracketed paste: the text between the paste markers, with
    /// line breaks as `\r`.
    pub(crate) fn paste(&self, text: &str) {
        let text = text.replace('\n', "\r");
        self.execute(Operation::Write {
            data: format!("\x1b[200~{text}\x1b[201~"),
        });
    }

    /// Key names as `tui-test` reads them, e.g. `Enter`, `Shift+Enter`, `Ctrl+C`.
    pub(crate) fn press(&self, keys: &[&str]) {
        self.execute(Operation::Key {
            keys: keys.iter().map(|&key| key.to_owned()).collect(),
            action: KeyAction::Press,
        });
    }

    /// Clicks `text` on the screen with the left button.
    pub(crate) fn click(&self, text: &str) {
        self.session
            .get_by_text(text)
            .click()
            .unwrap_or_else(|error| {
                panic!("{text:?} could not be clicked: {error}\n{}", self.screen())
            });
    }

    /// The screen changes a moment after the input, so check for text with this, not `screen`.
    pub(crate) fn wait_for(&self, text: &str) {
        self.session
            .get_by_text(text)
            .wait_with_timeout(Some(TIMEOUT_MS))
            .unwrap_or_else(|error| panic!("{text:?} never showed up: {error}\n{}", self.screen()));
    }

    pub(crate) fn wait_until_gone(&self, text: &str) {
        self.session
            .get_by_text(text)
            .wait_hidden(Some(TIMEOUT_MS))
            .unwrap_or_else(|error| panic!("{text:?} is still there: {error}\n{}", self.screen()));
    }

    /// Waits until the model has got `count` requests and returns them, oldest first.
    #[expect(
        clippy::disallowed_methods,
        reason = "these tests are synchronous, so there is no runtime to block"
    )]
    pub(crate) fn wait_for_requests(&self, count: usize) -> Vec<Request> {
        let deadline = Instant::now() + Duration::from_millis(TIMEOUT_MS);
        loop {
            let requests = self.server.requests();
            if requests.len() >= count {
                return requests;
            }
            assert!(
                Instant::now() < deadline,
                "expected {count} requests, got {}:\n{}",
                requests.len(),
                self.screen()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// The visible rows, one line each.
    pub(crate) fn screen(&self) -> String {
        let OperationResult::Text(text) = self.execute(Operation::Text { full: false }) else {
            panic!("expected the screen text");
        };
        text
    }

    /// Waits for the program to put something on the clipboard.
    pub(crate) fn clipboard(&self) -> String {
        self.execute(Operation::WaitClipboard {
            timeout_ms: Some(TIMEOUT_MS),
        });
        let OperationResult::Clipboard(text) = self.execute(Operation::GetClipboard) else {
            panic!("expected the clipboard");
        };
        text
    }

    /// Returns once the program has redrawn for the new size.
    pub(crate) fn resize(&self, cols: u16, rows: u16) {
        self.execute(Operation::Resize { cols, rows });
        self.execute(Operation::WaitIdle {
            timeout_ms: Some(TIMEOUT_MS),
        });
    }

    pub(crate) fn wait_for_exit(&self) {
        self.execute(Operation::WaitExit {
            timeout_ms: Some(TIMEOUT_MS),
        });
    }

    fn execute(&self, operation: Operation) -> OperationResult {
        self.session
            .execute(operation)
            .unwrap_or_else(|error| panic!("terminal operation failed: {error}"))
    }
}

impl Drop for Tui {
    fn drop(&mut self) {
        // The session may already be gone after the program quit; nothing is left to close then.
        drop(self.session.execute(Operation::Close));
    }
}

/// Sessions share one daemon by name, so tests running in parallel need names of their own.
fn unique_session_name() -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("homonto-test-{}-{number}", process::id())
}
