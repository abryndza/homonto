use tree_sitter::{Node, Parser};

/// The syntax a read-only command may be built of. With anything else, such as a redirection, a
/// substitution or a variable, the user is asked.
const SAFE_SYNTAX: [&str; 18] = [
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
    "\n",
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

/// Bash and tree-sitter split these into words and commands in different ways: white space after a
/// backslash, and control characters such as `\r`. So `cat\`, a newline and `=a rm b` run `rm` in
/// bash, while tree-sitter sees only arguments of `cat`.
fn may_differ_in_bash(command: &str) -> bool {
    let is_unusual = |character: char| character.is_control() && !"\t\n".contains(character);
    command.contains(is_unusual)
        || command
            .split('\\')
            .skip(1)
            .any(|after_backslash| after_backslash.starts_with(char::is_whitespace))
}

fn is_safe(node: Node<'_>, source: &str) -> bool {
    SAFE_SYNTAX.contains(&node.kind())
        && (node.kind() != "command" || is_safe_command(&words(node, source)))
        && node
            .children(&mut node.walk())
            .all(|child| is_safe(child, source))
}

fn words<'a>(command: Node<'_>, source: &'a str) -> Vec<&'a str> {
    command
        .named_children(&mut command.walk())
        .filter_map(|word| source.get(word.byte_range()))
        .collect()
}

fn is_safe_command(words: &[&str]) -> bool {
    SAFE_COMMANDS.iter().any(|(name, options)| {
        words
            .strip_prefix(*name)
            .is_some_and(|arguments| match options {
                Options::Any => true,
                Options::Only(safe) => arguments
                    .iter()
                    .all(|argument| safe.contains(argument) || is_never_option(argument)),
            })
    })
}

/// The words are as written in the command, before the shell changes them: `"-delete"` and
/// `\-delete` are options too, and so is `*` when there is a file named `-delete`.
fn is_never_option(argument: &str) -> bool {
    argument.strip_prefix(['"', '\'']).map_or_else(
        || argument.starts_with(|first: char| first.is_alphanumeric() || "./_~".contains(first)),
        |quoted| !quoted.starts_with(['-', '"', '\'']),
    )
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
