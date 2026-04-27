use crate::types::{Observation, Session, Summary, Transcript};
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct TranscriptFileReader {
    projects_dir: PathBuf,
}

impl TranscriptFileReader {
    pub fn new(projects_dir: &Path) -> Self {
        Self {
            projects_dir: projects_dir.to_path_buf(),
        }
    }
}

#[derive(Deserialize)]
struct TranscriptLine {
    r#type: Option<String>,
    name: Option<String>,
    timestamp: Option<String>,
    session_id: Option<String>,
}

impl Transcript for TranscriptFileReader {
    fn observations_since(&self, ts: SystemTime) -> anyhow::Result<Vec<Observation>> {
        // The transcript-file fallback doesn't expose a per-line epoch, so
        // a cutoff filter would require parsing each timestamp. For the
        // initial cut we ignore the cutoff and rely on callers having
        // already pruned (or accepting all). A follow-up can add ISO-8601
        // parsing if real workloads need it.
        let _ = ts.duration_since(UNIX_EPOCH).ok();

        let mut out = Vec::new();
        if !self.projects_dir.exists() {
            return Ok(out);
        }

        for project in fs::read_dir(&self.projects_dir)? {
            let project = project?;
            if !project.file_type()?.is_dir() {
                continue;
            }
            let tr = project.path().join("transcript.jsonl");
            if !tr.exists() {
                continue;
            }
            let content = fs::read_to_string(&tr)?;
            for (lineno, line) in content.lines().enumerate() {
                if line.trim().is_empty() {
                    continue;
                }
                let parsed: TranscriptLine = match serde_json::from_str(line) {
                    Ok(p) => p,
                    Err(_) => continue, // malformed lines are silently skipped
                };
                if parsed.r#type.as_deref() != Some("tool_use") {
                    continue;
                }
                out.push(Observation {
                    id: lineno as i64,
                    session_id: parsed.session_id.unwrap_or_default(),
                    kind: "tool_use".to_string(),
                    text: parsed.name.clone().unwrap_or_default(),
                    created_at: parsed.timestamp.unwrap_or_default(),
                    tool_name: parsed.name,
                });
            }
        }
        Ok(out)
    }

    fn sessions_in_range(
        &self,
        _start: SystemTime,
        _end: SystemTime,
    ) -> anyhow::Result<Vec<Session>> {
        // Transcript files don't carry session start/end natively — they
        // record per-event lines, not session boundaries. Empty by design.
        Ok(vec![])
    }

    fn summaries_for_session(&self, _id: &str) -> anyhow::Result<Vec<Summary>> {
        // Summaries only exist in claude-mem's session_summaries table.
        Ok(vec![])
    }
}
