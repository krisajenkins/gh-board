//! The Claude pane: `ClaudePane` against a scripted Zellij, and its hooks
//! run for real through `sh`.

use std::cell::{Cell, RefCell};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use gh_board::shell::claude::{
    Answer, ClaudePane, SYSTEM_PROMPT, Toggled, Zellij, pane_alive, run_args, settings,
};
use serde_json::Value;

/// A fresh directory of this test's own (not yet created).
fn scratch() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::SeqCst);
    std::env::temp_dir().join(format!("gh-board-test-claude-{}-{n}", std::process::id()))
}

/// A Zellij that answers from its fields and records every call.
#[derive(Default)]
struct Fake {
    calls: RefCell<Vec<String>>,
    /// The terminal ids `list-panes` reports as live.
    live: RefCell<Vec<u64>>,
    visible: Cell<bool>,
    /// What `run` answers: the new pane's id, or `None` to fail.
    next: Cell<Option<u64>>,
}

impl Zellij for &Fake {
    fn zellij(&self, args: &[String]) -> io::Result<Answer> {
        let ok = |stdout: &str| Answer {
            code: Some(0),
            stdout: stdout.into(),
        };
        let first = args.first().map(String::as_str);
        let call = match first {
            Some("run") => "run".to_string(),
            _ => args.join(" "),
        };
        self.calls.borrow_mut().push(call.clone());
        Ok(match call.as_str() {
            "run" => match self.next.get() {
                Some(n) => {
                    self.live.borrow_mut().push(n);
                    ok(&format!("terminal_{n}"))
                }
                None => Answer {
                    code: Some(1),
                    stdout: String::new(),
                },
            },
            "action list-panes --json" => {
                let panes: Vec<Value> = self
                    .live
                    .borrow()
                    .iter()
                    .map(|n| serde_json::json!({"id": n, "is_plugin": false, "exited": false}))
                    .collect();
                ok(&Value::Array(panes).to_string())
            }
            "action are-floating-panes-visible" => match self.visible.get() {
                true => ok("true"),
                false => Answer {
                    code: Some(2),
                    stdout: "false".into(),
                },
            },
            "action hide-floating-panes" => {
                self.visible.set(false);
                ok("")
            }
            "action show-floating-panes" => {
                self.visible.set(true);
                ok("")
            }
            _ => ok(""),
        })
    }
}

fn fake(next: u64) -> Fake {
    let f = Fake::default();
    f.next.set(Some(next));
    f
}

fn toggle(pane: &mut ClaudePane<&Fake>, context: &str) -> io::Result<Toggled> {
    pane.toggle(context, "Claude · Plans", Path::new("/work"))
}

fn context_in(dir: &Path) -> String {
    fs::read_to_string(dir.join("context.md")).unwrap()
}

#[test]
fn the_first_toggle_opens_the_pane_with_the_context() {
    let zellij = fake(7);
    let dir = scratch();
    let mut pane = ClaudePane::new(&zellij, dir.clone());
    assert_eq!(toggle(&mut pane, "card 1").unwrap(), Toggled::Opened);
    assert_eq!(pane.pane(), Some("terminal_7"));
    assert_eq!(*zellij.calls.borrow(), vec!["run"]);
    assert_eq!(context_in(&dir), "card 1");
}

#[test]
fn toggling_a_hidden_pane_shows_and_focuses_it_with_new_context() {
    let zellij = fake(7);
    let dir = scratch();
    let mut pane = ClaudePane::new(&zellij, dir.clone());
    toggle(&mut pane, "card 1").unwrap();
    zellij.calls.borrow_mut().clear();
    assert_eq!(toggle(&mut pane, "card 2").unwrap(), Toggled::Shown);
    assert_eq!(
        *zellij.calls.borrow(),
        vec![
            "action list-panes --json",
            "action are-floating-panes-visible",
            "action show-floating-panes",
            "action focus-pane-id terminal_7",
        ]
    );
    assert_eq!(context_in(&dir), "card 2");
}

#[test]
fn toggling_a_showing_pane_hides_it() {
    let zellij = fake(7);
    let dir = scratch();
    let mut pane = ClaudePane::new(&zellij, dir.clone());
    toggle(&mut pane, "card 1").unwrap();
    zellij.visible.set(true);
    assert_eq!(toggle(&mut pane, "card 2").unwrap(), Toggled::Hidden);
    assert!(!zellij.visible.get());
    assert_eq!(context_in(&dir), "card 1");
}

