use std::collections::BTreeMap;

use chrono::{Days, Local, NaiveDate};
use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Paragraph},
    Frame,
};

use crate::app::{App, RunState, Theme, View};
use crate::store::Store;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub primary: Color,
    pub secondary: Color,
    pub accent: Color,
    pub ok: Color,
    pub warn: Color,
    pub text: Color,
    pub dim: Color,
}

pub fn palette(t: Theme) -> Palette {
    match t {
        Theme::Neon => Palette {
            bg: Color::Rgb(6, 8, 18),
            primary: Color::Rgb(0, 240, 255),
            secondary: Color::Rgb(255, 43, 214),
            accent: Color::Rgb(182, 255, 59),
            ok: Color::Rgb(57, 255, 160),
            warn: Color::Rgb(255, 200, 60),
            text: Color::Rgb(230, 247, 255),
            dim: Color::Rgb(74, 107, 138),
        },
        Theme::Ember => Palette {
            bg: Color::Rgb(14, 6, 4),
            primary: Color::Rgb(255, 106, 43),
            secondary: Color::Rgb(255, 197, 61),
            accent: Color::Rgb(255, 60, 80),
            ok: Color::Rgb(180, 255, 90),
            warn: Color::Rgb(255, 150, 40),
            text: Color::Rgb(255, 233, 214),
            dim: Color::Rgb(120, 80, 64),
        },
        Theme::Ice => Palette {
            bg: Color::Rgb(5, 8, 16),
            primary: Color::Rgb(157, 123, 255),
            secondary: Color::Rgb(61, 255, 200),
            accent: Color::Rgb(120, 200, 255),
            ok: Color::Rgb(61, 255, 200),
            warn: Color::Rgb(255, 220, 120),
            text: Color::Rgb(225, 235, 255),
            dim: Color::Rgb(80, 90, 130),
        },
    }
}

fn fg(c: Color) -> Style {
    Style::default().fg(c)
}

fn bold(c: Color) -> Style {
    Style::default().fg(c).add_modifier(Modifier::BOLD)
}

fn panel(title: &str, color: Color) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(color))
        .title(Line::from(Span::styled(format!(" {title} "), bold(color))))
}

pub fn fmt_hms(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
}

pub fn fmt_human(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m")
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        let t: String = s.chars().take(n.saturating_sub(1)).collect();
        format!("{t}…")
    } else {
        s.to_string()
    }
}

fn today_secs(store: &Store) -> u64 {
    let today = Local::now().format("%Y-%m-%d").to_string();
    store
        .sessions
        .iter()
        .filter(|s| s.date == today)
        .map(|s| s.secs)
        .sum()
}

fn total_secs(store: &Store) -> u64 {
    store.sessions.iter().map(|s| s.secs).sum()
}

/// 5-row block font for the stopwatch digits.
fn glyph(c: char) -> [&'static str; 5] {
    match c {
        '0' => ["█████", "█   █", "█   █", "█   █", "█████"],
        '1' => ["  █  ", " ██  ", "  █  ", "  █  ", " ███ "],
        '2' => ["█████", "    █", "█████", "█    ", "█████"],
        '3' => ["█████", "    █", " ████", "    █", "█████"],
        '4' => ["█   █", "█   █", "█████", "    █", "    █"],
        '5' => ["█████", "█    ", "█████", "    █", "█████"],
        '6' => ["█████", "█    ", "█████", "█   █", "█████"],
        '7' => ["█████", "    █", "   █ ", "  █  ", "  █  "],
        '8' => ["█████", "█   █", "█████", "█   █", "█████"],
        '9' => ["█████", "█   █", "█████", "    █", "█████"],
        ':' => ["     ", "  █  ", "     ", "  █  ", "     "],
        _ => ["     "; 5],
    }
}

fn big(text: &str, color: Color) -> Vec<Line<'static>> {
    (0..5)
        .map(|row| {
            let s: String = text
                .chars()
                .map(|c| glyph(c)[row])
                .collect::<Vec<&str>>()
                .join(" ");
            Line::from(Span::styled(s, bold(color)))
        })
        .collect()
}

fn state_label(s: RunState, p: &Palette) -> (&'static str, Color) {
    match s {
        RunState::Running => ("● RUNNING", p.ok),
        RunState::Paused => ("❚❚ PAUSED", p.warn),
        RunState::Idle => ("○ IDLE", p.dim),
    }
}

