//! "Agent context" for `Y`: a Markdown brief on the focused card and its
//! project, to paste into a coding agent that has `gh`. Pure.

use crate::model::Filter;
use crate::model::{self, State};
use crate::types::Card;
use crate::ui::detail::{self, state_label};

const PREAMBLE: &str = "\
You are helping manage a GitHub project. The `gh` CLI is installed and logged \
in with access to it. Act on the card below as asked: for example, research it \
and add your notes as a comment (`gh issue comment`), or update its fields \
(`gh issue edit`, `gh project item-edit`). Use `gh` for every change, and keep \
to this card unless asked otherwise.";

/// The agent context for `card`: the preamble, the project, and the card. When
/// the detail view is open on this card, its description and loaded comments
/// too.
pub fn agent_context(state: &State, card: &Card) -> String {
    let mut out = String::new();
    push(&mut out, PREAMBLE.into());
    project(state, &mut out);
    card_section(state, card, &mut out);
    out
}

/// What a Claude pane opened from the board is told the user is looking at:
/// the project, the view (filter, search, whether the detail is open) and the
/// focused card, if any, as `Y` would describe it.
pub fn board_context(state: &State) -> String {
    let mut out = String::new();
    push(
        &mut out,
        "# What the user is looking at in gh-board, now".into(),
    );
    project(state, &mut out);
    view(state, &mut out);
    let board = model::board(state);
    match detail::card(state).or_else(|| board.focused().cloned()) {
        Some(card) => card_section(state, &card, &mut out),
        None => {
            push(&mut out, String::new());
            push(&mut out, "No card is focused.".into());
        }
    }
    out
}

fn push(out: &mut String, s: String) {
    out.push_str(&s);
    out.push('\n');
}

/// The project section.
fn project(state: &State, out: &mut String) {
    let mut line = |s: String| push(out, s);
    let config = &state.config;
    let meta = state.meta.as_ref();
    line(String::new());
    line("## Project".into());
    line(String::new());
    line(format!("- Owner: {}", config.owner));
    match meta {
        Some(m) => line(format!("- Project: {} ({})", config.project, m.title)),
        None => line(format!("- Project: {}", config.project)),
    }
    line(format!(
        "- URL: https://github.com/orgs/{}/projects/{}",
        config.owner, config.project
    ));
    if let Some(m) = meta {
        line(format!("- Project ID: {}", m.project_id));
    }
    if let Some(repo) = new_issue_repo(state) {
        line(format!("- New issues go into: {repo}"));
    }
    if let Some(m) = meta {
        let names: Vec<&str> = m
            .status_field
            .options
            .iter()
            .map(|o| o.name.as_str())
            .collect();
        line(format!(
            "- Columns (the project's \"{}\" field): {}",
            config.status_field,
            names.join(", ")
        ));
        if let Some(pf) = &m.priority_field {
            let names: Vec<&str> = pf.options.iter().map(|o| o.name.as_str()).collect();
            line(format!(
                "- Priorities (the org-level issue field \"{}\", set on the issue): {}",
                config.priority_field,
                names.join(", ")
            ));
        }
    }
}

/// The view section: the filter, the search, hidden statuses, and whether the
/// detail view is open.
fn view(state: &State, out: &mut String) {
    let mut line = |s: String| push(out, s);
    line(String::new());
    line("## The view".into());
    line(String::new());
    let priority = |id: &str| {
        state
            .meta
            .as_ref()
            .and_then(|m| m.priority_field.as_ref())
            .and_then(|pf| pf.option_name(id))
            .unwrap_or(id)
            .to_string()
    };
    let filter = match &state.filter {
        Filter::All => "all priorities".to_string(),
        Filter::NoPriority => "only cards with no priority".into(),
        Filter::Priority(id) => format!("only priority {}", priority(id)),
    };
    if state.search.is_empty() {
        line(format!("- Showing: {filter}"));
        line("- Search: none".into());
    } else {
        line("- Showing: every priority (a search ignores the priority filter)".into());
        line(format!("- Search (fuzzy, per field): {}", state.search));
    }
    let hidden = &state.config.hidden_statuses;
    if !hidden.is_empty() {
        let how = if state.show_hidden {
            "Columns usually hidden, shown now"
        } else {
            "Columns hidden"
        };
        line(format!("- {how}: {}", hidden.join(", ")));
    }
    if state.detail.is_some() {
        line("- The card's detail view is open: its description and comments follow".into());
    }
}

