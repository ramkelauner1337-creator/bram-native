use bram_core::CoreError;
use bram_storage::SecureStore;
use serde::{Deserialize, Serialize};

pub const MIGRATION_JOURNAL_KEY: &str = "p2p:migration_journal";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MigrationState {
    Idle,
    Prepared,
    Committed,
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MigrationJournal {
    pub state: MigrationState,
    pub committed_ids: Vec<String>,
    pub active_migration_id: Option<String>,
}

impl Default for MigrationJournal {
    fn default() -> Self {
        Self {
            state: MigrationState::Idle,
            committed_ids: Vec::new(),
            active_migration_id: None,
        }
    }
}

impl MigrationJournal {
    pub fn load(store: &SecureStore) -> Result<Self, CoreError> {
        match store.read(MIGRATION_JOURNAL_KEY)? {
            Some(raw) => serde_json::from_str(&raw)
                .map_err(|_| CoreError::Filesystem("Corrupted migration journal")),
            None => Ok(Self::default()),
        }
    }

    pub fn save(&self, store: &SecureStore) -> Result<(), CoreError> {
        let json = serde_json::to_string(self)
            .map_err(|_| CoreError::Internal("Failed to serialize migration journal"))?;
        store.write(MIGRATION_JOURNAL_KEY, &json)
    }

    pub fn begin(&mut self, store: &SecureStore, migration_id: &str) -> Result<(), CoreError> {
        if self.committed_ids.iter().any(|id| id == migration_id) {
            return Err(CoreError::Conflict(
                "Migration ID already committed (replay)",
            ));
        }
        self.state = MigrationState::Prepared;
        self.active_migration_id = Some(migration_id.to_string());
        self.save(store)
    }

    pub fn commit(&mut self, store: &SecureStore, migration_id: &str) -> Result<(), CoreError> {
        if self.active_migration_id.as_deref() != Some(migration_id) {
            return Err(CoreError::Conflict(
                "Migration ID does not match active prepared session",
            ));
        }
        self.committed_ids.push(migration_id.to_string());
        self.active_migration_id = None;
        self.state = MigrationState::Committed;
        self.save(store)
    }

    pub fn rollback(&mut self, store: &SecureStore) -> Result<(), CoreError> {
        self.active_migration_id = None;
        self.state = MigrationState::RolledBack;
        self.save(store)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    #[test]
    fn migration_journal_persists_in_dpapi_and_blocks_replay() {
        let path = std::env::temp_dir()
            .join(format!("bram-mig-journal-{}", Uuid::new_v4()))
            .join("session.v1.bin");
        let store = SecureStore::at_path(path.clone());

        let mut j = MigrationJournal::load(&store).unwrap();
        j.begin(&store, "mig-001").unwrap();
        j.commit(&store, "mig-001").unwrap();

        let mut reloaded = MigrationJournal::load(&store).unwrap();
        assert_eq!(reloaded.state, MigrationState::Committed);
        assert!(reloaded.begin(&store, "mig-001").is_err());

        reloaded.begin(&store, "mig-002").unwrap();
        reloaded.rollback(&store).unwrap();
        let after_rb = MigrationJournal::load(&store).unwrap();
        assert_eq!(after_rb.state, MigrationState::RolledBack);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