pub fn draw(f: &mut Frame, app: &App) {
    let p = palette(app.theme);
    let area = f.area();
    f.render_widget(Block::default().style(Style::default().bg(p.bg)), area);

    if app.view == View::Focus {
        focus(f, area, app, &p);
        return;
    }

    let rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(3),
    ])
    .split(area);

    header(f, rows[0], app, &p);
    match app.view {
        View::Dashboard => dashboard(f, rows[1], app, &p),
        View::Tasks => task_list(f, rows[1], app, &p, " ALL TASKS ", false),
        View::Stats => stats(f, rows[1], app, &p),
        View::Help => help(f, rows[1], &p),
        View::Focus => {}
    }
    footer(f, rows[2], app, &p);
}

fn header(f: &mut Frame, area: Rect, app: &App, p: &Palette) {
    let mut spans = vec![
        Span::styled(" ◢◤ ONYXLEARN ", bold(p.primary)),
        Span::styled("// ", fg(p.dim)),
    ];
    for (name, v) in [
        ("DASH", View::Dashboard),
        ("TASKS", View::Tasks),
        ("STATS", View::Stats),
        ("HELP", View::Help),
    ] {
        let style = if app.view == v {
            Style::default()
                .fg(p.bg)
                .bg(p.secondary)
                .add_modifier(Modifier::BOLD)
        } else {
            fg(p.dim)
        };
        spans.push(Span::styled(format!(" {name} "), style));
        spans.push(Span::raw(" "));
    }
    spans.push(Span::styled(
        format!(" ◈ theme:{} ", app.theme.name()),
        fg(p.accent),
    ));
    f.render_widget(
        Paragraph::new(Line::from(spans)).block(panel("SYSTEM", p.primary)),
        area,
    );
}

fn footer(f: &mut Frame, area: Rect, app: &App, p: &Palette) {
    let body = if app.typing {
        Line::from(vec![
            Span::styled(" ❯ ", bold(p.primary)),
            Span::styled(app.input.clone(), fg(p.text)),
            Span::styled("█", fg(p.primary)),
        ])
    } else {
        Line::from(Span::styled(format!(" ◈ {}", app.status), fg(p.accent)))
    };
    let hints = Line::from(Span::styled(
        " :cmd · space run · s stop · tab view · f focus · ? help · q quit ",
        fg(p.dim),
    ));
    let block = panel(" CONSOLE ", p.secondary).title_bottom(hints);
    f.render_widget(Paragraph::new(body).block(block), area);
}

fn dashboard(f: &mut Frame, area: Rect, app: &App, p: &Palette) {
    let cols = Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);
    let left = Layout::vertical([Constraint::Length(9), Constraint::Min(0)]).split(cols[0]);
    clock_panel(f, left[0], app, p);
    summary(f, left[1], app, p);
    task_list(f, cols[1], app, p, " TASKS ", true);
}

fn clock_panel(f: &mut Frame, area: Rect, app: &App, p: &Palette) {
    let (label, col) = state_label(app.clock.state(), p);
    let mut lines = big(&fmt_hms(app.clock.elapsed().as_secs()), p.primary);
    lines.push(Line::from(Span::styled(label, bold(col))));
    let para = Paragraph::new(lines)
        .alignment(Alignment::Center)
        .block(panel(" STOPWATCH ", p.primary));
    f.render_widget(para, area);
}

fn kv(k: &str, v: String, c: Color, p: &Palette) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!(" {k} ▸ "), fg(p.dim)),
        Span::styled(v, bold(c)),
    ])
}

fn summary(f: &mut Frame, area: Rect, app: &App, p: &Palette) {
    let active = app.clock.task.and_then(|id| app.store.task(id));
    let (title, subj): (String, String) = match active {
        Some(t) => (t.title.clone(), t.subject.clone()),
        None => ("free focus".to_string(), "—".to_string()),
    };
    let done = app.store.tasks.iter().filter(|t| t.done).count();
    let lines = vec![
        kv("ACTIVE", title, p.text, p),
        kv("SUBJECT", subj, p.secondary, p),
        kv("TODAY", fmt_human(today_secs(&app.store)), p.ok, p),
        kv("ALL-TIME", fmt_human(total_secs(&app.store)), p.accent, p),
        kv("DONE", format!("{done}/{}", app.store.tasks.len()), p.warn, p),
    ];
    f.render_widget(
        Paragraph::new(lines).block(panel(" SESSION ", p.secondary)),
        area,
    );
}

