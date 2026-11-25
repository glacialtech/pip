//! SQLite layer — port of src/main/db.js from sql.js (WASM) to rusqlite (native).
//! Opens the same <userData>/pip.db file with the same schema, migrations and query
//! shapes, so rows reach the renderer with identical field names.

use parking_lot::Mutex;
use rusqlite::{params_from_iter, types::ValueRef, Connection};
use serde_json::{json, Map, Value};
use std::path::Path;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS threads (
  id TEXT PRIMARY KEY, title TEXT NOT NULL DEFAULT 'New conversation',
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, archived INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS messages (
  id TEXT PRIMARY KEY, thread_id TEXT NOT NULL REFERENCES threads(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('user','assistant','system')),
  content TEXT NOT NULL, created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_messages_thread ON messages(thread_id, created_at);
CREATE TABLE IF NOT EXISTS memories (
  id TEXT PRIMARY KEY, kind TEXT NOT NULL DEFAULT 'note', content TEXT NOT NULL,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS tasks (
  id TEXT PRIMARY KEY, thread_id TEXT, prompt TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','running','done','failed','stopped')),
  result TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS projects (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, description TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS routines (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, prompt TEXT NOT NULL, schedule_json TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1, next_run INTEGER, last_run INTEGER, project_id TEXT, task_id TEXT,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
);
"#;

pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Short unique id, equivalent in spirit to db.js uid() (base36 time + random).
pub fn uid() -> String {
    let mut n = now() as u64;
    let mut s = String::new();
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        s.push('0');
    }
    let mut buf = Vec::new();
    while n > 0 {
        buf.push(digits[(n % 36) as usize]);
        n /= 36;
    }
    buf.reverse();
    s.push_str(std::str::from_utf8(&buf).unwrap());
    let rnd = uuid::Uuid::new_v4().simple().to_string();
    s.push_str(&rnd[..8]);
    s
}

fn clip(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}

pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    pub fn open(user_data_dir: &Path) -> rusqlite::Result<Self> {
        let _ = std::fs::create_dir_all(user_data_dir);
        let file = user_data_dir.join("pip.db");
        let conn = Connection::open(file)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        conn.execute_batch(SCHEMA)?;
        // Column migrations (ALTER TABLE ADD COLUMN) — mirrors db.js.
        for (table, column, definition) in [
            ("threads", "project_id", "TEXT"),
            ("threads", "summary", "TEXT NOT NULL DEFAULT ''"),
            ("memories", "project_id", "TEXT"),
            ("memories", "tags", "TEXT NOT NULL DEFAULT '[]'"),
            ("tasks", "details", "TEXT NOT NULL DEFAULT '{}'"),
        ] {
            let has = {
                let mut stmt = conn.prepare(&format!("PRAGMA table_info({})", table))?;
                let names: Vec<String> = stmt
                    .query_map([], |r| r.get::<_, String>(1))?
                    .filter_map(|x| x.ok())
                    .collect();
                names.iter().any(|c| c == column)
            };
            if !has {
                conn.execute_batch(&format!("ALTER TABLE {} ADD COLUMN {} {}", table, column, definition))?;
            }
        }
        Ok(Db { conn: Mutex::new(conn) })
    }

    // --- row helpers ---------------------------------------------------------

    fn rows(&self, sql: &str, params: &[Value]) -> Result<Vec<Value>, String> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(sql).map_err(e)?;
        let col_names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
        let bound = params.iter().map(json_to_sql);
        let mut out = Vec::new();
        let mut q = stmt.query(params_from_iter(bound)).map_err(e)?;
        while let Some(row) = q.next().map_err(e)? {
            let mut obj = Map::new();
            for (i, name) in col_names.iter().enumerate() {
                obj.insert(name.clone(), sql_to_json(row.get_ref(i).map_err(e)?));
            }
            out.push(Value::Object(obj));
        }
        Ok(out)
    }

    fn run(&self, sql: &str, params: &[Value]) -> Result<(), String> {
        let conn = self.conn.lock();
        let bound = params.iter().map(json_to_sql);
        conn.execute(sql, params_from_iter(bound)).map_err(e)?;
        Ok(())
    }

    fn one(&self, sql: &str, params: &[Value]) -> Result<Value, String> {
        Ok(self.rows(sql, params)?.into_iter().next().unwrap_or(Value::Null))
    }

    // --- threads -------------------------------------------------------------

    pub fn create_thread(&self, title: Option<&str>, project_id: Option<&str>) -> Result<Value, String> {
        let id = uid();
        let t = now();
        let title = match title {
            Some(s) if !s.is_empty() => clip(s, 200),
            _ => "New conversation".into(),
        };
        self.run(
            "INSERT INTO threads (id,title,created_at,updated_at,project_id) VALUES (?,?,?,?,?)",
            &[json!(id), json!(title), json!(t), json!(t), opt(project_id)],
        )?;
        self.get_thread(&id)
    }
    pub fn get_thread(&self, id: &str) -> Result<Value, String> {
        self.one("SELECT * FROM threads WHERE id = ?", &[json!(id)])
    }
    pub fn list_threads(&self) -> Result<Value, String> {
        Ok(Value::Array(self.rows(
            "SELECT * FROM threads WHERE archived = 0 ORDER BY updated_at DESC LIMIT 200",
            &[],
        )?))
    }
    pub fn rename_thread(&self, id: &str, title: &str) -> Result<(), String> {
        self.run(
            "UPDATE threads SET title = ?, updated_at = ? WHERE id = ?",
            &[json!(clip(title, 200)), json!(now()), json!(id)],
        )
    }
    pub fn assign_thread(&self, id: &str, project_id: Option<&str>) -> Result<Value, String> {
        self.run(
            "UPDATE threads SET project_id = ?, updated_at = ? WHERE id = ?",
            &[opt(project_id), json!(now()), json!(id)],
        )?;
        self.get_thread(id)
    }
    pub fn delete_thread(&self, id: &str) -> Result<(), String> {
        self.run("DELETE FROM messages WHERE thread_id = ?", &[json!(id)])?;
        self.run("DELETE FROM tasks WHERE thread_id = ?", &[json!(id)])?;
        self.run("DELETE FROM threads WHERE id = ?", &[json!(id)])?;
        Ok(())
    }

    // --- messages ------------------------------------------------------------

    pub fn add_message(&self, thread_id: &str, role: &str, content: &str) -> Result<Value, String> {
        if !["user", "assistant", "system"].contains(&role) {
            return Err("bad role".into());
        }
        let id = uid();
        let t = now();
        self.run(
            "INSERT INTO messages (id,thread_id,role,content,created_at) VALUES (?,?,?,?,?)",
            &[json!(id), json!(thread_id), json!(role), json!(content), json!(t)],
        )?;
        self.run("UPDATE threads SET updated_at = ? WHERE id = ?", &[json!(t), json!(thread_id)])?;
        Ok(json!({ "id": id, "threadId": thread_id, "role": role, "content": content, "created_at": t }))
    }

    pub fn list_messages(&self, thread_id: &str, limit: i64) -> Result<Value, String> {
        let limit = limit.clamp(1, 500);
        Ok(Value::Array(self.rows(
            "SELECT * FROM (SELECT rowid AS sequence, * FROM messages WHERE thread_id = ? ORDER BY created_at DESC, rowid DESC LIMIT ?) ORDER BY created_at ASC, sequence ASC",
            &[json!(thread_id), json!(limit)],
        )?))
    }

    // --- memories ------------------------------------------------------------

    pub fn add_memory(&self, content: &str, kind: &str, project_id: Option<&str>, tags: &Value) -> Result<Value, String> {
        let id = uid();
        let t = now();
        self.run(
            "INSERT INTO memories (id,kind,content,created_at,updated_at,project_id,tags) VALUES (?,?,?,?,?,?,?)",
            &[json!(id), json!(clip(kind, 40)), json!(clip(content, 4000)), json!(t), json!(t), opt(project_id), json!(tags.to_string())],
        )?;
        Ok(json!({ "id": id }))
    }
    pub fn list_memories(&self) -> Result<Value, String> {
        Ok(Value::Array(self.rows("SELECT * FROM memories ORDER BY updated_at DESC LIMIT 200", &[])?))
    }
    pub fn update_memory(&self, id: &str, patch: &Value) -> Result<Value, String> {
        let row = self.one("SELECT * FROM memories WHERE id = ?", &[json!(id)])?;
        if row.is_null() {
            return Err("Memory not found.".into());
        }
        let content = patch.get("content").and_then(|v| v.as_str())
            .map(|s| clip(s, 4000))
            .unwrap_or_else(|| row.get("content").and_then(|v| v.as_str()).unwrap_or("").to_string());
        let kind = patch.get("kind").and_then(|v| v.as_str())
            .map(|s| clip(s, 40))
            .unwrap_or_else(|| row.get("kind").and_then(|v| v.as_str()).unwrap_or("note").to_string());
        let project_id = if patch.get("projectId").is_some() {
            patch.get("projectId").and_then(|v| v.as_str()).map(|s| s.to_string())
        } else {
            row.get("project_id").and_then(|v| v.as_str()).map(|s| s.to_string())
        };
        let tags = if let Some(t) = patch.get("tags") {
            t.to_string()
        } else {
            row.get("tags").and_then(|v| v.as_str()).unwrap_or("[]").to_string()
        };
        self.run(
            "UPDATE memories SET content = ?, kind = ?, project_id = ?, tags = ?, updated_at = ? WHERE id = ?",
            &[json!(content), json!(kind), opt(project_id.as_deref()), json!(tags), json!(now()), json!(id)],
        )?;
        self.one("SELECT * FROM memories WHERE id = ?", &[json!(id)])
    }
    pub fn delete_memory(&self, id: &str) -> Result<(), String> {
        self.run("DELETE FROM memories WHERE id = ?", &[json!(id)])
    }
    pub fn clear_memories(&self) -> Result<(), String> {
        self.run("DELETE FROM memories", &[])
    }

    // --- projects ------------------------------------------------------------

    pub fn create_project(&self, name: &str, description: &str) -> Result<Value, String> {
        if name.trim().is_empty() {
            return Err("Name your project.".into());
        }
        let id = uid();
        let t = now();
        self.run(
            "INSERT INTO projects VALUES (?,?,?,?,?)",
            &[json!(id), json!(clip(name.trim(), 120)), json!(clip(description, 2000)), json!(t), json!(t)],
        )?;
        self.get_project(&id)
    }
    pub fn get_project(&self, id: &str) -> Result<Value, String> {
        self.one("SELECT * FROM projects WHERE id = ?", &[json!(id)])
    }
    pub fn list_projects(&self) -> Result<Value, String> {
        Ok(Value::Array(self.rows("SELECT * FROM projects ORDER BY updated_at DESC", &[])?))
    }

    // --- routines ------------------------------------------------------------

    pub fn list_routines(&self) -> Result<Value, String> {
        let rows = self.rows("SELECT * FROM routines ORDER BY created_at DESC", &[])?;
        Ok(Value::Array(rows.into_iter().map(routine_row).collect()))
    }
    pub fn get_routine(&self, id: &str) -> Result<Value, String> {
        Ok(routine_row(self.one("SELECT * FROM routines WHERE id = ?", &[json!(id)])?))
    }
    pub fn save_routine(&self, value: &Value) -> Result<Value, String> {
        let id = value.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(uid);
        let previous = self.get_routine(&id)?;
        let t = now();
        let created = previous.get("created_at").and_then(|v| v.as_i64()).unwrap_or(t);
        let pick = |k: &str| value.get(k).or_else(|| previous.get(k)).cloned().unwrap_or(Value::Null);
        let name = pick("name");
        let name = name.as_str().unwrap_or("Routine");
        let prompt = pick("prompt");
        let prompt = prompt.as_str().unwrap_or("");
        let schedule = value.get("schedule").or_else(|| previous.get("schedule")).cloned().unwrap_or(json!("every day at 09:00"));
        let enabled = value.get("enabled").or_else(|| previous.get("enabled")).and_then(|v| v.as_bool()).unwrap_or(true);
        let explicit_next = value.get("next_run").and_then(|v| v.as_i64());
        let prev_next = previous.get("next_run").and_then(|v| v.as_i64()).unwrap_or(0);
        let sched_changed = value.get("schedule").is_some() && value.get("schedule") != previous.get("schedule");
        let next_run = if let Some(nr) = explicit_next {
            nr
        } else if prev_next > 0 && !sched_changed {
            prev_next
        } else {
            compute_next_run_ms(&schedule, t)
        };
        self.run(
            "INSERT OR REPLACE INTO routines VALUES (?,?,?,?,?,?,?,?,?,?,?)",
            &[
                json!(id),
                json!(clip(name, 120)),
                json!(clip(prompt, 6000)),
                json!(schedule.to_string()),
                json!(if enabled { 1 } else { 0 }),
                json!(next_run),
                pick("last_run"),
                pick("project_id"),
                pick("task_id"),
                json!(created),
                json!(t),
            ],
        )?;
        self.get_routine(&id)
    }
    pub fn delete_routine(&self, id: &str) -> Result<(), String> {
        self.run("DELETE FROM routines WHERE id = ?", &[json!(id)])
    }

    // --- tasks (used by agent-runner; ported early since routines reference them) -

    pub fn list_tasks(&self) -> Result<Value, String> {
        let rows = self.rows("SELECT * FROM tasks ORDER BY updated_at DESC LIMIT 100", &[])?;
        Ok(Value::Array(rows.into_iter().map(task_row).collect()))
    }

    pub fn get_task(&self, id: &str) -> Result<Value, String> {
        Ok(task_row(self.one("SELECT * FROM tasks WHERE id = ?", &[json!(id)])?))
    }

    pub fn save_task(&self, task: &Value) -> Result<Value, String> {
        let id = task.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let thread_id = task.get("thread_id").and_then(|v| v.as_str());
        let prompt = task.get("prompt").and_then(|v| v.as_str()).unwrap_or("");
        let status = task.get("status").and_then(|v| v.as_str()).unwrap_or("queued");
        let result = task.get("result").and_then(|v| v.as_str());
        let details = task.get("details").and_then(|v| v.as_str()).unwrap_or("{}");
        let t = now();

        self.run(
            "INSERT INTO tasks (id, thread_id, prompt, status, result, details, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT(id) DO UPDATE SET prompt = excluded.prompt, status = excluded.status, \
             result = excluded.result, details = excluded.details, updated_at = excluded.updated_at",
            &[
                json!(id),
                opt(thread_id),
                json!(prompt),
                json!(status),
                opt(result),
                json!(details),
                json!(t),
                json!(t),
            ],
        )?;
        self.get_task(id)
    }

    pub fn update_task_details(&self, id: &str, details: &str, status: &str) -> Result<(), String> {
        self.run(
            "UPDATE tasks SET details = ?, status = ?, updated_at = ? WHERE id = ?",
            &[json!(details), json!(status), json!(now()), json!(id)],
        )
    }

    pub fn finish_task(&self, id: &str, status: &str, result: &str, details: &str) -> Result<(), String> {
        self.run(
            "UPDATE tasks SET status = ?, result = ?, details = ?, updated_at = ? WHERE id = ?",
            &[json!(status), json!(result), json!(details), json!(now()), json!(id)],
        )
    }

    #[allow(dead_code)]
    pub fn update_task_status(&self, id: &str, status: &str) -> Result<(), String> {
        self.run(
            "UPDATE tasks SET status = ?, updated_at = ? WHERE id = ?",
            &[json!(status), json!(now()), json!(id)],
        )
    }

    pub fn delete_task(&self, id: &str) -> Result<(), String> {
        self.run("DELETE FROM tasks WHERE id = ?", &[json!(id)])
    }

    pub fn mark_stale_jobs(&self) -> Result<(), String> {
        let rows = self.rows("SELECT * FROM tasks WHERE status IN ('running','queued')", &[])?;
        for row in rows {
            if let Some(id) = row.get("id").and_then(|v| v.as_str()) {
                self.run(
                    "UPDATE tasks SET status = 'stopped', updated_at = ? WHERE id = ?",
                    &[json!(now()), json!(id)],
                )?;
                let details = row.get("details").and_then(|v| v.as_str()).unwrap_or("{}");
                let mut d: Value = serde_json::from_str(details).unwrap_or(json!({}));
                d["phase"] = json!("interrupted");
                d["message"] = json!("Interrupted when Pip closed. Resume to continue.");
                self.run(
                    "UPDATE tasks SET details = ?, updated_at = ? WHERE id = ?",
                    &[json!(d.to_string()), json!(now()), json!(id)],
                )?;
            }
        }
        Ok(())
    }
}

pub fn compute_next_run_ms(schedule: &Value, from_ms: i64) -> i64 {
    let raw = schedule
        .as_str()
        .or_else(|| schedule.get("text").and_then(|v| v.as_str()))
        .or_else(|| schedule.get("schedule").and_then(|v| v.as_str()))
        .or_else(|| schedule.get("every").and_then(|v| v.as_str()))
        .unwrap_or("")
        .trim()
        .to_lowercase();

    if let Some(caps) = regex::Regex::new(r"every\s+(\d+)\s*(?:min|minute|minutes|m)\b").unwrap().captures(&raw) {
        if let Ok(mins) = caps[1].parse::<i64>() {
            return from_ms + mins.max(1) * 60_000;
        }
    }
    if let Some(caps) = regex::Regex::new(r"every\s+(\d+)\s*(?:hr|hour|hours|h)\b").unwrap().captures(&raw) {
        if let Ok(hrs) = caps[1].parse::<i64>() {
            return from_ms + hrs.max(1) * 3_600_000;
        }
    }
    if raw.contains("hourly") || raw == "every hour" {
        return from_ms + 3_600_000;
    }
    if let Some(caps) = regex::Regex::new(r"(?:at\s+|^)(\d{1,2})(?::(\d{2}))?\s*(am|pm)?\b").unwrap().captures(&raw) {
        if let Ok(mut hh) = caps[1].parse::<u32>() {
            let mm = caps.get(2).and_then(|m| m.as_str().parse::<u32>().ok()).unwrap_or(0).min(59);
            if let Some(ampm) = caps.get(3).map(|m| m.as_str()) {
                if ampm == "pm" && hh < 12 {
                    hh += 12;
                } else if ampm == "am" && hh == 12 {
                    hh = 0;
                }
            }
            if hh < 24 {
                use chrono::{Local, TimeZone};
                if let chrono::LocalResult::Single(cur_dt) = Local.timestamp_millis_opt(from_ms) {
                    if let Some(naive_time) = chrono::NaiveTime::from_hms_opt(hh, mm, 0) {
                        let today_naive = cur_dt.date_naive().and_time(naive_time);
                        if let Some(target_dt) = today_naive.and_local_timezone(Local).earliest() {
                            let target_ms = target_dt.timestamp_millis();
                            if target_ms > from_ms + 5_000 {
                                return target_ms;
                            }
                            return target_ms + 86_400_000;
                        }
                    }
                }
            }
        }
    }
    if raw.contains("weekly") || raw.contains("every week") {
        return from_ms + 7 * 86_400_000;
    }
    from_ms + 86_400_000
}

fn routine_row(row: Value) -> Value {
    if row.is_null() {
        return row;
    }
    let mut o = row.as_object().cloned().unwrap_or_default();
    let enabled = o.get("enabled").and_then(|v| v.as_i64()).unwrap_or(1) != 0;
    o.insert("enabled".into(), json!(enabled));
    let schedule = o.get("schedule_json").and_then(|v| v.as_str()).unwrap_or("{}");
    o.insert("schedule".into(), serde_json::from_str(schedule).unwrap_or(json!({})));
    Value::Object(o)
}

fn task_row(row: Value) -> Value {
    if row.is_null() {
        return row;
    }
    let mut o = row.as_object().cloned().unwrap_or_default();
    let details = o.get("details").and_then(|v| v.as_str()).unwrap_or("{}");
    o.insert("details".into(), serde_json::from_str(details).unwrap_or(json!({})));
    Value::Object(o)
}

fn opt(v: Option<&str>) -> Value {
    match v {
        Some(s) => json!(s),
        None => Value::Null,
    }
}

fn e<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

/// Bind a JSON scalar as a SQLite value.
fn json_to_sql(v: &Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as S;
    match v {
        Value::Null => S::Null,
        Value::Bool(b) => S::Integer(if *b { 1 } else { 0 }),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                S::Integer(i)
            } else {
                S::Real(n.as_f64().unwrap_or(0.0))
            }
        }
        Value::String(s) => S::Text(s.clone()),
        other => S::Text(other.to_string()),
    }
}

/// Convert a SQLite cell to JSON (column-name keyed by the caller).
fn sql_to_json(v: ValueRef) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => json!(String::from_utf8_lossy(t).to_string()),
        ValueRef::Blob(b) => json!(base64_encode(b)),
    }
}

fn base64_encode(b: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(b)
}

#[cfg(test)]
mod db_tests {
    use super::*;

    #[test]
    fn compute_next_run_parses_intervals_and_daily_times() {
        let base = 1_750_000_000_000i64;
        assert_eq!(compute_next_run_ms(&json!("every 15 minutes"), base), base + 15 * 60_000);
        assert_eq!(compute_next_run_ms(&json!("every 2 hours"), base), base + 2 * 3_600_000);
        let daily = compute_next_run_ms(&json!("every day at 09:00"), base);
        assert!(daily > base && daily <= base + 86_400_000 + 3_600_000);
    }
}
