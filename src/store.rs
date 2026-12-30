use rusqlite::Connection;
use std::path::Path;

pub const SCHEMA_VERSION: u32 = 1;

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA busy_timeout = 5000;
             PRAGMA foreign_keys = ON;",
        )?;
        let mut store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&mut self) -> rusqlite::Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_version (
                version INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS contacts (
                peer_id BLOB PRIMARY KEY,
                card_bytes BLOB NOT NULL
            );
            CREATE TABLE IF NOT EXISTS sessions (
                peer_id BLOB PRIMARY KEY,
                state_bytes BLOB NOT NULL
            );
            CREATE TABLE IF NOT EXISTS messages (
                message_id BLOB PRIMARY KEY,
                peer_id BLOB NOT NULL,
                direction INTEGER NOT NULL,
                body BLOB NOT NULL,
                sent_at_ms INTEGER NOT NULL,
                received_at_ms INTEGER,
                seq INTEGER NOT NULL,
                state TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS outbox (
                message_id BLOB PRIMARY KEY,
                peer_id BLOB NOT NULL,
                envelope_bytes BLOB NOT NULL,
                attempts INTEGER NOT NULL,
                next_due_ms INTEGER NOT NULL,
                expires_at_ms INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS dedup (
                message_id BLOB PRIMARY KEY
            );
            CREATE TABLE IF NOT EXISTS pending_receipts (
                message_id BLOB PRIMARY KEY,
                peer_id BLOB NOT NULL,
                created_at_ms INTEGER NOT NULL
            );",
        )?;

        let current: Option<u32> = self
            .conn
            .query_row("SELECT version FROM schema_version LIMIT 1", [], |r| {
                r.get(0)
            })
            .ok();

        match current {
            None => {
                self.conn.execute(
                    "INSERT INTO schema_version (version) VALUES (?1)",
                    [SCHEMA_VERSION],
                )?;
            }
            Some(v) if v > SCHEMA_VERSION => {
                return Err(rusqlite::Error::InvalidQuery);
            }
            Some(_) => {}
        }

        Ok(())
    }

    /// Commits message, session state, and outbox entry in ONE atomic transaction.
    #[allow(clippy::too_many_arguments)]
    pub fn record_send(
        &mut self,
        message_id: &[u8; 16],
        peer_id: &[u8; 32],
        sealed_body: &[u8],
        sent_at_ms: i64,
        seq: u64,
        session_state: &[u8],
        envelope_bytes: &[u8],
        expires_at_ms: i64,
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO messages (message_id, peer_id, direction, body, sent_at_ms, received_at_ms, seq, state)
             VALUES (?1, ?2, 0, ?3, ?4, NULL, ?5, 'Queued')",
            rusqlite::params![message_id.as_slice(), peer_id.as_slice(), sealed_body, sent_at_ms, seq as i64],
        )?;
        tx.execute(
            "INSERT INTO sessions (peer_id, state_bytes) VALUES (?1, ?2)
             ON CONFLICT(peer_id) DO UPDATE SET state_bytes = excluded.state_bytes",
            rusqlite::params![peer_id.as_slice(), session_state],
        )?;
        tx.execute(
            "INSERT INTO outbox (message_id, peer_id, envelope_bytes, attempts, next_due_ms, expires_at_ms)
             VALUES (?1, ?2, ?3, 0, ?4, ?5)",
            rusqlite::params![message_id.as_slice(), peer_id.as_slice(), envelope_bytes, sent_at_ms, expires_at_ms],
        )?;
        tx.commit()
    }

    /// Commits dedup record, message, and session state in ONE atomic transaction.
    /// Returns `Ok(false)` if `message_id` was already seen (duplicate).
    #[allow(clippy::too_many_arguments)]
    pub fn record_receive(
        &mut self,
        message_id: &[u8; 16],
        peer_id: &[u8; 32],
        sealed_body: &[u8],
        sent_at_ms: i64,
        received_at_ms: i64,
        seq: u64,
        session_state: &[u8],
    ) -> rusqlite::Result<bool> {
        let tx = self.conn.transaction()?;
        let inserted = tx.execute(
            "INSERT OR IGNORE INTO dedup (message_id) VALUES (?1)",
            [message_id.as_slice()],
        )?;
        if inserted == 0 {
            return Ok(false);
        }
        tx.execute(
            "INSERT INTO messages (message_id, peer_id, direction, body, sent_at_ms, received_at_ms, seq, state)
             VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, 'Delivered')",
            rusqlite::params![message_id.as_slice(), peer_id.as_slice(), sealed_body, sent_at_ms, received_at_ms, seq as i64],
        )?;
        tx.execute(
            "INSERT INTO sessions (peer_id, state_bytes) VALUES (?1, ?2)
             ON CONFLICT(peer_id) DO UPDATE SET state_bytes = excluded.state_bytes",
            rusqlite::params![peer_id.as_slice(), session_state],
        )?;
        tx.execute(
            "INSERT INTO pending_receipts (message_id, peer_id, created_at_ms) VALUES (?1, ?2, ?3)",
            rusqlite::params![message_id.as_slice(), peer_id.as_slice(), received_at_ms],
        )?;
        tx.commit()?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_send_and_dedup_receive() {
        let path =
            std::env::temp_dir().join(format!("shelltalk_store_{}.db", rand::random::<u64>()));
        let mut store = Store::open(&path).unwrap();
        let msg_id = [1u8; 16];
        let peer_id = [2u8; 32];

        store
            .record_send(&msg_id, &peer_id, b"enc", 100, 1, b"sess", b"env", 999)
            .unwrap();

        let rx_id = [3u8; 16];
        assert!(
            store
                .record_receive(&rx_id, &peer_id, b"enc2", 100, 105, 1, b"sess2")
                .unwrap()
        );
        // Duplicate receive must return false.
        assert!(
            !store
                .record_receive(&rx_id, &peer_id, b"enc2", 100, 106, 1, b"sess2")
                .unwrap()
        );

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn reopen_persists_and_rejects_newer_schema() {
        let path =
            std::env::temp_dir().join(format!("shelltalk_schema_{}.db", rand::random::<u64>()));
        {
            let _store = Store::open(&path).unwrap();
        }
        // Reopening existing DB succeeds.
        let store = Store::open(&path).unwrap();
        store
            .conn
            .execute("UPDATE schema_version SET version = 99", [])
            .unwrap();
        drop(store);

        // Opening a DB with newer schema version must fail.
        assert!(Store::open(&path).is_err());

        let _ = std::fs::remove_file(&path);
    }
}