fn task_list(f: &mut Frame, area: Rect, app: &App, p: &Palette, title: &str, compact: bool) {
    let mut lines: Vec<Line> = Vec::new();
    if app.store.tasks.is_empty() {
        lines.push(Line::from(Span::styled(
            "  no tasks yet · press : then type  add <title>",
            fg(p.dim),
        )));
    }
    let width = if compact { 22 } else { 34 };
    for (i, t) in app.store.tasks.iter().enumerate() {
        let live = app.clock.live && app.clock.task == Some(t.id);
        let mark = if t.done {
            "✔"
        } else if live {
            "◉"
        } else {
            "○"
        };
        let style = if i == app.selected {
            Style::default()
                .fg(p.bg)
                .bg(p.primary)
                .add_modifier(Modifier::BOLD)
        } else if t.done {
            fg(p.dim)
        } else if live {
            bold(p.ok)
        } else {
            fg(p.text)
        };
        let mut text = format!(
            " {mark} #{:<3} {:<w$}",
            t.id,
            truncate(&t.title, width),
            w = width
        );
        if !compact {
            text.push_str(&format!(" {:<10}", truncate(&t.subject, 10)));
        }
        text.push_str(&format!(" {}", fmt_human(t.spent_secs)));
        lines.push(Line::from(Span::styled(text, style)));
    }
    f.render_widget(Paragraph::new(lines).block(panel(title, p.primary)), area);
}

fn stats(f: &mut Frame, area: Rect, app: &App, p: &Palette) {
    let mut by_subj: BTreeMap<String, u64> = BTreeMap::new();
    for s in &app.store.sessions {
        *by_subj.entry(s.subject.clone()).or_insert(0) += s.secs;
    }
    let max = by_subj.values().copied().max().unwrap_or(0).max(1);
    let total = total_secs(&app.store);
    let done = app.store.tasks.iter().filter(|t| t.done).count();

    let mut lines = vec![
        Line::from(vec![
            Span::styled(" TOTAL ", fg(p.dim)),
            Span::styled(fmt_human(total), bold(p.ok)),
            Span::styled("   SESSIONS ", fg(p.dim)),
            Span::styled(app.store.sessions.len().to_string(), bold(p.accent)),
            Span::styled("   DONE ", fg(p.dim)),
            Span::styled(format!("{done}/{}", app.store.tasks.len()), bold(p.warn)),
        ]),
        Line::raw(""),
        Line::from(Span::styled(" ▸ BY SUBJECT", bold(p.secondary))),
    ];
    if by_subj.is_empty() {
        lines.push(Line::from(Span::styled(
            "   no sessions yet · hit space or :start <id>",
            fg(p.dim),
        )));
    }
    for (name, secs) in &by_subj {
        let w = ((*secs as f64 / max as f64) * 30.0).round() as usize;
        lines.push(Line::from(vec![
            Span::styled(format!("   {:<12}", truncate(name, 12)), fg(p.text)),
            Span::styled("█".repeat(w), fg(p.primary)),
            Span::styled(format!(" {}", fmt_human(*secs)), fg(p.dim)),
        ]));
    }

    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(" ▸ LAST 7 DAYS", bold(p.secondary))));
    let now = Local::now().date_naive();
    let days: Vec<(String, u64)> = (0..7u64)
        .rev()
        .map(|i| {
            let d: NaiveDate = now.checked_sub_days(Days::new(i)).unwrap_or(now);
            let key = d.format("%Y-%m-%d").to_string();
            let secs: u64 = app
                .store
                .sessions
                .iter()
                .filter(|s| s.date == key)
                .map(|s| s.secs)
                .sum();
            (d.format("%a %d").to_string(), secs)
        })
        .collect();
    let dmax = days.iter().map(|(_, s)| *s).max().unwrap_or(0).max(1);
    for (label, secs) in days {
        let w = ((secs as f64 / dmax as f64) * 30.0).round() as usize;
        lines.push(Line::from(vec![
            Span::styled(format!("   {label:<7}"), fg(p.text)),
            Span::styled("▓".repeat(w), fg(p.secondary)),
            Span::styled(format!(" {}", fmt_human(secs)), fg(p.dim)),
        ]));
    }

    f.render_widget(Paragraph::new(lines).block(panel(" STATS ", p.accent)), area);
}

