use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::core::error::AppError;
use crate::core::ports::SnapshotStore;
use crate::core::types::{WindowHandle, WindowSnapshot};

const SNAPSHOT_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SnapshotFile {
    version: u32,
    snapshots: Vec<WindowSnapshot>,
}

impl Default for SnapshotFile {
    fn default() -> Self {
        Self {
            version: SNAPSHOT_SCHEMA_VERSION,
            snapshots: Vec::new(),
        }
    }
}

/// Atomic JSON crash-recovery snapshot store (`write temp -> sync_all -> rename`).
///
/// Serves as the fast single source of truth for the independent Watchdog process (SRS NFR-03).
pub struct JsonSnapshotStore {
    path: PathBuf,
    lock: Mutex<()>,
}

impl JsonSnapshotStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            lock: Mutex::new(()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read_file_unlocked(&self) -> Result<SnapshotFile, AppError> {
        if !self.path.exists() {
            return Ok(SnapshotFile::default());
        }
        let raw = fs::read_to_string(&self.path).map_err(|e| AppError::SnapshotFailed {
            message: format!("failed to read snapshot file: {e}"),
        })?;
        if raw.trim().is_empty() {
            return Ok(SnapshotFile::default());
        }
        serde_json::from_str::<SnapshotFile>(&raw).map_err(|e| AppError::SnapshotFailed {
            message: format!("failed to parse snapshot JSON: {e}"),
        })
    }

    fn write_file_atomic_unlocked(&self, data: &SnapshotFile) -> Result<(), AppError> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| AppError::SnapshotFailed {
                    message: format!("failed to create snapshot directory: {e}"),
                })?;
            }
        }

        let payload = serde_json::to_vec_pretty(data).map_err(|e| AppError::SnapshotFailed {
            message: format!("failed to serialize snapshot JSON: {e}"),
        })?;

        let tmp_path = self.temp_path();
        {
            let mut file = File::create(&tmp_path).map_err(|e| AppError::SnapshotFailed {
                message: format!("failed to create temp snapshot file: {e}"),
            })?;
            file.write_all(&payload).map_err(|e| AppError::SnapshotFailed {
                message: format!("failed to write temp snapshot file: {e}"),
            })?;
            file.sync_all().map_err(|e| AppError::SnapshotFailed {
                message: format!("failed to sync temp snapshot file: {e}"),
            })?;
        }

        fs::rename(&tmp_path, &self.path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            AppError::SnapshotFailed {
                message: format!("failed to atomically replace snapshot file: {e}"),
            }
        })?;

        Ok(())
    }

    fn temp_path(&self) -> PathBuf {
        let mut os = self.path.as_os_str().to_os_string();
        os.push(".tmp");
        PathBuf::from(os)
    }
}

impl SnapshotStore for JsonSnapshotStore {
    fn save_snapshot(&self, snapshot: &WindowSnapshot) -> Result<(), AppError> {
        let _guard = self.lock.lock().map_err(|_| AppError::SnapshotFailed {
            message: "snapshot store mutex poisoned".to_string(),
        })?;

        let mut data = self.read_file_unlocked()?;
        if let Some(existing) = data
            .snapshots
            .iter_mut()
            .find(|s| s.hwnd_raw == snapshot.hwnd_raw)
        {
            *existing = snapshot.clone();
        } else {
            data.snapshots.push(snapshot.clone());
        }
        self.write_file_atomic_unlocked(&data)
    }

    fn remove_snapshot(&self, hwnd: WindowHandle) -> Result<(), AppError> {
        let _guard = self.lock.lock().map_err(|_| AppError::SnapshotFailed {
            message: "snapshot store mutex poisoned".to_string(),
        })?;

        if !self.path.exists() {
            return Ok(());
        }
        let mut data = self.read_file_unlocked()?;
        let before = data.snapshots.len();
        data.snapshots.retain(|s| s.hwnd_raw != hwnd.0);
        if data.snapshots.len() != before {
            self.write_file_atomic_unlocked(&data)?;
        }
        Ok(())
    }

    fn get_snapshot(&self, hwnd: WindowHandle) -> Result<Option<WindowSnapshot>, AppError> {
        let _guard = self.lock.lock().map_err(|_| AppError::SnapshotFailed {
            message: "snapshot store mutex poisoned".to_string(),
        })?;

        let data = self.read_file_unlocked()?;
        Ok(data
            .snapshots
            .into_iter()
            .find(|s| s.hwnd_raw == hwnd.0))
    }

    fn list_snapshots(&self) -> Result<Vec<WindowSnapshot>, AppError> {
        let _guard = self.lock.lock().map_err(|_| AppError::SnapshotFailed {
            message: "snapshot store mutex poisoned".to_string(),
        })?;

        let data = self.read_file_unlocked()?;
        Ok(data.snapshots)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    fn unique_temp_snapshot_path(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("ued_test_{label}_{}_{nanos}.json", std::process::id()))
    }

    fn sample_snapshot(hwnd_raw: isize, x: i32) -> WindowSnapshot {
        WindowSnapshot {
            hwnd_hex: WindowHandle(hwnd_raw).to_hex(),
            hwnd_raw,
            pid: 5555,
            process_creation_time: 133_500_123_456,
            exe_path: "C:\\Program Files\\Chrome\\chrome.exe".to_string(),
            orig_x: x,
            orig_y: 80,
            orig_w: 1100,
            orig_h: 720,
            was_maximized: false,
            saved_at: "2026-12-21T07:30:00Z".to_string(),
        }
    }

    #[test]
    fn missing_file_returns_empty_snapshots() {
        let path = unique_temp_snapshot_path("missing");
        let store = JsonSnapshotStore::new(&path);
        assert!(store.list_snapshots().unwrap().is_empty());
        assert!(store.get_snapshot(WindowHandle(0x1)).unwrap().is_none());
        store.remove_snapshot(WindowHandle(0x1)).unwrap();
    }

    #[test]
    fn save_upsert_reload_and_remove_persist_atomically() {
        let path = unique_temp_snapshot_path("crud");
        let store = JsonSnapshotStore::new(&path);

        let s1 = sample_snapshot(0x100, 100);
        let s2 = sample_snapshot(0x200, 300);
        store.save_snapshot(&s1).unwrap();
        store.save_snapshot(&s2).unwrap();

        // Upsert existing handle
        let s1_updated = sample_snapshot(0x100, 250);
        store.save_snapshot(&s1_updated).unwrap();

        // Verify from a fresh store instance (simulating Watchdog reading after crash)
        let reader = JsonSnapshotStore::new(&path);
        let all = reader.list_snapshots().unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(
            reader.get_snapshot(WindowHandle(0x100)).unwrap().unwrap().orig_x,
            250
        );
        // Temp file must not remain after atomic rename
        assert!(!store.temp_path().exists());

        store.remove_snapshot(WindowHandle(0x100)).unwrap();
        assert_eq!(reader.list_snapshots().unwrap().len(), 1);
        assert!(reader.get_snapshot(WindowHandle(0x100)).unwrap().is_none());

        let _ = fs::remove_file(&path);
    }
}
