use chrono::{DateTime, Utc};
use qletmanage_core::{
    ActivityRecord, AppSettings, AutomationRule, GitHubAccount, QletError, Result, SecurityFinding,
};
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path).map_err(|e| QletError::Database(e.to_string()))?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().map_err(|e| QletError::Database(e.to_string()))?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS github_accounts (
                id TEXT PRIMARY KEY,
                username TEXT NOT NULL,
                json TEXT NOT NULL,
                is_active INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS activity_log (
                id TEXT PRIMARY KEY,
                kind TEXT NOT NULL,
                summary TEXT NOT NULL,
                detail TEXT NOT NULL,
                status TEXT NOT NULL,
                timestamp TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS security_findings (
                id TEXT PRIMARY KEY,
                json TEXT NOT NULL,
                detected_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS automation_rules (
                id TEXT PRIMARY KEY,
                json TEXT NOT NULL
            );
            "#,
        )
        .map_err(|e| QletError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<AppSettings> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        let mut stmt = conn
            .prepare("SELECT json FROM settings WHERE id = 1")
            .map_err(|e| QletError::Database(e.to_string()))?;
        let mut rows = stmt
            .query([])
            .map_err(|e| QletError::Database(e.to_string()))?;
        if let Some(row) = rows
            .next()
            .map_err(|e| QletError::Database(e.to_string()))?
        {
            let raw: String = row.get(0).map_err(|e| QletError::Database(e.to_string()))?;
            let settings: AppSettings = serde_json::from_str(&raw)?;
            Ok(settings)
        } else {
            Ok(AppSettings::default())
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let json = serde_json::to_string(settings)?;
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        conn.execute(
            "INSERT INTO settings (id, json) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET json = excluded.json",
            params![json],
        )
        .map_err(|e| QletError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn upsert_account(&self, account: &GitHubAccount) -> Result<()> {
        let json = serde_json::to_string(account)?;
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        if account.is_active {
            conn.execute("UPDATE github_accounts SET is_active = 0", [])
                .map_err(|e| QletError::Database(e.to_string()))?;
        }
        conn.execute(
            "INSERT INTO github_accounts (id, username, json, is_active)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET username = excluded.username, json = excluded.json, is_active = excluded.is_active",
            params![account.id, account.username, json, if account.is_active { 1 } else { 0 }],
        )
        .map_err(|e| QletError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_accounts(&self) -> Result<Vec<GitHubAccount>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT json, is_active FROM github_accounts ORDER BY is_active DESC, username ASC",
            )
            .map_err(|e| QletError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                let raw: String = row.get(0)?;
                let active: i64 = row.get(1)?;
                Ok((raw, active != 0))
            })
            .map_err(|e| QletError::Database(e.to_string()))?;

        let mut accounts = Vec::new();
        for row in rows {
            let (raw, active) = row.map_err(|e| QletError::Database(e.to_string()))?;
            let mut acc: GitHubAccount = serde_json::from_str(&raw)?;
            acc.is_active = active;
            accounts.push(acc);
        }
        Ok(accounts)
    }

    pub fn set_active_account(&self, account_id: &str) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        conn.execute("UPDATE github_accounts SET is_active = 0", [])
            .map_err(|e| QletError::Database(e.to_string()))?;
        conn.execute(
            "UPDATE github_accounts SET is_active = 1 WHERE id = ?1",
            params![account_id],
        )
        .map_err(|e| QletError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn delete_account(&self, account_id: &str) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        conn.execute(
            "DELETE FROM github_accounts WHERE id = ?1",
            params![account_id],
        )
        .map_err(|e| QletError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn insert_activity(&self, record: &ActivityRecord) -> Result<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        conn.execute(
            "INSERT OR REPLACE INTO activity_log (id, kind, summary, detail, status, timestamp)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                record.id,
                record.kind,
                record.summary,
                record.detail,
                record.status,
                record.timestamp.to_rfc3339()
            ],
        )
        .map_err(|e| QletError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_activity(&self, limit: usize) -> Result<Vec<ActivityRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, kind, summary, detail, status, timestamp
                 FROM activity_log ORDER BY timestamp DESC LIMIT ?1",
            )
            .map_err(|e| QletError::Database(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                let ts_str: String = row.get(5)?;
                let timestamp = DateTime::parse_from_rfc3339(&ts_str)
                    .map(|dt| dt.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now());
                Ok(ActivityRecord {
                    id: row.get(0)?,
                    kind: row.get(1)?,
                    summary: row.get(2)?,
                    detail: row.get(3)?,
                    status: row.get(4)?,
                    timestamp,
                })
            })
            .map_err(|e| QletError::Database(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| QletError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn save_finding(&self, finding: &SecurityFinding) -> Result<()> {
        let json = serde_json::to_string(finding)?;
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        conn.execute(
            "INSERT OR REPLACE INTO security_findings (id, json, detected_at) VALUES (?1, ?2, ?3)",
            params![finding.id, json, finding.detected_at.to_rfc3339()],
        )
        .map_err(|e| QletError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_findings(&self, limit: usize) -> Result<Vec<SecurityFinding>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        let mut stmt = conn
            .prepare("SELECT json FROM security_findings ORDER BY detected_at DESC LIMIT ?1")
            .map_err(|e| QletError::Database(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit as i64], |row| row.get::<_, String>(0))
            .map_err(|e| QletError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            let raw = r.map_err(|e| QletError::Database(e.to_string()))?;
            out.push(serde_json::from_str(&raw)?);
        }
        Ok(out)
    }

    pub fn save_automation_rule(&self, rule: &AutomationRule) -> Result<()> {
        let json = serde_json::to_string(rule)?;
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        conn.execute(
            "INSERT OR REPLACE INTO automation_rules (id, json) VALUES (?1, ?2)",
            params![rule.id, json],
        )
        .map_err(|e| QletError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_automation_rules(&self) -> Result<Vec<AutomationRule>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| QletError::Database("Database lock poisoned".to_string()))?;
        let mut stmt = conn
            .prepare("SELECT json FROM automation_rules ORDER BY id ASC")
            .map_err(|e| QletError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| QletError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            let raw = r.map_err(|e| QletError::Database(e.to_string()))?;
            out.push(serde_json::from_str(&raw)?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_and_activity_roundtrip() {
        let db = Database::open_in_memory().expect("in-memory db");
        let mut s = AppSettings::default();
        s.first_run_completed = true;
        s.max_file_size_mb = 50;
        db.save_settings(&s).expect("save settings");

        let loaded = db.load_settings().expect("load settings");
        assert!(loaded.first_run_completed);
        assert_eq!(loaded.max_file_size_mb, 50);

        let rec = ActivityRecord {
            id: "act-1".to_string(),
            kind: "upload".to_string(),
            summary: "Uploaded demo".to_string(),
            detail: "3 files".to_string(),
            status: "success".to_string(),
            timestamp: Utc::now(),
        };
        db.insert_activity(&rec).expect("insert activity");
        let list = db.list_activity(10).expect("list activity");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "act-1");
    }
}