#[test]
fn a_pane_that_has_closed_is_opened_afresh() {
    let zellij = fake(7);
    let mut pane = ClaudePane::new(&zellij, scratch());
    toggle(&mut pane, "card 1").unwrap();
    zellij.live.borrow_mut().clear();
    zellij.next.set(Some(9));
    assert_eq!(toggle(&mut pane, "card 1").unwrap(), Toggled::Opened);
    assert_eq!(pane.pane(), Some("terminal_9"));
}

#[test]
fn a_failed_run_is_an_error_and_opens_nothing() {
    let zellij = Fake::default();
    let mut pane = ClaudePane::new(&zellij, scratch());
    let err = toggle(&mut pane, "card 1").unwrap_err();
    assert!(err.to_string().starts_with("zellij run "), "{err}");
    assert_eq!(pane.pane(), None);
}

#[test]
fn dropping_the_pane_removes_its_directory() {
    let zellij = fake(7);
    let dir = scratch();
    let mut pane = ClaudePane::new(&zellij, dir.clone());
    toggle(&mut pane, "card 1").unwrap();
    assert!(dir.exists());
    drop(pane);
    assert!(!dir.exists());
}

#[test]
fn run_args_open_a_floating_claude_with_the_hooks() {
    let dir = Path::new("/tmp/gh-board-1");
    let args = run_args("Claude · Plans", Path::new("/work"), dir);
    let at = |flag: &str| {
        let i = args.iter().position(|a| a == flag).unwrap();
        args[i + 1].as_str()
    };
    assert_eq!(args[0], "run");
    assert!(args.contains(&"--floating".to_string()));
    assert!(args.contains(&"--close-on-exit".to_string()));
    assert_eq!(at("--name"), "Claude · Plans");
    assert_eq!(at("--cwd"), "/work");
    assert_eq!(at("--"), "claude");
    assert_eq!(at("--append-system-prompt"), SYSTEM_PROMPT);
    assert_eq!(at("--settings"), settings(dir));
}

#[test]
fn pane_alive_wants_a_live_terminal_with_that_id() {
    let panes = r#"[
        {"id": 3, "is_plugin": true, "exited": false},
        {"id": 4, "is_plugin": false, "exited": true},
        {"id": 5, "is_plugin": false, "exited": false}
    ]"#;
    assert!(pane_alive(panes, "terminal_5"));
    assert!(!pane_alive(panes, "terminal_3"));
    assert!(!pane_alive(panes, "terminal_4"));
    assert!(!pane_alive(panes, "terminal_6"));
    assert!(!pane_alive(panes, "plugin_3"));
    assert!(!pane_alive("not json", "terminal_5"));
}

/// Run one of the settings' hook commands through `sh`, as Claude would;
/// its standard output.
fn hook(dir: &Path, event: &str) -> String {
    let settings: Value = serde_json::from_str(&settings(dir)).unwrap();
    let command = settings["hooks"][event][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert_eq!(settings["hooks"][event][0]["hooks"][0]["type"], "command");
    let out = Command::new("sh").arg("-c").arg(command).output().unwrap();
    assert!(out.status.success(), "{event}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_hooks_send_the_context_once_per_change_and_again_after_a_new_session() {
    let zellij = fake(7);
    // A quote in the path must survive the shell.
    let dir = scratch().join("it's here");
    let mut pane = ClaudePane::new(&zellij, dir.clone());

    // Before any context: nothing, and no error.
    assert_eq!(hook(&dir, "UserPromptSubmit"), "");

    toggle(&mut pane, "card 1\n").unwrap();
    assert_eq!(hook(&dir, "SessionStart"), "");
    assert_eq!(hook(&dir, "UserPromptSubmit"), "card 1\n");
    assert_eq!(hook(&dir, "UserPromptSubmit"), "");

    toggle(&mut pane, "card 2\n").unwrap();
    assert_eq!(hook(&dir, "UserPromptSubmit"), "card 2\n");
    assert_eq!(hook(&dir, "UserPromptSubmit"), "");

    // `/clear` (or a new session) starts over.
    assert_eq!(hook(&dir, "SessionStart"), "");
    assert_eq!(hook(&dir, "UserPromptSubmit"), "card 2\n");
    drop(pane);
    let _ = fs::remove_dir_all(dir.parent().unwrap());
}
