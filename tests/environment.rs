use std::path::Path;

use harness::config::utils::context;

#[test]
fn context_lists_the_working_directory_and_the_operating_system() {
    assert_eq!(
        context(Path::new("/home/adam/project"), "linux"),
        "<environment_context>\n  <cwd>/home/adam/project</cwd>\n  <os>linux</os>\n</environment_context>"
    );
}

#[test]
fn context_escapes_xml_in_the_working_directory() {
    assert_eq!(
        context(Path::new("/tmp/a<b>&c"), "linux"),
        "<environment_context>\n  <cwd>/tmp/a&lt;b&gt;&amp;c</cwd>\n  <os>linux</os>\n</environment_context>"
    );
}
