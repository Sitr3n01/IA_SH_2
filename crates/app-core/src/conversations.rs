//! Histórico das conversas, num SQLite próprio (`conversas.db`).
//!
//! **Segurança:** as conversas nunca ficam no `memoria.db`. A ponte MCP (`apps/central-mcp`) só
//! alcança a memória que o dono cadastrou, jamais o histórico. Por isso [`ConversationStore::open`]
//! recusa qualquer caminho cujo arquivo se chame `memoria.db`.
//!
//! A API é síncrona. Quem chama a partir do tokio deve usar `spawn_blocking`. O store é
//! `Send + Sync` (uma conexão atrás de um `Mutex`) e fica atrás de um `Arc`.
//!
//! Só texto: eventos de ferramenta, permissões e raciocínio não são guardados.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, bail};
use rusqlite::{Connection, OptionalExtension, params};

/// Tamanho máximo do id da conversa, em bytes.
pub const MAX_ID_LEN: usize = 128;

const SCHEMA_VERSION: i64 = 1;

const MIGRATION_V1: &str = "
CREATE TABLE conversations (
    id         TEXT PRIMARY KEY,
    title      TEXT NOT NULL,
    mode       TEXT NOT NULL CHECK (mode IN ('chat', 'agent')),
    engine     TEXT,
    model      TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
CREATE INDEX conversations_updated ON conversations (updated_at DESC);
CREATE TABLE messages (
    conversation_id TEXT NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    seq             INTEGER NOT NULL,
    role            TEXT NOT NULL CHECK (role IN ('user', 'assistant')),
    content         TEXT NOT NULL,
    created_at      INTEGER NOT NULL,
    PRIMARY KEY (conversation_id, seq)
);
";

/// Modo em que a conversa acontece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConversationMode {
    Chat,
    Agent,
}

impl ConversationMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Agent => "agent",
        }
    }

    fn parse(s: &str) -> Result<Self> {
        match s {
            "chat" => Ok(Self::Chat),
            "agent" => Ok(Self::Agent),
            outro => bail!("Modo de conversa desconhecido no banco: {outro}."),
        }
    }
}

/// Quem escreveu a mensagem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageRole {
    User,
    Assistant,
}

impl MessageRole {
    fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }

    fn parse(s: &str) -> Result<Self> {
        match s {
            "user" => Ok(Self::User),
            "assistant" => Ok(Self::Assistant),
            outro => bail!("Papel de mensagem desconhecido no banco: {outro}."),
        }
    }
}

/// Dados para criar uma conversa. O id vem de quem chama (a UI).
#[derive(Clone, Debug)]
pub struct NewConversation {
    pub id: String,
    pub title: String,
    pub mode: ConversationMode,
    /// Id do motor (modo agente).
    pub engine: Option<String>,
    pub model: Option<String>,
}

/// Uma conversa, sem as mensagens. Os tempos são em milissegundos Unix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub mode: ConversationMode,
    pub engine: Option<String>,
    pub model: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Uma mensagem de texto. `seq` começa em 1 e cresce de um em um dentro da conversa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredMessage {
    pub seq: i64,
    pub role: MessageRole,
    pub content: String,
    pub created_at: i64,
}

/// Conversa com as mensagens em ordem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationWithMessages {
    pub conversation: Conversation,
    pub messages: Vec<StoredMessage>,
}

