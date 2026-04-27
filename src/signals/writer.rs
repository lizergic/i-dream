use super::SignalEvent;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct SignalWriter {
    dir: PathBuf,
}

impl SignalWriter {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn write(&self, event: SignalEvent, payload_json: &[u8]) -> anyhow::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let ts = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
        let pid = std::process::id();
        let name = format!("{}.{}.{}.json", event.as_filename_prefix(), pid, ts);

        let tmp = self.dir.join(format!(".{name}.tmp"));
        let final_path = self.dir.join(&name);
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(payload_json)?;
            f.sync_all()?;
        }
        fs::rename(&tmp, &final_path)?;
        Ok(())
    }
}
