use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Task {
    pub id: u32,
    pub title: String,
    pub subject: String,
    pub done: bool,
    pub spent_secs: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Session {
    pub task_id: Option<u32>,
    pub subject: String,
    pub date: String, // YYYY-MM-DD (local)
    pub secs: u64,
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct Store {
    pub next_id: u32,
    pub tasks: Vec<Task>,
    pub sessions: Vec<Session>,
}

impl Store {
    pub fn path() -> PathBuf {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("onyxlearn").join("store.json")
    }

    pub fn load() -> Self {
        fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str::<Store>(&s).ok())
            .map(|mut s| {
                if s.next_id == 0 {
                    s.next_id = 1;
                }
                s
            })
            .unwrap_or_else(|| Store {
                next_id: 1,
                ..Default::default()
            })
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        fs::write(path, json)
    }

    pub fn add_task(&mut self, title: String, subject: String) -> u32 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        self.tasks.push(Task {
            id,
            title,
            subject,
            done: false,
            spent_secs: 0,
        });
        id
    }

    pub fn task(&self, id: u32) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    pub fn task_mut(&mut self, id: u32) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }

    /// Record a finished stopwatch run against an optional task.
    pub fn record(&mut self, task_id: Option<u32>, secs: u64) {
        if secs == 0 {
            return;
        }
        let subject = task_id
            .and_then(|id| self.task(id))
            .map(|t| t.subject.clone())
            .unwrap_or_else(|| "general".to_string());
        if let Some(id) = task_id {
            if let Some(t) = self.task_mut(id) {
                t.spent_secs += secs;
            }
        }
        let date = chrono::Local::now().format("%Y-%m-%d").to_string();
        self.sessions.push(Session {
            task_id,
            subject,
            date,
            secs,
        });
    }
}