/// Banco das conversas.
pub struct ConversationStore {
    conn: Mutex<Connection>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn validate_id(id: &str) -> Result<()> {
    if id.trim().is_empty() {
        bail!("O id da conversa não pode ser vazio.");
    }
    if id.len() > MAX_ID_LEN {
        bail!("O id da conversa passa de {MAX_ID_LEN} bytes.");
    }
    Ok(())
}

fn row_to_conversation(row: &rusqlite::Row<'_>) -> rusqlite::Result<(Conversation, String)> {
    let mode: String = row.get(2)?;
    Ok((
        Conversation {
            id: row.get(0)?,
            title: row.get(1)?,
            mode: ConversationMode::Chat,
            engine: row.get(3)?,
            model: row.get(4)?,
            created_at: row.get(5)?,
            updated_at: row.get(6)?,
        },
        mode,
    ))
}

fn finish(parts: (Conversation, String)) -> Result<Conversation> {
    let (mut c, mode) = parts;
    c.mode = ConversationMode::parse(&mode)?;
    Ok(c)
}

const CONVERSATION_COLS: &str = "id, title, mode, engine, model, created_at, updated_at";

impl ConversationStore {
    /// Caminho padrão: `%APPDATA%\IA_SH_2\conversas.db`, ao lado do `settings.toml`.
    pub fn default_path() -> Option<PathBuf> {
        std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("IA_SH_2").join("conversas.db"))
    }

    /// Abre o banco no caminho padrão.
    pub fn open_default() -> Result<Self> {
        let path = Self::default_path().ok_or_else(|| anyhow!("APPDATA não está definido."))?;
        Self::open(path)
    }

