use super::SignalEvent;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ReceivedSignal {
    pub event: SignalEvent,
    pub payload: serde_json::Value,
    pub file_name: String,
}

pub struct SignalReader {
    dir: PathBuf,
}

impl SignalReader {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Returns all pending signals and deletes the files (consumed-on-read).
    /// Malformed files are deleted silently so the daemon doesn't loop.
    pub fn drain(&self) -> anyhow::Result<Vec<ReceivedSignal>> {
        if !self.dir.exists() {
            return Ok(vec![]);
        }
        let mut out = Vec::new();
        let mut entries: Vec<_> = fs::read_dir(&self.dir)?
            .filter_map(Result::ok)
            .collect();
        // Filename embeds a millisecond timestamp; sorting by name yields
        // chronological order across writers without an explicit clock.
        entries.sort_by_key(|e| e.file_name());

        for ent in entries {
            let path = ent.path();
            let name = ent.file_name().into_string().unwrap_or_default();
            if name.starts_with('.') {
                continue;
            }
            if !name.ends_with(".json") {
                continue;
            }

            let prefix = name.split('.').next().unwrap_or("");
            let Some(event) = SignalEvent::from_filename_prefix(prefix) else {
                let _ = fs::remove_file(&path);
                continue;
            };

            let payload: serde_json::Value = match fs::read_to_string(&path) {
                Ok(s) => match serde_json::from_str(&s) {
                    Ok(v) => v,
                    Err(_) => {
                        let _ = fs::remove_file(&path);
                        continue;
                    }
                },
                Err(_) => continue,
            };

            out.push(ReceivedSignal {
                event,
                payload,
                file_name: name,
            });
            let _ = fs::remove_file(&path);
        }
        Ok(out)
    }
}