const KEYS: &[(&str, &str)] = &[
    (":  or  /", "command bar"),
    ("space", "start / pause / resume"),
    ("s", "stop & save session"),
    ("f", "focus mode (full screen)"),
    ("tab", "cycle views"),
    ("j / k", "move selection"),
    ("enter", "lock stopwatch to selected task"),
    ("d / x", "toggle done / delete (tasks view)"),
    ("t", "cycle theme"),
    ("esc", "back to dashboard"),
    ("q", "quit"),
];

const CMDS: &[(&str, &str)] = &[
    ("add <title>", "create a task"),
    ("sub <id> <subject>", "set subject, e.g. physics"),
    ("start [id]", "lock stopwatch to a task"),
    ("pause | resume | stop", "control the clock"),
    ("done [id] | rm [id]", "mark done / delete a task"),
    ("view dash|tasks|stats|focus|help", "switch screen"),
    ("focus | help | theme | quit", "shortcuts"),
];

fn kl(k: &str, v: &str, p: &Palette) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {k:<34}"), bold(p.primary)),
        Span::styled(v.to_string(), fg(p.text)),
    ])
}

fn help(f: &mut Frame, area: Rect, p: &Palette) {
    let cols = Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(area);

    let mut keys = vec![Line::from(Span::styled(" ▸ KEYBINDS", bold(p.secondary)))];
    keys.extend(KEYS.iter().map(|(k, v)| kl(k, v, p)));
    f.render_widget(
        Paragraph::new(keys).block(panel(" KEYS ", p.primary)),
        cols[0],
    );

    let mut cmds = vec![Line::from(Span::styled(" ▸ COMMANDS", bold(p.secondary)))];
    cmds.extend(CMDS.iter().map(|(k, v)| kl(k, v, p)));
    f.render_widget(
        Paragraph::new(cmds).block(panel(" COMMANDS ", p.accent)),
        cols[1],
    );
}

fn focus(f: &mut Frame, area: Rect, app: &App, p: &Palette) {
    let rows = Layout::vertical([
        Constraint::Length(1), // top bar
        Constraint::Length(2), // spacer
        Constraint::Length(4), // heading block
        Constraint::Length(1), // spacer
        Constraint::Length(5), // big clock
        Constraint::Length(1), // state
        Constraint::Min(0),    // status message
        Constraint::Length(1), // command / hints
    ])
    .split(area);

    let (title, subject) = match app.clock.task.and_then(|id| app.store.task(id)) {
        Some(t) => (t.title.to_uppercase(), format!("SUBJECT · {}", t.subject.to_uppercase())),
        None => (
            "FREE FOCUS SESSION".to_string(),
            "NO TASK LOCKED · :start <id>".to_string(),
        ),
    };
    let rule = "━".repeat(title.chars().count().clamp(20, 60) + 8);

    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "◢◤  ONYXLEARN // FOCUS MODE  ◥◣",
            bold(p.primary),
        )))
        .alignment(Alignment::Center),
        rows[0],
    );

    let heading = vec![
        Line::from(Span::styled(rule.clone(), fg(p.secondary))),
        Line::from(Span::styled(title, bold(p.text))),
        Line::from(Span::styled(subject, fg(p.dim))),
        Line::from(Span::styled(rule, fg(p.secondary))),
    ];
    f.render_widget(
        Paragraph::new(heading).alignment(Alignment::Center),
        rows[2],
    );

    f.render_widget(
        Paragraph::new(big(&fmt_hms(app.clock.elapsed().as_secs()), p.primary))
            .alignment(Alignment::Center),
        rows[4],
    );

    let (label, col) = state_label(app.clock.state(), p);
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(label, bold(col))))
            .alignment(Alignment::Center),
        rows[5],
    );

    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("◈ {}", app.status),
            fg(p.accent),
        )))
        .alignment(Alignment::Center),
        rows[6],
    );

    let bottom = if app.typing {
        Line::from(vec![
            Span::styled(" ❯ ", bold(p.primary)),
            Span::styled(app.input.clone(), fg(p.text)),
            Span::styled("█", fg(p.primary)),
        ])
    } else {
        Line::from(Span::styled(
            "space pause/resume · s stop · : command · esc back · q quit",
            fg(p.dim),
        ))
    };
    f.render_widget(
        Paragraph::new(bottom).alignment(Alignment::Center),
        rows[7],
    );
}
