//! A message's associated address is the engine-assigned sequence. Reserve
//! it with an empty value on sealed stores and finish the row in the same
//! transaction. Plain writes continue to use a single INSERT.
use super::*;

pub(super) struct MessageInsert<'a> {
    pub(super) namespace: &'a str,
    pub(super) role: &'a str,
    pub(super) content: &'a str,
    pub(super) session: Option<&'a str>,
    pub(super) format: Option<&'a str>,
    pub(super) turn: Option<&'a str>,
    pub(super) origin: Option<&'a str>,
    pub(super) derived: Option<&'a str>,
    pub(super) continuation: Option<&'a str>,
}

impl<'a> MessageInsert<'a> {
    pub(super) fn new(namespace: &'a str, role: &'a str, content: &'a str) -> Self {
        Self {
            namespace,
            role,
            content,
            session: None,
            format: None,
            turn: None,
            origin: None,
            derived: None,
            continuation: None,
        }
    }

    pub(super) fn attributed(mut self, store: &'a MemoryStore, session: Option<&'a str>) -> Self {
        self.session = session;
        self.turn = session.and_then(|id| store.origin_turn(self.namespace, id, self.role));
        self
    }

    pub(super) async fn insert(self, codec: &Values, tx: &mut MySqlConnection) -> Result<i64> {
        // Omit absent columns. Older candidate and imported views may predate them.
        let mut query = sqlx::QueryBuilder::<sqlx::MySql>::new(
            "INSERT INTO messages (namespace, role, content",
        );
        if self.session.is_some() {
            query.push(", session_id");
        }
        if self.format.is_some() {
            query.push(", content_format");
        }
        if self.turn.is_some() {
            query.push(", origin_turn");
        }
        let direct = !codec.sealed();
        if direct && self.origin.is_some() {
            query.push(", item_origin");
        }
        if direct && self.derived.is_some() {
            query.push(", derived");
        }
        if direct && self.continuation.is_some() {
            query.push(", continuation");
        }
        query.push(") VALUES (");
        let mut values = query.separated(", ");
        values
            .push_bind(self.namespace.as_bytes())
            .push_bind(self.role.as_bytes())
            .push_bind(if direct { self.content } else { "" });
        if let Some(session) = self.session {
            values.push_bind(session.as_bytes());
        }
        if let Some(format) = self.format {
            values.push_bind(format);
        }
        if let Some(turn) = self.turn {
            values.push_bind(turn.as_bytes());
        }
        if direct {
            if let Some(origin) = self.origin {
                values.push_bind(origin);
            }
            if let Some(derived) = self.derived {
                values.push_bind(derived);
            }
            if let Some(continuation) = self.continuation {
                values.push_bind(continuation);
            }
        }
        values.push_unseparated(")");
        let inserted = query.build().execute(Observed(tx)).await?;
        let sequence = i64::try_from(inserted.last_insert_id())?;
        if !direct {
            ensure!(sequence > 0, "memory insert lacks its assigned sequence");
            let mut update =
                sqlx::QueryBuilder::<sqlx::MySql>::new("UPDATE messages SET content = ");
            update.push_bind(codec.write(Cell::Message(sequence), self.content)?);
            if let Some(origin) = self.origin {
                update
                    .push(", item_origin = ")
                    .push_bind(codec.write(Cell::Origin(sequence), origin)?);
            }
            if let Some(derived) = self.derived {
                update
                    .push(", derived = ")
                    .push_bind(codec.write(Cell::Derived(sequence), derived)?);
            }
            if let Some(continuation) = self.continuation {
                update
                    .push(", continuation = ")
                    .push_bind(codec.write(Cell::Continuation(sequence), continuation)?);
            }
            let result = update
                .push(" WHERE sequence = ")
                .push_bind(sequence)
                .push(" AND namespace = ")
                .push_bind(self.namespace.as_bytes())
                .push(" AND content = ''")
                .build()
                .execute(Observed(tx))
                .await?;
            ensure!(
                result.rows_affected() == 1,
                "memory insert lost its assigned row"
            );
        }
        Ok(sequence)
    }
}
