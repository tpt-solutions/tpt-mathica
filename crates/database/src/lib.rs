//! Persistent knowledge base (spec 7.8): SQLite schema for theorems,
//! definitions, axioms, proofs, counterexamples, failed attempts, dependencies,
//! tags, notation, examples, and formalization metadata.
//!
//! The crate is intentionally storage-only: it does not depend on the parser or
//! kernel, so it can be used by any layer (CLI, LSP, conjecture engine) without
//! creating a dependency cycle. Higher layers serialize their AST/term forms to
//! text (or serde_json) before persisting.

use std::path::Path;

use rusqlite::params;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("object '{0}' already exists")]
    DuplicateName(String),
    #[error("object '{0}' not found")]
    NotFound(String),
}

/// The kind of mathematical object stored in the `objects` table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjectKind {
    Definition,
    Theorem,
    Conjecture,
    Axiom,
}

impl ObjectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ObjectKind::Definition => "definition",
            ObjectKind::Theorem => "theorem",
            ObjectKind::Conjecture => "conjecture",
            ObjectKind::Axiom => "axiom",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "definition" => Some(ObjectKind::Definition),
            "theorem" => Some(ObjectKind::Theorem),
            "conjecture" => Some(ObjectKind::Conjecture),
            "axiom" => Some(ObjectKind::Axiom),
            _ => None,
        }
    }
}

/// How a proof (or disproof) was produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProofMethod {
    Kernel,
    Atp,
    Automation,
    Human,
}

impl ProofMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            ProofMethod::Kernel => "kernel",
            ProofMethod::Atp => "atp",
            ProofMethod::Automation => "automation",
            ProofMethod::Human => "human",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "kernel" => Some(ProofMethod::Kernel),
            "atp" => Some(ProofMethod::Atp),
            "automation" => Some(ProofMethod::Automation),
            "human" => Some(ProofMethod::Human),
            _ => None,
        }
    }
}

/// A stored mathematical object (definition / theorem / conjecture / axiom).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object {
    pub id: i64,
    pub kind: ObjectKind,
    pub name: String,
    pub statement: String,
    pub body: Option<String>,
    pub source: String,
}

/// A proof or disproof attached to an object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    pub id: i64,
    pub object_id: i64,
    pub method: ProofMethod,
    pub proof_text: String,
    pub status: String,
}

/// A discovered counterexample to a conjecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counterexample {
    pub id: i64,
    pub conjecture_id: i64,
    pub bound: Option<i64>,
    pub example: String,
    pub explanation: Option<String>,
}