    /// Abre (ou cria) o banco e aplica as migrações. Recusa um arquivo chamado `memoria.db`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.eq_ignore_ascii_case("memoria.db") {
            bail!("As conversas não podem ficar no memoria.db.");
        }
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)
                .with_context(|| format!("Não consegui criar {}.", dir.display()))?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("Não consegui abrir {}.", path.display()))?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON;")?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            bail!("O conversas.db é de uma versão mais nova do app (esquema {version}).");
        }
        if version < 1 {
            conn.execute_batch(&format!(
                "BEGIN; {MIGRATION_V1} PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;"
            ))
            .context("Falha ao criar o esquema das conversas.")?;
        }
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Cria a conversa. Erro se o id já existe.
    pub fn create(&self, new: &NewConversation) -> Result<Conversation> {
        validate_id(&new.id)?;
        let now = now_ms();
        let conn = self.lock();
        conn.execute(
            "INSERT INTO conversations (id, title, mode, engine, model, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![
                new.id,
                new.title,
                new.mode.as_str(),
                new.engine,
                new.model,
                now
            ],
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(f, _)
                if f.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                anyhow!("Já existe uma conversa com o id {}.", new.id)
            }
            outro => anyhow!(outro).context("Falha ao criar a conversa."),
        })?;
        Ok(Conversation {
            id: new.id.clone(),
            title: new.title.clone(),
            mode: new.mode,
            engine: new.engine.clone(),
            model: new.model.clone(),
            created_at: now,
            updated_at: now,
        })
    }

    /// Acrescenta uma mensagem ao fim e atualiza o `updated_at`. Erro se a conversa não existe.
    pub fn append_message(
        &self,
        conversation_id: &str,
        role: MessageRole,
        content: &str,
    ) -> Result<StoredMessage> {
        validate_id(conversation_id)?;
        let now = now_ms();
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let exists = tx
            .query_row(
                "SELECT 1 FROM conversations WHERE id = ?1",
                [conversation_id],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !exists {
            bail!("A conversa {conversation_id} não existe.");
        }
        let seq: i64 = tx.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE conversation_id = ?1",
            [conversation_id],
            |r| r.get(0),
        )?;
        tx.execute(
            "INSERT INTO messages (conversation_id, seq, role, content, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![conversation_id, seq, role.as_str(), content, now],
        )?;
        tx.execute(
            "UPDATE conversations SET updated_at = ?2 WHERE id = ?1",
            params![conversation_id, now],
        )?;
        tx.commit()?;
        Ok(StoredMessage {
            seq,
            role,
            content: content.to_owned(),
            created_at: now,
        })
    }

    /// Conversas mais recentes primeiro (por `updated_at`), até `limit`.
    pub fn list_recent(&self, limit: usize) -> Result<Vec<Conversation>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(&format!(
            "SELECT {CONVERSATION_COLS} FROM conversations
             ORDER BY updated_at DESC, rowid DESC LIMIT ?1"
        ))?;
        let rows = stmt.query_map([limit as i64], row_to_conversation)?;
        rows.map(|r| finish(r?)).collect()
    }

    /// Lê a conversa com as mensagens em ordem. `None` se não existe.
    pub fn get(&self, id: &str) -> Result<Option<ConversationWithMessages>> {
        let conn = self.lock();
        let Some(parts) = conn
            .query_row(
                &format!("SELECT {CONVERSATION_COLS} FROM conversations WHERE id = ?1"),
                [id],
                row_to_conversation,
            )
            .optional()?
        else {
            return Ok(None);
        };
        let conversation = finish(parts)?;
        let mut stmt = conn.prepare(
            "SELECT seq, role, content, created_at FROM messages
             WHERE conversation_id = ?1 ORDER BY seq",
        )?;
        let rows = stmt.query_map([id], |r| {
            Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?))
        })?;
        let mut messages = Vec::new();
        for row in rows {
            let (seq, role, content, created_at) = row?;
            messages.push(StoredMessage {
                seq,
                role: MessageRole::parse(&role)?,
                content,
                created_at,
            });
        }
        Ok(Some(ConversationWithMessages {
            conversation,
            messages,
        }))
    }

    /// Troca o título. Não mexe no `updated_at`. Erro se a conversa não existe.
    pub fn rename(&self, id: &str, title: &str) -> Result<()> {
        let n = self.lock().execute(
            "UPDATE conversations SET title = ?2 WHERE id = ?1",
            params![id, title],
        )?;
        if n == 0 {
            bail!("A conversa {id} não existe.");
        }
        Ok(())
    }

    /// Apaga a conversa e as mensagens. Devolve `false`, sem erro, se ela não existia.
    pub fn delete(&self, id: &str) -> Result<bool> {
        let n = self
            .lock()
            .execute("DELETE FROM conversations WHERE id = ?1", [id])?;
        Ok(n > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_conv(id: &str) -> NewConversation {
        NewConversation {
            id: id.into(),
            title: format!("Conversa {id}"),
            mode: ConversationMode::Chat,
            engine: None,
            model: Some("m1".into()),
        }
    }

    fn open_tmp() -> (tempfile::TempDir, PathBuf, ConversationStore) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("conversas.db");
        let store = ConversationStore::open(&path).unwrap();
        (dir, path, store)
    }

    #[test]
    fn roundtrip_survives_reopen() {
        let (_d, path, store) = open_tmp();
        let mut n = new_conv("a");
        n.mode = ConversationMode::Agent;
        n.engine = Some("opencode".into());
        let created = store.create(&n).unwrap();
        store.append_message("a", MessageRole::User, "oi").unwrap();
        store
            .append_message("a", MessageRole::Assistant, "olá")
            .unwrap();
        drop(store);

        let store = ConversationStore::open(&path).unwrap();
        let got = store.get("a").unwrap().unwrap();
        assert_eq!(got.conversation.mode, ConversationMode::Agent);
        assert_eq!(got.conversation.engine.as_deref(), Some("opencode"));
        assert_eq!(got.conversation.model.as_deref(), Some("m1"));
        assert_eq!(got.conversation.created_at, created.created_at);
        assert_eq!(got.messages.len(), 2);
        assert_eq!(got.messages[0].role, MessageRole::User);
        assert_eq!(got.messages[1].content, "olá");
        assert!(store.get("zzz").unwrap().is_none());
    }

    #[test]
    fn seq_grows_and_messages_are_ordered() {
        let (_d, _p, store) = open_tmp();
        store.create(&new_conv("a")).unwrap();
        for i in 0..5 {
            let m = store
                .append_message("a", MessageRole::User, &format!("m{i}"))
                .unwrap();
            assert_eq!(m.seq, i + 1);
        }
        let got = store.get("a").unwrap().unwrap();
        let seqs: Vec<_> = got.messages.iter().map(|m| m.seq).collect();
        assert_eq!(seqs, [1, 2, 3, 4, 5]);
        assert_eq!(got.messages[4].content, "m4");
    }

    #[test]
    fn recent_order_and_limit() {
        let (_d, _p, store) = open_tmp();
        for id in ["a", "b", "c"] {
            store.create(&new_conv(id)).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        // "a" recebe mensagem por último e vira a mais recente.
        store.append_message("a", MessageRole::User, "x").unwrap();
        let ids: Vec<_> = store
            .list_recent(10)
            .unwrap()
            .into_iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, ["a", "c", "b"]);
        assert_eq!(store.list_recent(2).unwrap().len(), 2);
        assert!(store.list_recent(0).unwrap().is_empty());
    }

    #[test]
    fn rename_works_and_fails_for_missing() {
        let (_d, _p, store) = open_tmp();
        store.create(&new_conv("a")).unwrap();
        store.rename("a", "Novo").unwrap();
        assert_eq!(store.get("a").unwrap().unwrap().conversation.title, "Novo");
        assert!(store.rename("nada", "x").is_err());
    }

    #[test]
    fn delete_removes_rows_and_is_idempotent() {
        let (_d, path, store) = open_tmp();
        store.create(&new_conv("a")).unwrap();
        store.create(&new_conv("b")).unwrap();
        store.append_message("a", MessageRole::User, "x").unwrap();
        store.append_message("b", MessageRole::User, "y").unwrap();
        assert!(store.delete("a").unwrap());
        assert!(!store.delete("a").unwrap());
        assert!(!store.delete("nunca-existiu").unwrap());

        let raw = Connection::open(&path).unwrap();
        let count = |sql: &str| -> i64 { raw.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(
            count("SELECT COUNT(*) FROM conversations WHERE id = 'a'"),
            0
        );
        assert_eq!(
            count("SELECT COUNT(*) FROM messages WHERE conversation_id = 'a'"),
            0
        );
        assert_eq!(count("SELECT COUNT(*) FROM messages"), 1);
    }

    #[test]
    fn secure_delete_is_on() {
        let (_d, _p, store) = open_tmp();
        let v: i64 = store
            .lock()
            .query_row("PRAGMA secure_delete", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, 1);
    }

    #[test]
    fn invalid_ids_are_rejected() {
        let (_d, _p, store) = open_tmp();
        assert!(store.create(&new_conv("")).is_err());
        assert!(store.create(&new_conv("   ")).is_err());
        assert!(
            store
                .create(&new_conv(&"x".repeat(MAX_ID_LEN + 1)))
                .is_err()
        );
        assert!(store.create(&new_conv(&"x".repeat(MAX_ID_LEN))).is_ok());
    }

    #[test]
    fn duplicate_id_is_an_error() {
        let (_d, _p, store) = open_tmp();
        store.create(&new_conv("a")).unwrap();
        assert!(store.create(&new_conv("a")).is_err());
    }

    #[test]
    fn message_in_missing_conversation_fails() {
        let (_d, _p, store) = open_tmp();
        let err = store
            .append_message("nada", MessageRole::User, "x")
            .unwrap_err();
        assert!(err.to_string().contains("não existe"));
    }

    #[test]
    fn refuses_memoria_db() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("memoria.db");
        assert!(ConversationStore::open(&path).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn default_path_ends_with_conversas_db() {
        if std::env::var_os("APPDATA").is_none() {
            return;
        }
        let p = ConversationStore::default_path().unwrap();
        assert!(p.ends_with(Path::new("IA_SH_2").join("conversas.db")));
    }

    #[test]
    fn store_is_send_and_sync() {
        fn assert_both<T: Send + Sync>() {}
        assert_both::<ConversationStore>();
    }
}