/// The card's section: its fields, and its description and comments when the
/// detail view is open on it.
fn card_section(state: &State, card: &Card, out: &mut String) {
    let mut line = |s: String| push(out, s);
    let meta = state.meta.as_ref();
    line(String::new());
    match card.number {
        Some(n) => line(format!("## Card: #{n} {}", card.title)),
        None => line(format!("## Card: {}", card.title)),
    }
    line(String::new());
    if card.issue_id.is_none() && !card.temp {
        line("- A draft: it has no issue yet".into());
    }
    if card.temp {
        line("- Still being created".into());
    }
    if let Some(url) = &card.url {
        line(format!("- URL: {url}"));
    }
    if let Some(repo) = &card.repo {
        line(format!("- Repo: {repo}"));
    }
    if !card.temp {
        line(format!("- Project item ID: {}", card.item_id));
    }
    if card.state.is_some() {
        line(format!("- State: {}", state_label(card)));
    }
    if let Some(m) = meta {
        let status = card
            .status_id
            .as_deref()
            .and_then(|id| m.status_field.option_name(id))
            .unwrap_or("No Status");
        line(format!("- Status: {status}"));
        if let Some(pf) = &m.priority_field {
            let priority = card
                .priority_id
                .as_deref()
                .and_then(|id| pf.option_name(id))
                .unwrap_or("none");
            line(format!("- Priority: {priority}"));
        }
    }
    let who: Vec<String> = card
        .assignees
        .iter()
        .map(|u| format!("@{}", u.login))
        .collect();
    line(format!("- Assignees: {}", or_none(&who.join(" "))));
    let labels: Vec<&str> = card.labels.iter().map(|l| l.name.as_str()).collect();
    line(format!("- Labels: {}", or_none(&labels.join(", "))));

    let detail = state.detail.as_ref().filter(|d| d.item_id == card.item_id);
    let Some(detail) = detail else {
        return;
    };
    if let Some((body, _)) = model::description(Some(detail), &state.ops, &card.item_id) {
        let body = body.replace('\r', "");
        line(String::new());
        line("### Description".into());
        line(String::new());
        line(match body.trim() {
            "" => "(no description)".into(),
            b => b.into(),
        });
    }
    if let Some(data) = &detail.data {
        let shown = data.comments.len();
        let total = (data.total as usize).max(shown);
        line(String::new());
        if total > shown {
            line(format!(
                "### Comments (the latest {shown} of {total}, oldest first)"
            ));
        } else {
            line(format!("### Comments ({total})"));
        }
        for c in &data.comments {
            let date: String = c.created_at.chars().take(10).collect();
            line(String::new());
            line(format!("**@{}** ({date}):", c.author));
            line(String::new());
            line(c.body.replace('\r', "").trim_end().into());
        }
    }
}

fn or_none(s: &str) -> &str {
    if s.is_empty() { "none" } else { s }
}

/// The name of the repository new issues go into, if there is one.
fn new_issue_repo(state: &State) -> Option<String> {
    let id = model::target_repo(state).ok()?;
    state
        .base
        .cards
        .values()
        .find(|c| c.repo_id.as_deref() == Some(id.as_str()))
        .and_then(|c| c.repo.clone())
}

/// The notice's name for what `Y` copied.
pub fn what(card: &Card) -> String {
    format!("Agent context for {}", card.label())
}
