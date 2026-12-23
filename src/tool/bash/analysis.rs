use tree_sitter::{Node, Parser};

/// The syntax a read-only command may be built of. With anything else, such as a redirection, a
/// substitution or a variable, the user is asked.
const SAFE_SYNTAX: [&str; 17] = [
    "program",
    "list",
    "pipeline",
    "command",
    "command_name",
    "word",
    "number",
    "string",
    "string_content",
    "raw_string",
    "concatenation",
    "\"",
    "|",
    "&&",
    "||",
    ";",
    "&",
];

enum Options {
    /// The program writes nothing and runs nothing, whatever its options are.
    Any,
    /// Only these are known to be safe, for a program that also has ones like `find -delete` or
    /// `sort -o`. A list of the unsafe ones would let through any that it forgets.
    Only(&'static [&'static str]),
}

/// The first words of a command, and the options it may have.
const SAFE_COMMANDS: [(&[&str], Options); 15] = [
    (&["cat"], Options::Any),
    (&["echo"], Options::Any),
    (&["grep"], Options::Any),
    (&["head"], Options::Any),
    (&["ls"], Options::Any),
    (&["pwd"], Options::Any),
    (&["stat"], Options::Any),
    (&["tail"], Options::Any),
    (&["true"], Options::Any),
    (&["wc"], Options::Any),
    (&["git", "status"], Options::Any),
    (
        &["git", "diff"],
        Options::Only(&["--cached", "--name-only", "--staged", "--stat", "--"]),
    ),
    (
        &["git", "log"],
        Options::Only(&["--graph", "--oneline", "--stat", "-n", "-p", "--"]),
    ),
    (
        &["find"],
        Options::Only(&[
            "-iname",
            "-maxdepth",
            "-mindepth",
            "-name",
            "-not",
            "-o",
            "-path",
            "-size",
            "-type",
        ]),
    ),
    (
        &["sort"],
        Options::Only(&["-h", "-k", "-n", "-nr", "-r", "-rn", "-u"]),
    ),
];

/// Whether the command surely changes nothing. `false` also when it can't be told.
pub(super) fn is_read_only(command: &str) -> bool {
    if may_differ_in_bash(command) {
        return false;
    }

    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_bash::LANGUAGE.into())
        .is_err()
    {
        return false;
    }
    parser
        .parse(command, None)
        .is_some_and(|tree| !tree.root_node().has_error() && is_safe(tree.root_node(), command))
}

/// For some texts the tree is not what bash runs. An example in two lines:
///
/// ```text
/// ls
/// \rm a
/// ```
///
/// tree-sitter sees `ls` with two arguments. Bash runs `ls`, and then `rm a`. The differences are in
/// how lines and escaped spaces are read, so a command with any of them is not judged by its tree.
fn may_differ_in_bash(command: &str) -> bool {
    let next_characters = command.chars().skip(1);
    let has_escaped_space = command
        .chars()
        .zip(next_characters)
        .any(|(character, next)| character == '\\' && next.is_whitespace());
    let has_control_character = command.chars().any(char::is_control); // a newline is one

    has_escaped_space || has_control_character
}

/// Whether the node and everything in it is on the lists.
fn is_safe(node: Node<'_>, source: &str) -> bool {
    if !SAFE_SYNTAX.contains(&node.kind()) {
        return false;
    }
    if node.kind() == "command" && !is_safe_command(&words(node, source)) {
        return false;
    }

    node.children(&mut node.walk())
        .all(|child| is_safe(child, source))
}

/// The name of the program and its arguments, as they are written in the command.
fn words<'a>(command: Node<'_>, source: &'a str) -> Vec<&'a str> {
    command
        .named_children(&mut command.walk())
        .filter_map(|word| source.get(word.byte_range()))
        .collect()
}

fn is_safe_command(words: &[&str]) -> bool {
    for (name, options) in &SAFE_COMMANDS {
        if let Some(arguments) = words.strip_prefix(*name) {
            return options.allow(arguments);
        }
    }
    false
}

impl Options {
    fn allow(&self, arguments: &[&str]) -> bool {
        match self {
            Self::Any => true,
            Self::Only(safe) => arguments
                .iter()
                .all(|argument| safe.contains(argument) || !may_be_option(argument)),
        }
    }
}

/// Whether the program may get the argument with a `-` at the start. The shell changes what is
/// written: `"-delete"` and `\-delete` become `-delete`, and so does `*` when a file has that name.
fn may_be_option(argument: &str) -> bool {
    let mut characters = argument.chars();
    match characters.next() {
        // The text in quotes stays as it is, so its first character decides. Another quote means
        // empty quotes, as in `""-delete`, and then anything may follow.
        Some('"' | '\'') => matches!(characters.next(), Some('-' | '"' | '\'')),
        // These stay as they are too. Others, such as `*`, `{` or `\`, may turn into a `-`.
        Some(first) => !(first.is_alphanumeric() || "./_~".contains(first)),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_that_only_reads_is_read_only() {
        for command in [
            "ls -la src",
            "ls *.rs",
            "cat a.rs | grep 'fn main' | wc -l",
            "grep -rn --include=\"*.rs\" main src || true",
            "pwd && ls; echo \"done\"",
            "git status --short",
            "git diff --stat src",
            "git log --oneline -n 5",
            "find . -name '*.rs' -not -path \"./target/*\"",
            "sort -rn a | head",
        ] {
            assert!(is_read_only(command), "{command}");
        }
    }

    #[test]
    fn a_program_or_an_option_that_is_not_listed_is_not_read_only() {
        assert_not_read_only(&[
            "rm a",
            "./ls",
            "git",
            "git push",
            "git -c core.fsmonitor=./a status",
            "git log --output=a",
            "find . -delete",
            "sort -o a b",
            "sort -roa b",
            "sort --outp=a b",
            "command rm a",
            "ls; rm a",
            "ls || rm a",
            "ls & rm a",
            "ls\nrm a",
        ]);
    }

    #[test]
    fn an_option_that_the_shell_makes_is_not_read_only() {
        assert_not_read_only(&[
            "find . \"-delete\"",
            "find . '-delete'",
            "find . \\-delete",
            "find . ''-delete",
            "find . {-delete,}",
            "find *",
            "find \"\"*",
            "find . $'-delete'",
            "find . \\\n-delete",
        ]);
    }

    #[test]
    fn syntax_that_can_write_or_run_more_is_not_read_only() {
        assert_not_read_only(&[
            "echo a > b",
            "echo a &> b",
            "> b ls",
            "echo \"$(rm a)\"",
            "echo `rm a`",
            "cat <(rm a)",
            "echo ${x:=1}",
            "LD_PRELOAD=./a.so ls",
            "$X a",
            "(rm a)",
            "! rm a",
            "ls() { rm a; }; ls",
            "if ls; then rm a; fi",
            "cat <<'E'\nE\nrm a",
            "echo 'a",
        ]);
    }

    #[test]
    fn what_bash_splits_in_another_way_is_not_read_only() {
        assert_not_read_only(&[
            "ls\n\\rm a",
            "cat\\\n=a rm b",
            "cat\\\r\nrm a",
            "cat a\rrm a",
            "git diff \\ # && rm a",
            "cat a # b",
            "sort -r$ a",
        ]);
    }

    fn assert_not_read_only(commands: &[&str]) {
        for command in commands {
            assert!(!is_read_only(command), "{command}");
        }
    }
}
