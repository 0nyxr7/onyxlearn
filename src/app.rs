use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::store::Store;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Dashboard,
    Tasks,
    Stats,
    Focus,
    Help,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Neon,
    Ember,
    Ice,
}

impl Theme {
    pub fn next(self) -> Self {
        match self {
            Theme::Neon => Theme::Ember,
            Theme::Ember => Theme::Ice,
            Theme::Ice => Theme::Neon,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Theme::Neon => "neon",
            Theme::Ember => "ember",
            Theme::Ice => "ice",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Idle,
    Running,
    Paused,
}

#[derive(Default)]
pub struct Clock {
    started: Option<Instant>,
    banked: Duration,
    pub live: bool,
    pub task: Option<u32>,
}

impl Clock {
    pub fn elapsed(&self) -> Duration {
        self.banked + self.started.map(|s| s.elapsed()).unwrap_or_default()
    }

    pub fn state(&self) -> RunState {
        if self.started.is_some() {
            RunState::Running
        } else if self.live {
            RunState::Paused
        } else {
            RunState::Idle
        }
    }
}

pub struct App {
    pub store: Store,
    pub clock: Clock,
    pub view: View,
    pub theme: Theme,
    pub selected: usize,
    pub input: String,
    pub typing: bool,
    pub status: String,
    pub should_quit: bool,
    /// Task waiting for a second `x` press before it is deleted.
    pending_delete: Option<u32>,
}

impl App {
    pub fn new(store: Store) -> Self {
        App {
            store,
            clock: Clock::default(),
            view: View::Dashboard,
            theme: Theme::Neon,
            selected: 0,
            input: String::new(),
            typing: false,
            status: "welcome to onyxlearn · press ? for help".into(),
            should_quit: false,
            pending_delete: None,
        }
    }

    fn msg(&mut self, s: impl Into<String>) {
        self.status = s.into();
    }

    pub fn persist(&mut self) {
        if let Err(e) = self.store.save() {
            self.msg(format!("save failed: {e}"));
        }
    }

    /// Called on exit: banks any running session so nothing is lost.
    pub fn shutdown(&mut self) {
        if self.clock.live {
            self.stop_quiet();
        } else {
            self.persist();
        }
    }

    fn pause_silent(&mut self) {
        if let Some(s) = self.clock.started.take() {
            self.clock.banked += s.elapsed();
        }
    }

    fn stop_quiet(&mut self) {
        self.pause_silent();
        let secs = self.clock.banked.as_secs();
        let task = self.clock.task;
        self.store.record(task, secs);
        self.clock = Clock::default();
        self.persist();
    }

    pub fn toggle_run(&mut self) {
        match self.clock.state() {
            RunState::Running => self.pause(),
            RunState::Paused => self.resume(),
            RunState::Idle => {
                self.clock = Clock {
                    started: Some(Instant::now()),
                    banked: Duration::ZERO,
                    live: true,
                    task: None,
                };
                self.msg("stopwatch running");
            }
        }
    }

    pub fn pause(&mut self) {
        if self.clock.started.is_some() {
            self.pause_silent();
            self.msg("paused");
        }
    }

    pub fn resume(&mut self) {
        if self.clock.live && self.clock.started.is_none() {
            self.clock.started = Some(Instant::now());
            self.msg("resumed");
        }
    }

    pub fn start_task(&mut self, id: u32) {
        let title = match self.store.task(id) {
            Some(t) => t.title.clone(),
            None => {
                self.msg(format!("no task #{id}"));
                return;
            }
        };
        if self.clock.live {
            self.stop_quiet();
        }
        self.clock = Clock {
            started: Some(Instant::now()),
            banked: Duration::ZERO,
            live: true,
            task: Some(id),
        };
        self.msg(format!("locked on #{id} · {title}"));
    }

    pub fn stop(&mut self) {
        if !self.clock.live {
            self.msg("nothing running");
            return;
        }
        self.stop_quiet();
        self.msg("session saved ✔");
    }

    fn selected_id(&self) -> Option<u32> {
        self.store.tasks.get(self.selected).map(|t| t.id)
    }

    /// Explicit id from an argument, or the selected task when no argument is given.
    fn target(&self, arg: &str) -> Option<u32> {
        if arg.is_empty() {
            self.selected_id()
        } else {
            arg.parse().ok()
        }
    }

    fn move_sel(&mut self, d: i32) {
        let len = self.store.tasks.len();
        if len == 0 {
            self.selected = 0;
            return;
        }
        let n = (self.selected as i32 + d).clamp(0, len as i32 - 1);
        self.selected = n as usize;
    }

    fn toggle_done_id(&mut self, id: u32) {
        let ok = if let Some(t) = self.store.task_mut(id) {
            t.done = !t.done;
            true
        } else {
            false
        };
        if ok {
            self.persist();
            self.msg(format!("toggled #{id}"));
        } else {
            self.msg(format!("no task #{id}"));
        }
    }

    fn remove_task(&mut self, id: u32) {
        if self.clock.live && self.clock.task == Some(id) {
            self.msg("stop the active session before deleting it");
            return;
        }
        if !self.store.remove_task(id) {
            self.msg(format!("no task #{id}"));
            return;
        }
        self.move_sel(0);
        self.persist();
        self.msg(format!("removed #{id}"));
    }

    /// First `x` arms the delete, second `x` on the same task confirms it.
    fn request_delete(&mut self, id: u32) {
        if self.pending_delete == Some(id) {
            self.pending_delete = None;
            self.remove_task(id);
        } else {
            self.pending_delete = Some(id);
            self.msg(format!("press x again to delete #{id}"));
        }
    }

    fn next_view(&mut self) {
        self.view = match self.view {
            View::Dashboard => View::Tasks,
            View::Tasks => View::Stats,
            _ => View::Dashboard,
        };
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        if self.typing {
            match key.code {
                KeyCode::Esc => {
                    self.typing = false;
                    self.input.clear();
                }
                KeyCode::Enter => {
                    let line = std::mem::take(&mut self.input);
                    self.typing = false;
                    self.run_command(&line);
                }
                KeyCode::Backspace => {
                    self.input.pop();
                }
                KeyCode::Char(c) => self.input.push(c),
                _ => {}
            }
            return;
        }

        // Any key other than a repeat `x` cancels a pending delete.
        if key.code != KeyCode::Char('x') {
            self.pending_delete = None;
        }

        match key.code {
            KeyCode::Char(':') | KeyCode::Char('/') => {
                self.typing = true;
                self.input.clear();
            }
            KeyCode::Char(' ') => self.toggle_run(),
            KeyCode::Char('s') => self.stop(),
            KeyCode::Char('f') => {
                self.view = if self.view == View::Focus {
                    View::Dashboard
                } else {
                    View::Focus
                };
            }
            KeyCode::Char('?') => self.view = View::Help,
            KeyCode::Char('t') => self.theme = self.theme.next(),
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Esc => self.view = View::Dashboard,
            KeyCode::Tab => self.next_view(),
            KeyCode::Char('j') | KeyCode::Down => self.move_sel(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_sel(-1),
            KeyCode::Enter => {
                if let Some(id) = self.selected_id() {
                    self.start_task(id);
                }
            }
            KeyCode::Char('d') if self.view == View::Tasks => {
                if let Some(id) = self.selected_id() {
                    self.toggle_done_id(id);
                }
            }
            KeyCode::Char('x') if self.view == View::Tasks => {
                if let Some(id) = self.selected_id() {
                    self.request_delete(id);
                }
            }
            _ => {}
        }
    }

    pub fn run_command(&mut self, line: &str) {
        let line = line.trim();
        if line.is_empty() {
            return;
        }
        let mut it = line.splitn(2, char::is_whitespace);
        let cmd = it.next().unwrap_or("").to_lowercase();
        let arg = it.next().unwrap_or("").trim().to_string();

        match cmd.as_str() {
            "add" | "a" => {
                if arg.is_empty() {
                    self.msg("usage: add <title>");
                    return;
                }
                let id = self.store.add_task(arg.clone(), "general".into());
                self.persist();
                self.msg(format!("added #{id} · {arg}"));
            }
            "sub" | "subject" => {
                let mut p = arg.splitn(2, char::is_whitespace);
                let id = p.next().and_then(|s| s.parse::<u32>().ok());
                let subj = p.next().unwrap_or("").trim().to_lowercase();
                match id {
                    Some(id) if !subj.is_empty() => {
                        let ok = if let Some(t) = self.store.task_mut(id) {
                            t.subject = subj.clone();
                            true
                        } else {
                            false
                        };
                        if ok {
                            self.persist();
                            self.msg(format!("#{id} → {subj}"));
                        } else {
                            self.msg(format!("no task #{id}"));
                        }
                    }
                    _ => self.msg("usage: sub <id> <subject>"),
                }
            }
            "start" | "go" => match self.target(&arg) {
                Some(id) => self.start_task(id),
                None => self.msg("usage: start <id>"),
            },
            "pause" => self.pause(),
            "resume" => self.resume(),
            "stop" | "end" => self.stop(),
            "done" | "check" => match self.target(&arg) {
                Some(id) => self.toggle_done_id(id),
                None => self.msg("usage: done <id>"),
            },
            "rm" | "del" => match self.target(&arg) {
                Some(id) => self.remove_task(id),
                None => self.msg("usage: rm <id>"),
            },
            "view" | "v" => {
                self.view = match arg.to_lowercase().as_str() {
                    "dash" | "dashboard" => View::Dashboard,
                    "tasks" | "task" => View::Tasks,
                    "stats" => View::Stats,
                    "focus" => View::Focus,
                    "help" => View::Help,
                    _ => {
                        self.msg("views: dash · tasks · stats · focus · help");
                        return;
                    }
                };
            }
            "focus" | "f" => self.view = View::Focus,
            "help" | "?" => self.view = View::Help,
            "theme" => {
                self.theme = self.theme.next();
                let n = self.theme.name();
                self.msg(format!("theme · {n}"));
            }
            "quit" | "q" | "exit" => self.should_quit = true,
            _ => self.msg(format!("unknown: {cmd} · try help")),
        }
    }
}
