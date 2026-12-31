//! Opt-in local evidence. No prompts, commands or tool output are stored.
use crate::registry::Registry;
use anyhow::{Result, ensure};
use rusqlite::{TransactionBehavior, params};
use serde::Serialize;

pub struct CorrelatedRun {
    pub id: String,
    pub paths: Vec<(String, String)>,
}

#[derive(Serialize)]
pub struct Stats {
    pub runs: usize,
    pub recommendations: usize,
    pub path_references: usize,
    pub helpful: usize,
    pub unhelpful: usize,
    pub unknown: usize,
}

impl Registry {
    pub fn record_run(
        &mut self,
        scope: &str,
        correlation: Option<&str>,
        ids: &[String],
    ) -> Result<String> {
        ensure!(
            ids.len() <= 3 && ids.iter().all(|id| valid_id(id, 64)),
            "invalid skill IDs"
        );
        ensure!(
            correlation.is_none_or(|id| valid_id(id, 64)),
            "invalid correlation"
        );
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id: String = tx.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
        tx.execute("INSERT INTO runs (id,scope_key,correlation,created_at) VALUES (?1,?2,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now'))", params![id, scope, correlation])?;
        for skill in ids {
            tx.execute(
                "INSERT OR IGNORE INTO run_skills (run_id,skill_id) VALUES (?1,?2)",
                params![id, skill],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// Find paths for the latest recommendation in this turn. References are not proof of reads.
    pub fn correlated_paths(
        &self,
        scope: &str,
        correlation: &str,
    ) -> Result<Option<CorrelatedRun>> {
        let run: Option<String> = self.connection.query_row(
            "SELECT id FROM runs WHERE scope_key=?1 AND correlation=?2 ORDER BY created_at DESC, rowid DESC LIMIT 1",
            params![scope, correlation], |r| r.get(0)
        ).optional()?;
        let Some(run) = run else { return Ok(None) };
        let mut stmt = self.connection.prepare(
            "SELECT s.id,s.path FROM run_skills rs JOIN skills s ON s.id=rs.skill_id
             WHERE rs.run_id=?1 AND s.scope_key=?2 ORDER BY s.id",
        )?;
        let paths = stmt
            .query_map(params![run, scope], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(CorrelatedRun { id: run, paths }))
    }

    pub fn record_references(&self, run: &str, ids: &[String]) -> Result<()> {
        ensure!(
            valid_id(run, 32) && ids.len() <= 3 && ids.iter().all(|id| valid_id(id, 64)),
            "invalid evidence IDs"
        );
        for id in ids {
            self.connection.execute(
                "INSERT OR IGNORE INTO evidence (run_id,skill_id,kind)
                 SELECT run_id,skill_id,'path-reference' FROM run_skills WHERE run_id=?1 AND skill_id=?2",
                params![run, id]
            )?;
        }
        Ok(())
    }

    pub fn feedback(&self, scope: &str, run: &str, rating: &str) -> Result<()> {
        ensure!(valid_id(run, 32), "invalid run ID");
        ensure!(
            matches!(rating, "helpful" | "unhelpful" | "unknown"),
            "invalid rating"
        );
        let changed = self.connection.execute(
            "INSERT OR REPLACE INTO feedback (run_id,rating,created_at)
             SELECT id,?3,strftime('%Y-%m-%dT%H:%M:%fZ','now') FROM runs WHERE scope_key=?1 AND id=?2",
            params![scope, run, rating]
        )?;
        ensure!(changed == 1, "run not found in this scope");
        Ok(())
    }

    pub fn stats(&self, scope: &str) -> Result<Stats> {
        let count = |sql: &str| -> Result<usize> {
            let count: i64 = self.connection.query_row(sql, [scope], |r| r.get(0))?;
            Ok(usize::try_from(count)?)
        };
        Ok(Stats {
            runs: count("SELECT count(*) FROM runs WHERE scope_key=?1")?,
            recommendations: count(
                "SELECT count(*) FROM run_skills s JOIN runs r ON r.id=s.run_id WHERE r.scope_key=?1",
            )?,
            path_references: count(
                "SELECT count(*) FROM evidence e JOIN runs r ON r.id=e.run_id WHERE r.scope_key=?1",
            )?,
            helpful: count(
                "SELECT count(*) FROM feedback f JOIN runs r ON r.id=f.run_id WHERE r.scope_key=?1 AND f.rating='helpful'",
            )?,
            unhelpful: count(
                "SELECT count(*) FROM feedback f JOIN runs r ON r.id=f.run_id WHERE r.scope_key=?1 AND f.rating='unhelpful'",
            )?,
            unknown: count(
                "SELECT count(*) FROM feedback f JOIN runs r ON r.id=f.run_id WHERE r.scope_key=?1 AND f.rating='unknown'",
            )?,
        })
    }

    pub fn verify_run(&self, scope: &str, run: &str) -> Result<serde_json::Value> {
        ensure!(valid_id(run, 32), "invalid run ID");
        let created: Option<String> = self
            .connection
            .query_row(
                "SELECT created_at FROM runs WHERE scope_key=?1 AND id=?2",
                params![scope, run],
                |r| r.get(0),
            )
            .optional()?;
        let Some(created) = created else {
            anyhow::bail!("run not found in this scope")
        };
        let mut stmt = self
            .connection
            .prepare("SELECT skill_id FROM run_skills WHERE run_id=?1 ORDER BY skill_id")?;
        let ids: Vec<String> = stmt
            .query_map([run], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut stmt = self.connection.prepare("SELECT skill_id FROM evidence WHERE run_id=?1 AND kind='path-reference' ORDER BY skill_id")?;
        let references: Vec<String> = stmt
            .query_map([run], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let rating: Option<String> = self
            .connection
            .query_row("SELECT rating FROM feedback WHERE run_id=?1", [run], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(
            serde_json::json!({"run_id":run,"created_at":created,"recommended_ids":ids,"path_reference_ids":references,"rating":rating,"compliance":"unknown"}),
        )
    }

    pub fn recent_runs(&self, scope: &str) -> Result<Vec<(String, String)>> {
        let mut stmt = self.connection.prepare("SELECT id,created_at FROM runs WHERE scope_key=?1 ORDER BY created_at DESC, rowid DESC LIMIT 10")?;
        Ok(stmt
            .query_map([scope], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn purge(&mut self, scope: &str, days: Option<u32>) -> Result<usize> {
        ensure!(
            days.is_none_or(|d| (1..=36500).contains(&d)),
            "days must be between 1 and 36500"
        );
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let predicate = "SELECT id FROM runs WHERE scope_key=?1 AND (?2 IS NULL OR julianday(created_at) < julianday('now', '-' || ?2 || ' days'))";
        for table in ["run_skills", "evidence", "feedback"] {
            tx.execute(
                &format!("DELETE FROM {table} WHERE run_id IN ({predicate})"),
                params![scope, days],
            )?;
        }
        let removed = tx.execute(
            &format!("DELETE FROM runs WHERE id IN ({predicate})"),
            params![scope, days],
        )?;
        tx.commit()?;
        Ok(removed)
    }
}

use rusqlite::OptionalExtension;

fn valid_id(id: &str, len: usize) -> bool {
    id.len() == len
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
