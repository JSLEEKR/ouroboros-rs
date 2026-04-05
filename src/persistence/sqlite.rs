//! SQLite event store — persists typed events for session resume and audit trail.

use crate::lineage::{EventPayload, OuroborosEvent};
use rusqlite::{params, Connection, Result as SqlResult};
use std::path::Path;

/// SQLite-backed event store.
pub struct SqliteEventStore {
    conn: Connection,
}

impl SqliteEventStore {
    /// Open or create an event store at the given path.
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("Failed to open database: {e}"))?;
        let store = Self { conn };
        store.initialize()?;
        Ok(store)
    }

    /// Create an in-memory event store (for testing).
    pub fn in_memory() -> Result<Self, String> {
        let conn =
            Connection::open_in_memory().map_err(|e| format!("Failed to create in-memory db: {e}"))?;
        let store = Self { conn };
        store.initialize()?;
        Ok(store)
    }

    fn initialize(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS events (
                    id TEXT PRIMARY KEY,
                    session_id TEXT NOT NULL,
                    event_type TEXT NOT NULL,
                    timestamp TEXT NOT NULL,
                    payload TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_events_session ON events(session_id);
                CREATE INDEX IF NOT EXISTS idx_events_type ON events(event_type);
                CREATE INDEX IF NOT EXISTS idx_events_timestamp ON events(timestamp);",
            )
            .map_err(|e| format!("Failed to initialize schema: {e}"))
    }

    /// Store an event.
    pub fn store(&self, event: &OuroborosEvent) -> Result<(), String> {
        let payload_json =
            serde_json::to_string(&event.payload).map_err(|e| format!("Serialize error: {e}"))?;

        self.conn
            .execute(
                "INSERT INTO events (id, session_id, event_type, timestamp, payload) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    event.id,
                    event.session_id,
                    event.event_type(),
                    event.timestamp.to_rfc3339(),
                    payload_json,
                ],
            )
            .map_err(|e| format!("Insert error: {e}"))?;

        Ok(())
    }

    /// Load all events for a session, ordered by timestamp.
    pub fn load_session(&self, session_id: &str) -> Result<Vec<OuroborosEvent>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, session_id, event_type, timestamp, payload FROM events WHERE session_id = ?1 ORDER BY timestamp ASC",
            )
            .map_err(|e| format!("Prepare error: {e}"))?;

        let events = stmt
            .query_map(params![session_id], |row| {
                let id: String = row.get(0)?;
                let session_id: String = row.get(1)?;
                let timestamp_str: String = row.get(3)?;
                let payload_json: String = row.get(4)?;

                Ok((id, session_id, timestamp_str, payload_json))
            })
            .map_err(|e| format!("Query error: {e}"))?;

        let mut result = Vec::new();
        for event_row in events {
            let (id, session_id, timestamp_str, payload_json) =
                event_row.map_err(|e| format!("Row error: {e}"))?;

            let timestamp = chrono::DateTime::parse_from_rfc3339(&timestamp_str)
                .map_err(|e| format!("Timestamp parse error: {e}"))?
                .with_timezone(&chrono::Utc);

            let payload: EventPayload =
                serde_json::from_str(&payload_json).map_err(|e| format!("Payload parse error: {e}"))?;

            result.push(OuroborosEvent {
                id,
                timestamp,
                session_id,
                payload,
            });
        }

        Ok(result)
    }

    /// Count events for a session.
    pub fn count_session(&self, session_id: &str) -> Result<usize, String> {
        let count: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM events WHERE session_id = ?1",
                params![session_id],
                |row| row.get(0),
            )
            .map_err(|e| format!("Count error: {e}"))?;
        Ok(count as usize)
    }

    /// Count all events.
    pub fn count_all(&self) -> Result<usize, String> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM events", [], |row| row.get(0))
            .map_err(|e| format!("Count error: {e}"))?;
        Ok(count as usize)
    }

    /// Load events by type.
    pub fn load_by_type(&self, event_type: &str) -> Result<Vec<OuroborosEvent>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, session_id, event_type, timestamp, payload FROM events WHERE event_type = ?1 ORDER BY timestamp ASC",
            )
            .map_err(|e| format!("Prepare error: {e}"))?;

        let events = stmt
            .query_map(params![event_type], |row| {
                let id: String = row.get(0)?;
                let session_id: String = row.get(1)?;
                let timestamp_str: String = row.get(3)?;
                let payload_json: String = row.get(4)?;
                Ok((id, session_id, timestamp_str, payload_json))
            })
            .map_err(|e| format!("Query error: {e}"))?;

        let mut result = Vec::new();
        for event_row in events {
            let (id, session_id, timestamp_str, payload_json) =
                event_row.map_err(|e| format!("Row error: {e}"))?;

            let timestamp = chrono::DateTime::parse_from_rfc3339(&timestamp_str)
                .map_err(|e| format!("Timestamp parse error: {e}"))?
                .with_timezone(&chrono::Utc);

            let payload: EventPayload =
                serde_json::from_str(&payload_json).map_err(|e| format!("Payload parse error: {e}"))?;

            result.push(OuroborosEvent {
                id,
                timestamp,
                session_id,
                payload,
            });
        }

        Ok(result)
    }

    /// Delete all events for a session.
    pub fn delete_session(&self, session_id: &str) -> Result<usize, String> {
        let deleted = self
            .conn
            .execute(
                "DELETE FROM events WHERE session_id = ?1",
                params![session_id],
            )
            .map_err(|e| format!("Delete error: {e}"))?;
        Ok(deleted)
    }

    /// List all unique session IDs.
    pub fn list_sessions(&self) -> Result<Vec<String>, String> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT session_id FROM events ORDER BY session_id")
            .map_err(|e| format!("Prepare error: {e}"))?;

        let sessions: SqlResult<Vec<String>> = stmt
            .query_map([], |row| row.get(0))
            .map_err(|e| format!("Query error: {e}"))
            .unwrap()
            .collect();

        sessions.map_err(|e| format!("Collect error: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lineage::EventPayload;

    fn make_event(session: &str, payload: EventPayload) -> OuroborosEvent {
        OuroborosEvent::new(session, payload)
    }

    #[test]
    fn test_create_in_memory() {
        let store = SqliteEventStore::in_memory().unwrap();
        assert_eq!(store.count_all().unwrap(), 0);
    }

    #[test]
    fn test_store_and_load() {
        let store = SqliteEventStore::in_memory().unwrap();
        let event = make_event(
            "s1",
            EventPayload::InterviewStarted {
                is_brownfield: false,
            },
        );
        store.store(&event).unwrap();

        let events = store.load_session("s1").unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].session_id, "s1");
        assert_eq!(events[0].event_type(), "interview.started");
    }

    #[test]
    fn test_store_multiple_events() {
        let store = SqliteEventStore::in_memory().unwrap();

        store
            .store(&make_event(
                "s1",
                EventPayload::InterviewStarted {
                    is_brownfield: false,
                },
            ))
            .unwrap();
        store
            .store(&make_event(
                "s1",
                EventPayload::QuestionAsked {
                    round: 0,
                    perspective: "Researcher".into(),
                    question: "What?".into(),
                },
            ))
            .unwrap();
        store
            .store(&make_event(
                "s1",
                EventPayload::AnswerRecorded {
                    round: 0,
                    answer: "A parser".into(),
                    ambiguity_score: 0.5,
                },
            ))
            .unwrap();

        assert_eq!(store.count_session("s1").unwrap(), 3);
        assert_eq!(store.count_all().unwrap(), 3);
    }

    #[test]
    fn test_load_empty_session() {
        let store = SqliteEventStore::in_memory().unwrap();
        let events = store.load_session("nonexistent").unwrap();
        assert!(events.is_empty());
    }

    #[test]
    fn test_multiple_sessions() {
        let store = SqliteEventStore::in_memory().unwrap();
        store
            .store(&make_event(
                "s1",
                EventPayload::InterviewStarted {
                    is_brownfield: false,
                },
            ))
            .unwrap();
        store
            .store(&make_event(
                "s2",
                EventPayload::InterviewStarted {
                    is_brownfield: true,
                },
            ))
            .unwrap();

        assert_eq!(store.count_session("s1").unwrap(), 1);
        assert_eq!(store.count_session("s2").unwrap(), 1);
        assert_eq!(store.count_all().unwrap(), 2);
    }

    #[test]
    fn test_load_by_type() {
        let store = SqliteEventStore::in_memory().unwrap();
        store
            .store(&make_event(
                "s1",
                EventPayload::InterviewStarted {
                    is_brownfield: false,
                },
            ))
            .unwrap();
        store
            .store(&make_event(
                "s1",
                EventPayload::SeedGenerated {
                    seed_id: "seed-1".into(),
                    generation: 1,
                    goal: "test".into(),
                    ac_count: 2,
                    ontology_field_count: 3,
                },
            ))
            .unwrap();

        let interview_events = store.load_by_type("interview.started").unwrap();
        assert_eq!(interview_events.len(), 1);

        let seed_events = store.load_by_type("seed.generated").unwrap();
        assert_eq!(seed_events.len(), 1);
    }

    #[test]
    fn test_delete_session() {
        let store = SqliteEventStore::in_memory().unwrap();
        store
            .store(&make_event(
                "s1",
                EventPayload::InterviewStarted {
                    is_brownfield: false,
                },
            ))
            .unwrap();
        store
            .store(&make_event(
                "s2",
                EventPayload::InterviewStarted {
                    is_brownfield: false,
                },
            ))
            .unwrap();

        let deleted = store.delete_session("s1").unwrap();
        assert_eq!(deleted, 1);
        assert_eq!(store.count_session("s1").unwrap(), 0);
        assert_eq!(store.count_session("s2").unwrap(), 1);
    }

    #[test]
    fn test_list_sessions() {
        let store = SqliteEventStore::in_memory().unwrap();
        store
            .store(&make_event(
                "s1",
                EventPayload::InterviewStarted { is_brownfield: false },
            ))
            .unwrap();
        store
            .store(&make_event(
                "s2",
                EventPayload::InterviewStarted { is_brownfield: false },
            ))
            .unwrap();

        let sessions = store.list_sessions().unwrap();
        assert_eq!(sessions.len(), 2);
        assert!(sessions.contains(&"s1".to_string()));
        assert!(sessions.contains(&"s2".to_string()));
    }

    #[test]
    fn test_event_roundtrip_all_types() {
        let store = SqliteEventStore::in_memory().unwrap();
        let events = vec![
            EventPayload::GenerationStarted { generation: 1, seed_id: "s1".into() },
            EventPayload::GenerationCompleted { generation: 1, eval_score: 0.85, ac_passing: 3, ac_total: 4 },
            EventPayload::ConvergenceDetected { generation: 5, reason: "test".into(), similarity: 0.96 },
            EventPayload::StagnationDetected { generation: 5, window_size: 3 },
            EventPayload::OscillationDetected { generation: 6, period: 2 },
        ];

        for payload in &events {
            store.store(&make_event("s1", payload.clone())).unwrap();
        }

        let loaded = store.load_session("s1").unwrap();
        assert_eq!(loaded.len(), events.len());
    }

    #[test]
    fn test_file_based_store() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test_events.db");

        {
            let store = SqliteEventStore::open(&db_path).unwrap();
            store
                .store(&make_event(
                    "s1",
                    EventPayload::InterviewStarted { is_brownfield: false },
                ))
                .unwrap();
        }

        // Reopen and verify persistence
        {
            let store = SqliteEventStore::open(&db_path).unwrap();
            assert_eq!(store.count_session("s1").unwrap(), 1);
        }
    }
}
