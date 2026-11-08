use std::{fs, io, path::Path};

pub fn read_fixture(name: &str) -> io::Result<Vec<u8>> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
}

pub fn recorded_response(heading: &str, fence: &str) -> &'static [u8] {
    let document = include_str!("../../docs/api-transcripts.md");
    let (_, transcript) = document.split_once(heading).expect("transcript heading");
    let (transcript, _) = transcript.split_once("\n## ").expect("next section");
    // JSON transcripts contain a request first and the response last.
    let (_, response) = transcript.rsplit_once(fence).expect("response code block");
    let (response, _) = response.split_once("```\n").expect("closing code fence");

    response.as_bytes()
}