/// A failed attempt to prove (or disprove) an object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedAttempt {
    pub id: i64,
    pub object_id: i64,
    pub method: String,
    pub error_text: String,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS objects (
    id        INTEGER PRIMARY KEY,
    kind      TEXT NOT NULL,
    name      TEXT NOT NULL UNIQUE,
    statement TEXT NOT NULL,
    body      TEXT,
    source    TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE IF NOT EXISTS proofs (
    id         INTEGER PRIMARY KEY,
    object_id  INTEGER NOT NULL REFERENCES objects(id),
    method     TEXT NOT NULL,
    proof_text TEXT NOT NULL,
    status     TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS counterexamples (
    id           INTEGER PRIMARY KEY,
    conjecture_id INTEGER NOT NULL REFERENCES objects(id),
    bound        INTEGER,
    example      TEXT NOT NULL,
    explanation  TEXT
);
CREATE TABLE IF NOT EXISTS failed_attempts (
    id         INTEGER PRIMARY KEY,
    object_id  INTEGER NOT NULL REFERENCES objects(id),
    method     TEXT NOT NULL,
    error_text TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS dependencies (
    from_id INTEGER NOT NULL REFERENCES objects(id),
    to_id   INTEGER NOT NULL REFERENCES objects(id),
    kind    TEXT,
    PRIMARY KEY (from_id, to_id)
);
CREATE TABLE IF NOT EXISTS tags (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);
CREATE TABLE IF NOT EXISTS object_tags (
    object_id INTEGER NOT NULL REFERENCES objects(id),
    tag_id    INTEGER NOT NULL REFERENCES tags(id),
    PRIMARY KEY (object_id, tag_id)
);
CREATE TABLE IF NOT EXISTS notation (
    id        INTEGER PRIMARY KEY,
    symbol    TEXT NOT NULL UNIQUE,
    meaning   TEXT NOT NULL,
    precedence INTEGER
);
CREATE TABLE IF NOT EXISTS examples (
    id        INTEGER PRIMARY KEY,
    object_id INTEGER REFERENCES objects(id),
    body      TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE IF NOT EXISTS metadata (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_objects_name ON objects(name);
CREATE INDEX IF NOT EXISTS idx_proofs_object ON proofs(object_id);
CREATE INDEX IF NOT EXISTS idx_counterexamples_conj ON counterexamples(conjecture_id);
CREATE INDEX IF NOT EXISTS idx_failed_object ON failed_attempts(object_id);
CREATE INDEX IF NOT EXISTS idx_deps_from ON dependencies(from_id);
CREATE INDEX IF NOT EXISTS idx_deps_to ON dependencies(to_id);
";

/// Handle to the knowledge base.
pub struct Db {
    conn: rusqlite::Connection,
}

impl Db {
    /// Open (creating if necessary) a database at `path` and initialize the
    /// schema. Use `Db::in_memory` for tests / ephemeral sessions.
    pub fn open(path: &Path) -> Result<Self, DatabaseError> {
        let conn = rusqlite::Connection::open(path)?;
        let mut db = Db { conn };
        db.init()?;
        Ok(db)
    }

    /// Open an in-memory database with the schema initialized.
    pub fn in_memory() -> Result<Self, DatabaseError> {
        let conn = rusqlite::Connection::open_in_memory()?;
        let mut db = Db { conn };
        db.init()?;
        Ok(db)
    }

    /// Create all tables / indexes if they do not already exist.
    pub fn init(&mut self) -> Result<(), DatabaseError> {
        self.conn.execute_batch(SCHEMA)?;
        Ok(())
    }

    /// Insert a mathematical object. `body` is the proof term or definition body
    /// (absent for conjectures and axioms). Returns the new row id.
    pub fn insert_object(
        &self,
        kind: ObjectKind,
        name: &str,
        statement: &str,
        body: Option<&str>,
        source: &str,
    ) -> Result<i64, DatabaseError> {
        self.conn.execute(
            "INSERT INTO objects (kind, name, statement, body, source) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![kind.as_str(), name, statement, body, source],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Look up an object by name.
    pub fn get_object(&self, name: &str) -> Result<Option<Object>, DatabaseError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, kind, name, statement, body, source FROM objects WHERE name = ?1",
        )?;
        let mut rows = stmt.query(params![name])?;
        match rows.next()? {
            Some(row) => Ok(Some(row_to_object(row)?)),
            None => Ok(None),
        }
    }

    /// Return every stored object.
    pub fn list_objects(&self) -> Result<Vec<Object>, DatabaseError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, kind, name, statement, body, source FROM objects ORDER BY id")?;
        let rows = stmt.query_map([], |row| row_to_object(row))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Attach a proof / disproof to an object.
    pub fn insert_proof(
        &self,
        object_id: i64,
        method: ProofMethod,
        proof_text: &str,
        status: &str,
    ) -> Result<i64, DatabaseError> {
        self.conn.execute(
            "INSERT INTO proofs (object_id, method, proof_text, status) VALUES (?1, ?2, ?3, ?4)",
            params![object_id, method.as_str(), proof_text, status],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// List proofs for an object.
    pub fn proofs_for(&self, object_id: i64) -> Result<Vec<Proof>, DatabaseError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, object_id, method, proof_text, status FROM proofs WHERE object_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map(params![object_id], |row| {
            Ok(Proof {
                id: row.get(0)?,
                object_id: row.get(1)?,
                method: ProofMethod::from_str(&row.get::<_, String>(2)?)
                    .unwrap_or(ProofMethod::Human),
                proof_text: row.get(3)?,
                status: row.get(4)?,
            })
        })?;
        collect(rows)
    }

    /// Record a discovered counterexample. `example` is a textual assignment
    /// (e.g. "n = 0").
    pub fn insert_counterexample(
        &self,
        conjecture_id: i64,
        bound: Option<i64>,
        example: &str,
        explanation: Option<&str>,
    ) -> Result<i64, DatabaseError> {
        self.conn.execute(
            "INSERT INTO counterexamples (conjecture_id, bound, example, explanation) VALUES (?1, ?2, ?3, ?4)",
            params![conjecture_id, bound, example, explanation],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// List counterexamples for a conjecture.
    pub fn counterexamples_for(&self, conjecture_id: i64) -> Result<Vec<Counterexample>, DatabaseError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, conjecture_id, bound, example, explanation FROM counterexamples WHERE conjecture_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map(params![conjecture_id], |row| {
            Ok(Counterexample {
                id: row.get(0)?,
                conjecture_id: row.get(1)?,
                bound: row.get(2)?,
                example: row.get(3)?,
                explanation: row.get(4)?,
            })
        })?;
        collect(rows)
    }

    /// Record a failed proof attempt.
    pub fn insert_failed_attempt(
        &self,
        object_id: i64,
        method: &str,
        error_text: &str,
    ) -> Result<i64, DatabaseError> {
        self.conn.execute(
            "INSERT INTO failed_attempts (object_id, method, error_text) VALUES (?1, ?2, ?3)",
            params![object_id, method, error_text],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// List failed attempts for an object.
    pub fn failed_attempts_for(&self, object_id: i64) -> Result<Vec<FailedAttempt>, DatabaseError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, object_id, method, error_text FROM failed_attempts WHERE object_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map(params![object_id], |row| {
            Ok(FailedAttempt {
                id: row.get(0)?,
                object_id: row.get(1)?,
                method: row.get(2)?,
                error_text: row.get(3)?,
            })
        })?;
        collect(rows)
    }

    /// Record a dependency edge `from -> to` with an optional kind
    /// (uses / proves / refines).
    pub fn insert_dependency(
        &self,
        from_id: i64,
        to_id: i64,
        kind: Option<&str>,
    ) -> Result<(), DatabaseError> {
        self.conn.execute(
            "INSERT OR IGNORE INTO dependencies (from_id, to_id, kind) VALUES (?1, ?2, ?3)",
            params![from_id, to_id, kind],
        )?;
        Ok(())
    }

    /// Direct dependencies of an object (what it relies on).
    pub fn dependencies_of(&self, from_id: i64) -> Result<Vec<i64>, DatabaseError> {
        self.id_list(
            "SELECT to_id FROM dependencies WHERE from_id = ?1 ORDER BY to_id",
            from_id,
        )
    }

    /// Direct dependents of an object (what relies on it).
    pub fn dependents_of(&self, to_id: i64) -> Result<Vec<i64>, DatabaseError> {
        self.id_list(
            "SELECT from_id FROM dependencies WHERE to_id = ?1 ORDER BY from_id",
            to_id,
        )
    }

    fn id_list(&self, sql: &str, id: i64) -> Result<Vec<i64>, DatabaseError> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![id], |row| row.get::<_, i64>(0))?;
        collect(rows)
    }

    /// Create (or fetch) a tag and attach it to an object.
    pub fn tag_object(&self, object_id: i64, tag: &str) -> Result<(), DatabaseError> {
        self.conn
            .execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", params![tag])?;
        let tag_id: i64 =
            self.conn
                .query_row("SELECT id FROM tags WHERE name = ?1", params![tag], |r| {
                    r.get::<_, i64>(0)
                })?;
        self.conn.execute(
            "INSERT OR IGNORE INTO object_tags (object_id, tag_id) VALUES (?1, ?2)",
            params![object_id, tag_id],
        )?;
        Ok(())
    }

    /// Return the tag names attached to an object.
    pub fn tags_of(&self, object_id: i64) -> Result<Vec<String>, DatabaseError> {
        let mut stmt = self.conn.prepare(
            "SELECT t.name FROM tags t JOIN object_tags ot ON ot.tag_id = t.id WHERE ot.object_id = ?1 ORDER BY t.name",
        )?;
        let rows = stmt.query_map(params![object_id], |row| row.get::<_, String>(0))?;
        collect(rows)
    }

    /// Register a notation entry.
    pub fn insert_notation(
        &self,
        symbol: &str,
        meaning: &str,
        precedence: Option<i64>,
    ) -> Result<i64, DatabaseError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO notation (symbol, meaning, precedence) VALUES (?1, ?2, ?3)",
            params![symbol, meaning, precedence],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// List notation entries.
    pub fn list_notation(&self) -> Result<Vec<(String, String, Option<i64>)>, DatabaseError> {
        let mut stmt = self
            .conn
            .prepare("SELECT symbol, meaning, precedence FROM notation ORDER BY symbol")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        collect(rows)
    }

    /// Attach a worked example to an object.
    pub fn insert_example(
        &self,
        object_id: Option<i64>,
        body: &str,
    ) -> Result<i64, DatabaseError> {
        self.conn.execute(
            "INSERT INTO examples (object_id, body) VALUES (?1, ?2)",
            params![object_id, body],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Store an arbitrary key/value metadata entry.
    pub fn set_metadata(&self, key: &str, value: &str) -> Result<(), DatabaseError> {
        self.conn.execute(
            "INSERT INTO metadata (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Fetch a metadata value.
    pub fn get_metadata(&self, key: &str) -> Result<Option<String>, DatabaseError> {
        let mut stmt = self.conn.prepare("SELECT value FROM metadata WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        match rows.next()? {
            Some(row) => Ok(Some(row.get(0)?)),
            None => Ok(None),
        }
    }

    /// Store a structured value as JSON under a metadata key.
    pub fn set_metadata_json<T: Serialize>(
        &self,
        key: &str,
        value: &T,
    ) -> Result<(), DatabaseError> {
        let json = serde_json::to_string(value)?;
        self.set_metadata(key, &json)
    }
}

fn row_to_object(row: &rusqlite::Row) -> Result<Object, rusqlite::Error> {
    let kind: String = row.get(1)?;
    Ok(Object {
        id: row.get(0)?,
        kind: ObjectKind::from_str(&kind).unwrap_or(ObjectKind::Theorem),
        name: row.get(2)?,
        statement: row.get(3)?,
        body: row.get(4)?,
        source: row.get(5)?,
    })
}

fn collect<T, F>(rows: rusqlite::MappedRows<F>) -> Result<Vec<T>, DatabaseError>
where
    F: FnMut(&rusqlite::Row) -> Result<T, rusqlite::Error>,
{
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_initializes_in_memory() {
        let db = Db::in_memory().unwrap();
        assert!(db.list_objects().unwrap().is_empty());
    }

    #[test]
    fn insert_and_fetch_object() {
        let db = Db::in_memory().unwrap();
        let id = db
            .insert_object(
                ObjectKind::Theorem,
                "add_comm",
                "forall n m : nat, n + m = m + n",
                Some("fun n m => ..."),
                "theorem add_comm : forall n m : nat, n + m = m + n := ...",
            )
            .unwrap();
        let obj = db.get_object("add_comm").unwrap().unwrap();
        assert_eq!(obj.id, id);
        assert_eq!(obj.kind, ObjectKind::Theorem);
        assert_eq!(obj.statement, "forall n m : nat, n + m = m + n");
        assert_eq!(obj.body.as_deref(), Some("fun n m => ..."));
    }

    #[test]
    fn duplicate_name_rejected() {
        let db = Db::in_memory().unwrap();
        db.insert_object(ObjectKind::Axiom, "ext", "forall f g, f = g", None, "axiom ext")
            .unwrap();
        let err = db
            .insert_object(ObjectKind::Axiom, "ext", "again", None, "axiom ext")
            .unwrap_err();
        assert!(matches!(err, DatabaseError::Sqlite(_)));
    }

    #[test]
    fn proofs_counterexamples_and_failures() {
        let db = Db::in_memory().unwrap();
        let conj = db
            .insert_object(
                ObjectKind::Conjecture,
                "goldbach",
                "forall n, even n -> ...",
                None,
                "conjecture goldbach : ...",
            )
            .unwrap();
        db.insert_counterexample(conj, Some(100), "n = 4", Some("smallest even counterexample"))
            .unwrap();
        let ce = db.counterexamples_for(conj).unwrap();
        assert_eq!(ce.len(), 1);
        assert_eq!(ce[0].example, "n = 4");

        db.insert_failed_attempt(conj, "kernel", "stuck goal")
            .unwrap();
        assert_eq!(db.failed_attempts_for(conj).unwrap().len(), 1);

        db.insert_proof(conj, ProofMethod::Atp, "by vampire", "unchecked")
            .unwrap();
        assert_eq!(db.proofs_for(conj).unwrap().len(), 1);
    }

    #[test]
    fn dependencies_and_tags() {
        let db = Db::in_memory().unwrap();
        let a = db
            .insert_object(ObjectKind::Definition, "add", "nat -> nat -> nat", Some("..."), "def add")
            .unwrap();
        let b = db
            .insert_object(ObjectKind::Theorem, "add_comm", "forall n m, add n m = add m n", Some("..."), "thm")
            .unwrap();
        db.insert_dependency(b, a, Some("uses")).unwrap();
        assert_eq!(db.dependencies_of(b).unwrap(), vec![a]);
        assert_eq!(db.dependents_of(a).unwrap(), vec![b]);

        db.tag_object(b, "arithmetic").unwrap();
        db.tag_object(b, "core").unwrap();
        let tags = db.tags_of(b).unwrap();
        assert!(tags.contains(&"arithmetic".to_string()));
        assert!(tags.contains(&"core".to_string()));
    }

    #[test]
    fn notation_and_metadata() {
        let db = Db::in_memory().unwrap();
        db.insert_notation("+", "addition", Some(20)).unwrap();
        assert_eq!(db.list_notation().unwrap().len(), 1);

        db.set_metadata("version", "0.1.0").unwrap();
        assert_eq!(db.get_metadata("version").unwrap().as_deref(), Some("0.1.0"));

        db.set_metadata_json("stats", &vec!["a", "b"]).unwrap();
        let raw = db.get_metadata("stats").unwrap().unwrap();
        assert_eq!(raw, "[\"a\",\"b\"]");
    }
}
