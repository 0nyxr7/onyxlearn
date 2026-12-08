use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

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

    /// Loads the store. A missing file means a fresh store. A file that exists
    /// but cannot be parsed is an error, so it is never silently overwritten.
    pub fn load() -> io::Result<Self> {
        match fs::read_to_string(Self::path()) {
            Ok(s) => Self::parse(&s).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{} is corrupt ({e}). Move it aside and retry.", Self::path().display()),
                )
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::fresh()),
            Err(e) => Err(e),
        }
    }

    fn parse(s: &str) -> Result<Self, serde_json::Error> {
        let mut store: Store = serde_json::from_str(s)?;
        if store.next_id == 0 {
            store.next_id = 1;
        }
        Ok(store)
    }

    fn fresh() -> Self {
        Store {
            next_id: 1,
            ..Default::default()
        }
    }

    /// Writes to a temporary file first, then renames it over the real one,
    /// so a crash mid-write cannot leave a half-written store behind.
    pub fn save(&self) -> io::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(tmp, path)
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

    /// Removes a task and unlinks its past sessions (they keep their time and subject).
    pub fn remove_task(&mut self, id: u32) -> bool {
        let before = self.tasks.len();
        self.tasks.retain(|t| t.id != id);
        if self.tasks.len() == before {
            return false;
        }
        for s in self.sessions.iter_mut().filter(|s| s.task_id == Some(id)) {
            s.task_id = None;
        }
        true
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_task_assigns_increasing_ids() {
        let mut s = Store::fresh();
        assert_eq!(s.add_task("a".into(), "general".into()), 1);
        assert_eq!(s.add_task("b".into(), "general".into()), 2);
        assert_eq!(s.tasks.len(), 2);
    }

    #[test]
    fn record_adds_time_to_task_and_session() {
        let mut s = Store::fresh();
        let id = s.add_task("read ch 3".into(), "physics".into());
        s.record(Some(id), 120);
        assert_eq!(s.task(id).unwrap().spent_secs, 120);
        assert_eq!(s.sessions.len(), 1);
        assert_eq!(s.sessions[0].subject, "physics");
    }

    #[test]
    fn record_ignores_zero_seconds() {
        let mut s = Store::fresh();
        s.record(None, 0);
        assert!(s.sessions.is_empty());
    }

    #[test]
    fn remove_task_keeps_sessions_unlinked() {
        let mut s = Store::fresh();
        let id = s.add_task("x".into(), "general".into());
        s.record(Some(id), 60);
        assert!(s.remove_task(id));
        assert!(s.tasks.is_empty());
        assert_eq!(s.sessions.len(), 1);
        assert_eq!(s.sessions[0].task_id, None);
        assert_eq!(s.sessions[0].secs, 60);
    }

    #[test]
    fn corrupt_json_is_an_error_not_an_empty_store() {
        assert!(Store::parse("{ not json").is_err());
    }

    #[test]
    fn zero_next_id_is_repaired() {
        let s = Store::parse(r#"{"next_id":0,"tasks":[],"sessions":[]}"#).unwrap();
        assert_eq!(s.next_id, 1);
    }
}
