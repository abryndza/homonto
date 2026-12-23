---
name: record-tui
description: Record homonto's terminal UI as a GIF or take a screenshot of it for people to look at. Use when a pull request or an issue should show how the app looks or behaves.
---

# Record the TUI

How to run the app next to the fake model service is in `AGENTS.md`, "Seeing the terminal UI".
This is what a picture for people needs on top of that. `SKILL` below is this skill's directory.

## Look

- **Colors, font and frame**: always `--config SKILL/terminal.toml`. It is the look of the
  user's own terminal; the defaults of `tui-test` are not.
- **Size**: `--cols 62 --rows 22`. GitHub shrinks a picture to the width of the description, so
  every extra column makes the text smaller. Add rows when the content needs them, not columns.
- **Sharpness**: `--zoom 1.5` for a GIF and `--zoom 3` for a PNG. Both give 1950 pixels at 62
  columns.
- **Only homonto**: `run` starts the app itself, so the first frame is the app, without a shell
  and its prompt.

## Steps

### 1. Prepare what the app will show

Pick a scenario from `crates/fake-responses-api/scenarios/`, or write one outside the repo when
none fits. Use a message and an answer that a real user could see, and short `wait_ms` steps, so
that the answer streams and "Thinking…" shows.

When the app can't get to the state yet (a tool that is still to come), change a copy of the repo
outside the repo and record that. Step 5 tells the reader about it.

Done when the app, run by hand with `tui-test`, gets to every state you want to show.

### 2. Record

```sh
tui-test --session rec run --config SKILL/terminal.toml --cols 62 --rows 22 \
  --env AZURE_OPENAI_ENDPOINT=http://127.0.0.1:8080 --env AZURE_OPENAI_KEY=fake-key ./target/debug/homonto
tui-test --session rec expect text "Type a message"
tui-test --session rec record start raw.gif --fps 20 --zoom 1.5
sleep 1
tui-test --session rec type "Fix the typo in the README"
sleep 0.6
tui-test --session rec key press Enter
tui-test --session rec expect text "Yes (Enter)"     # wait for a state…
sleep 3                                              # …then give people time to read it
tui-test --session rec key press Enter
tui-test --session rec expect text "Fixed the typo"
sleep 2                                              # the last state, before the GIF starts over
tui-test --session rec record stop
tui-test --session rec screenshot -o shot.png --zoom 3
tui-test --session rec close
```

`sleep` is only for the reader's eyes. To wait for the app, use `expect text`, and stop when it
times out: what you record after that is not what you planned. Start the fake service again before
each take, because a take that ended early leaves it in the middle of the scenario.

Use a GIF for something that moves or changes, a PNG for a single state.

### 3. Draw the pointer, when the mouse matters

`tui-test` sends mouse events, but a recording doesn't show the pointer. The script draws it on
the longest still part of the GIF, moves it to each cell in turn, and stops there for a while:

```sh
uv run SKILL/pointer.py raw.gif question.gif --cols 62 --rows 22 --to 8,16 --to 22,16
```

Cells are column,row from 0, as in `tui-test mouse move`. Leave that part about 1.5 s for each
cell, plus 1 s.

### 4. Look at every state

```sh
uv run SKILL/states.py question.gif states.png
```

It puts the first frame, the last one and each that stays for 0.4 s or more on one picture. Read
it, and the screenshots. Done when you have seen that:

- the first frame shows the app, and the last one the end of the story;
- no text is cut, and nothing private is on the screen (a name, a home directory, a key);
- the pointer is on what it points at.

### 5. Publish

Pictures live on a branch of their own, `pr-assets/<name>`, so that they never get into `main`:

```sh
SKILL/publish.sh <name> "chore: record the permission question (#183)" question.gif shot.png
```

It pushes the files and prints the Markdown for each. A new take needs a new file name
(`question-2.gif`), because a browser may keep the old picture under the old address.

Put the Markdown in the description, under a sentence that says what to look at, and write the alt
text. Say there what is not real: a changed copy of the app, a drawn pointer.

The repo is private, so you can't open the links without a login. Ask the user to check that the
pictures show and that the text is big enough.
