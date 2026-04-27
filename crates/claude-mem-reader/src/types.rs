use serde::{Deserialize, Serialize};
use std::time::SystemTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    pub id: i64,
    pub session_id: String,
    pub kind: String,
    pub text: String,
    pub created_at: String,
    pub tool_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub cwd: String,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub session_id: String,
    pub content: String,
    pub created_at: String,
}

pub trait Transcript {
    fn observations_since(&self, ts: SystemTime) -> anyhow::Result<Vec<Observation>>;
    fn sessions_in_range(
        &self,
        start: SystemTime,
        end: SystemTime,
    ) -> anyhow::Result<Vec<Session>>;
    fn summaries_for_session(&self, id: &str) -> anyhow::Result<Vec<Summary>>;
}
