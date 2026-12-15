//! The Claude pane (`C`): `claude` in a Zellij floating pane over the
//! board, kept told what the user is looking at.
//!
//! The first `C` opens the pane; later ones show and focus it again (or
//! hide it, if it is showing but the board has the focus). If Claude exits,
//! its pane closes and the next `C` opens a fresh one.
//!
//! Each `C` writes the board's context to a file. Claude reads it
//! through two hooks passed with `--settings`: `UserPromptSubmit` prints the
//! file into the prompt's context when it differs from what was last sent,
//! and `SessionStart` (start, `/clear`, compaction) forgets what was sent, so
//! the next prompt carries it again.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

/// What Claude is told about its situation, as an appended system prompt.
pub const SYSTEM_PROMPT: &str = "\
You were opened from gh-board, a terminal board for a GitHub project, as a \
floating pane over it. What the user is looking at on the board (the project, \
the filter and search, the focused card) comes with their prompts as context, \
sent again whenever it has changed: the latest is current, and \"this card\" \
means its focused card. The `gh` CLI is logged in with access to the project: \
use it for every change (`gh issue comment`, `gh issue edit`, \
`gh project item-edit`). The board shows changes once the user reloads it \
(`R`).";

/// How a `zellij` command went: its exit code and standard output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub code: Option<i32>,
    pub stdout: String,
}

/// Runs `zellij` with some arguments.
pub trait Zellij {
    fn zellij(&self, args: &[String]) -> io::Result<Answer>;
}

/// The real `zellij`, from `PATH`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cli;

impl Zellij for Cli {
    fn zellij(&self, args: &[String]) -> io::Result<Answer> {
        let out = Command::new("zellij").args(args).output()?;
        Ok(Answer {
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).trim().to_string(),
        })
    }
}

/// What a toggle did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggled {
    Opened,
    Shown,
    Hidden,
}

/// Whether we are running inside Zellij.
pub fn in_zellij() -> bool {
    std::env::var_os("ZELLIJ").is_some()
}

/// The Claude pane, once opened: its Zellij pane id, and the directory the
/// context file lives in.
pub struct ClaudePane<Z> {
    zellij: Z,
    dir: PathBuf,
    pane: Option<String>,
}

impl<Z: Zellij> ClaudePane<Z> {
    /// `dir` is this board's own: it is created on the first toggle and
    /// removed on drop.
    pub fn new(zellij: Z, dir: PathBuf) -> Self {
        ClaudePane {
            zellij,
            dir,
            pane: None,
        }
    }

    /// The pane's id, once opened.
    pub fn pane(&self) -> Option<&str> {
        self.pane.as_deref()
    }

    /// Show the pane, opening it if it is gone, with `context` as what the
    /// user is looking at; or hide it if it is already showing.
    pub fn toggle(&mut self, context: &str, name: &str, cwd: &Path) -> io::Result<Toggled> {
        let alive = match &self.pane {
            Some(id) => {
                let panes = self.call(&["action", "list-panes", "--json"])?;
                pane_alive(&panes.stdout, id)
            }
            None => false,
        };
        if alive {
            let visible = self.call(&["action", "are-floating-panes-visible"])?;
            if visible.stdout == "true" {
                self.call(&["action", "hide-floating-panes"])?;
                return Ok(Toggled::Hidden);
            }
        }
        self.write_context(context)?;
        match (alive, self.pane.clone()) {
            (true, Some(id)) => {
                self.call(&["action", "show-floating-panes"])?;
                self.call(&["action", "focus-pane-id", &id])?;
                Ok(Toggled::Shown)
            }
            _ => {
                let args = run_args(name, cwd, &self.dir);
                let answer = self.checked(&args)?;
                self.pane = Some(answer.stdout);
                Ok(Toggled::Opened)
            }
        }
    }

    fn write_context(&self, context: &str) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        // Write then rename, so the hook never reads half a file.
        let tmp = self.dir.join("context.md.tmp");
        fs::write(&tmp, context)?;
        fs::rename(&tmp, context_path(&self.dir))
    }

    /// Run `zellij`; exit codes 0 and 2 (Zellij's "no change", or "false"
    /// for a question) are answers, anything else is an error.
    fn call(&self, args: &[&str]) -> io::Result<Answer> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let answer = self.zellij.zellij(&args)?;
        match answer.code {
            Some(0 | 2) => Ok(answer),
            _ => Err(failed(&args, &answer)),
        }
    }

    /// Run `zellij`, which must succeed.
    fn checked(&self, args: &[String]) -> io::Result<Answer> {
        let answer = self.zellij.zellij(args)?;
        match answer.code {
            Some(0) if !answer.stdout.is_empty() => Ok(answer),
            _ => Err(failed(args, &answer)),
        }
    }
}

impl<Z> Drop for ClaudePane<Z> {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn failed(args: &[String], answer: &Answer) -> io::Error {
    let code = answer
        .code
        .map_or("a signal".to_string(), |c| format!("exit code {c}"));
    io::Error::other(format!("zellij {} failed ({code})", args.join(" ")))
}

fn context_path(dir: &Path) -> PathBuf {
    dir.join("context.md")
}

/// The `zellij run` arguments that open the pane.
pub fn run_args(name: &str, cwd: &Path, dir: &Path) -> Vec<String> {
    let mut args: Vec<String> = [
        "run",
        "--floating",
        "--close-on-exit",
        "--width",
        "90%",
        "--height",
        "90%",
        "--x",
        "5%",
        "--y",
        "5%",
        "--name",
        name,
        "--cwd",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    args.push(cwd.to_string_lossy().into_owned());
    args.extend(
        [
            "--",
            "claude",
            "--append-system-prompt",
            SYSTEM_PROMPT,
            "--settings",
        ]
        .iter()
        .map(|s| s.to_string()),
    );
    args.push(settings(dir));
    args
}

/// The `--settings` JSON: the two hooks that keep Claude told.
pub fn settings(dir: &Path) -> String {
    let context = quote(&context_path(dir));
    let sent = quote(&dir.join("sent.md"));
    let prompt = format!(
        "if [ -f {context} ] && ! cmp -s {context} {sent}; then \
         cat {context} && cp {context} {sent}; fi; exit 0"
    );
    let start = format!("rm -f {sent}");
    let hook = |command: String| json!([{ "hooks": [{ "type": "command", "command": command }] }]);
    let value: Value = json!({
        "hooks": {
            "UserPromptSubmit": hook(prompt),
            "SessionStart": hook(start),
        }
    });
    value.to_string()
}

/// `path` single-quoted for the shell.
fn quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}

/// Whether `id` (`terminal_<n>`) is a live terminal pane in `zellij action
/// list-panes --json`.
pub fn pane_alive(panes: &str, id: &str) -> bool {
    let Some(n) = id
        .strip_prefix("terminal_")
        .and_then(|n| n.parse::<u64>().ok())
    else {
        return false;
    };
    let Ok(Value::Array(panes)) = serde_json::from_str::<Value>(panes) else {
        return false;
    };
    panes.iter().any(|p| {
        p["id"].as_u64() == Some(n)
            && p["is_plugin"] == Value::Bool(false)
            && p["exited"] != Value::Bool(true)
    })
}
