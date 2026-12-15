# gh-board

A [GitHub Projects](https://docs.github.com/en/issues/planning-and-tracking-with-projects)
board in the terminal: a column-per-status kanban you can filter, search and
edit, with every change shown immediately and confirmed in the background.

Written in Rust with [ratatui](https://ratatui.rs); it talks to GitHub through
the [`gh`](https://cli.github.com) CLI, so it never handles a token itself.

![gh-board showing the Rust lang team's features project: four status columns of issue cards with numbers, titles, assignees and labels, and a status line along the bottom](screenshot.png)

> **Status: early.** It works day to day (the board, filters, search, a card
> detail view, pickers and editing in `$EDITOR`), but keys and options may
> still change. Only organization-owned projects are supported. Press `F` in
> the app to file feedback.

## Requirements

- [`gh`](https://cli.github.com), logged in with the `project`, `read:org` and
  `repo` scopes:

  ```sh
  gh auth login
  gh auth refresh -s project
  ```

## Install

Prebuilt binaries for Linux (x86_64, aarch64; static musl) and macOS (Intel,
Apple silicon) are attached to each
[release](https://github.com/krisajenkins/gh-board/releases). Unpack one and
put `gh-board` on your `PATH`:

```sh
tar xzf gh-board-v*-aarch64-apple-darwin.tar.gz
cp gh-board-v*-aarch64-apple-darwin/gh-board ~/.local/bin/
```

On macOS, a binary downloaded with a browser is quarantined; clear that with
`xattr -d com.apple.quarantine ~/.local/bin/gh-board`.

Or build from source with a Rust toolchain (1.88 or later):

```sh
cargo install --locked --git https://github.com/krisajenkins/gh-board
```

## Usage

```sh
gh-board --owner my-org --project 1
```

| Option             | Default    | Meaning                                                       |
| ------------------ | ---------- | ------------------------------------------------------------- |
| `--owner`          | required   | The organization that owns the project.                       |
| `--project`        | required   | Project number (`/orgs/<owner>/projects/<number>`).           |
| `--repo`           | (most used) | `owner/name` new issues go into.                             |
| `--status-field`   | `Status`   | The project's single-select field that defines the columns.   |
| `--priority-field` | `Priority` | The org-level single-select issue field the number keys use.  |
| `--hidden`         | `Done`     | A column hidden until `D`. Repeatable; `--hidden ''` for none. |
| `--priority`       | (all)      | Start filtered to this priority, by name (any case).          |

Each column is a status; each card a rounded box with its number and title,
then its priority, `@assignees` and labels. The focused card has a cyan
border. `~` and a blue border mark a change not yet confirmed by GitHub; `!`
and a red border one that failed. Long columns scroll, and columns are at
least 40 cells wide; when they do not all fit the board scrolls sideways. As
in vim, the right of the status line shows where you are: how many columns
are off screen to the left `←` and right `→`, and how many of the focused
column's cards are above `↑` and below `↓`.

| Group         | Key             | Action                                                        |
| ------------- | --------------- | ------------------------------------------------------------- |
| Move and view | `D`             | Show / hide the `--hidden` columns.                           |
|               | `Enter`         | Open the card's detail view.                                  |
|               | `h j k l`       | Move focus (arrows work too). `gg` / `G`: top / bottom.       |
| Filter        | `/`             | Fuzzy search, filtering as you type. `Enter` keeps it, `Esc` undoes. |
|               | `0`             | Show all priorities.                                          |
|               | `1`..`n`        | Show one priority, in field order (Urgent, High, ...).        |
|               | `Esc` `Ctrl-l`  | Clear the search (`Ctrl-l` also redraws).                     |
|               | `n+1`           | Show cards with no priority (`5` with four options).          |
| Change        | `<` / `>`       | Move the card to the previous / next status column.           |
|               | `m` / `u`       | Assign the focused card to me / unassign everyone.            |
|               | `n`             | New issue in the focused column, at the filtered priority.    |
|               | `s` `p` `a`     | Status / priority / assignee picker for the focused card, as in the detail view. |
| Open and copy | `C`             | Show / hide Claude in a floating pane, with context (needs Zellij; see [Claude](#claude)). |
|               | `o`             | Open the card in the browser.                                 |
|               | `y`             | Copy the card's URL to the clipboard.                         |
|               | `Y`             | Copy agent context for the card: Markdown describing the project and the card, telling an agent with `gh` to act on it. Paste it into `claude` and ask, say, "Can you research this?". |
| General       | `!`             | Review failed changes.                                        |
|               | `?`             | Key help.                                                     |
|               | `F`             | Send feedback: files an issue on gh-board's own repository. Type a title, then write an optional description in `$EDITOR` (`:cq` cancels). |
|               | `q` `Ctrl-c`    | Quit. Nothing is saved. If changes are still being sent, asks first. |
|               | `R`             | Reload everything from GitHub.                                |

In the search, new-issue and feedback prompts, `Backspace`, `Ctrl-w` and
`Ctrl-u` edit.

### Search

Search is fuzzy, in the style of fzf. Each card is searched on what it shows:
`#number`, title, `@assignee` for each assignee, each label, and the priority.

- Words are separated by spaces, and a card must match every word.
- A word matches a field when its letters appear in it in order, not
  necessarily together: `rlnts` matches "Release notes".
- Each word must match within one field: `alice blog` can match an assignee
  and a label, but a single word never spans two fields.
- Smart case: an all-lower-case word ignores case; a word with a capital in it
  is case-sensitive.
- A leading `'` matches exactly: `'idc` matches "idc" but not "in dev
  channel".
- A search looks across every priority, ignoring the priority filter, so
  `'115` finds #115 whatever its priority. Clearing the search brings the
  filter back.

### Claude

Run inside [Zellij](https://zellij.dev), `C` opens
[Claude Code](https://claude.com/claude-code) (`claude`, from `PATH`) in a
floating pane over the board, started in gh-board's working directory. It
knows it was opened from gh-board and that `gh` is there for changes.

Each `C` tells it what you're looking at: the project, the priority filter
and search, and the focused card (with the description and comments
when the detail view is open). That arrives with your next prompt, and again
only when it has changed, so move to another card, press `C`, and "this
card" means the new one. A `/clear` in Claude starts over, and the next
prompt carries the context again.

`C` again from the board shows the same pane, or hides it if it is showing.
From inside Claude, Zellij's own toggle-floating-panes keys (`Ctrl p` then
`w` by default) hide it and return you to the board. Exiting Claude closes the
pane, and the next `C` starts a new session. Changes Claude makes show on the
board when you reload (`R`).

Outside Zellij, `C` says so and does nothing.

### The detail view

`Enter` opens the card's fields, description and latest 50 comments (oldest
first). It follows the board live: a change shows at once, marked `~` until
GitHub confirms it or `!` if it failed.

| Group         | Key             | Action                                                        |
| ------------- | --------------- | ------------------------------------------------------------- |
| Scroll        | `j k` `Ctrl-d` `Ctrl-u` | Scroll; `gg` / `G` top / bottom.                      |
| Change        | `<` `>`         | Move to the previous / next status, as on the board.          |
|               | `a`             | Assignee picker, "Assign to me" first; type to filter.        |
|               | `c`             | Write a comment in your editor.                               |
|               | `e`             | Edit the description in your editor.                          |
|               | `l`             | Label picker: the repository's labels; type to filter.        |
|               | `m` / `u`       | Assign me / unassign everyone.                                |
|               | `s` / `p`       | Status / priority picker (priority has a "None").             |
|               | `x`             | Close (Completed / Not planned / Duplicate of…), or reopen a closed issue. |
| Open and copy | `C`             | Show / hide Claude, as on the board; it is told the description and loaded comments too. |
|               | `o`             | Open in the browser.                                          |
|               | `y`             | Copy the URL to the clipboard.                                |
|               | `Y`             | Copy agent context, as on the board, plus the description and loaded comments. |
| General       | `!`             | Review failed changes, as on the board.                       |
|               | `?`             | Key help.                                                     |
|               | `F`             | Send feedback about gh-board itself (as on the board).        |
|               | `q` `Esc`       | Close the detail view.                                        |
|               | `r`             | Reload.                                                       |

Pickers: `j`/`k` or arrows to move, `Enter` to pick, `Esc` to cancel; the
current value is marked `●`, assigned users and the card's labels `✓`.

In the status, priority and close pickers each choice has a letter beside it:
the first free initial of a word in its name (never `j k g q`, which move and
close). Press it, in either case, to pick at once, so two keys set a field,
on the board or in the detail view: `s d` sets the status to Done, `s b`
Blocked, `p h` the priority to High, `p m` Medium, `p n` none, and `x n`
closes as not planned. The letters follow your project's own option names.

In the assignee and label pickers, typing filters fuzzily, as the board's `/`
search does (`jdt` finds `@jdetter`; `me` finds "Assign to me"; `gfi` finds
"good first issue"), so letters type rather than move: use the arrows or
`Ctrl-n` / `Ctrl-p` to move, `Backspace` / `Ctrl-w` / `Ctrl-u` to widen the
filter, `Enter` to add or remove the user or label under the cursor, and `Esc`
to close. Labels belong to a repository, so the label picker offers those of
the card's own repository.

"Duplicate of…" in the close picker opens a second picker listing the
board's other issues (hidden columns included), filtered by typing as the `/`
search is (`#12`, or words from the title); `Enter` closes the issue as a
duplicate of the one under the cursor. The original must be on the board.

The editor is `$VISUAL`, else `$EDITOR`, else `vi`, run on a temporary `.md`
file. Save and quit to send; quit with an error (`:cq` in Vim) to discard. An
empty comment is not posted.

When a change fails, a prompt offers `r` Retry, `a` Abandon (the card goes
back to how GitHub has it), or `Esc` to decide later (`!` brings it back).

## Development

```sh
nix develop      # or direnv
cargo test
cargo clippy --all-targets -- -D warnings
```

See `CLAUDE.md` for the architecture.
