//! Wording lives on one human-inspectable message, separate from its
//! payload-free active address. Recheck both while holding the writer.
use super::*;
use kuru_core::items::Transfer;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Remember {
        text: String,
    },
    Offer {
        text: String,
        route: Route,
    },
    Advance {
        sequence: i64,
        version: u64,
        step: Step,
        route: Route,
    },
}

/// In a composition the two peers can be stored under different members, and
/// the row moves between them. The selected mode names their slot throughout.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub mode: Mode,
    /// Where the peer that does not hold the row is stored.
    pub peer: Mode,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    Pass { holder: String },
    Release {},
    Deliver {},
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Slot {
    pub sequence: i64,
    pub origin: Origin,
}

pub(crate) fn key(scope: &str, mode: Mode, session: &str, name: &str) -> Result<String> {
    ensure!(
        scope.starts_with("project/") && kuru_core::visibility::identifier(name),
        "invalid project transfer"
    );
    session_identity("transfer session", session, 128)?;
    let key = format!(
        "{scope}/{mode}/transfer/{}",
        provenance::sha(&format!("{session}\n{name}"))
    );
    identifier("transfer key", &key, 1024)?;
    Ok(key)
}

async fn current(
    codec: &Values,
    tx: &mut Transaction<'_, MySql>,
    key: &str,
) -> Result<Option<Slot>> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value FROM state WHERE `key` = ? FOR UPDATE")
            .bind(key.as_bytes())
            .fetch_optional(Observed(tx))
            .await?;
    let Some(raw) = raw else {
        return Ok(None);
    };
    let raw = codec.read(Cell::State(key.as_bytes()), raw)?;
    ensure!(raw.len() <= MAX_ORIGIN, "oversized transfer marker");
    serde_json::from_str(&raw).context("invalid transfer marker")
}

async fn set(
    codec: &Values,
    tx: &mut Transaction<'_, MySql>,
    key: String,
    slot: Option<Slot>,
) -> Result<()> {
    let value = serde_json::to_string(&slot)?;
    ensure!(value.len() <= MAX_ORIGIN, "oversized transfer marker");
    versioned_state::upsert(codec, tx, true, vec![(key, value)]).await
}

async fn holds(
    codec: &Values,
    tx: &mut Transaction<'_, MySql>,
    key: &str,
    sequence: i64,
    origin: &Origin,
) -> Result<bool> {
    let existing = current(codec, tx, key).await?;
    Ok(existing.is_some_and(|slot| slot.sequence == sequence && slot.origin == *origin))
}

pub(in crate::store) async fn clear_selected(
    codec: &Values,
    tx: &mut Transaction<'_, MySql>,
    namespace: &str,
    sequence: i64,
) -> Result<()> {
    let raw:Option<Option<String>>=sqlx::query_scalar("SELECT item_origin FROM messages WHERE namespace = ? AND sequence = ? AND role = 'transfer' FOR UPDATE")
        .bind(namespace.as_bytes()).bind(sequence).fetch_optional(Observed(tx)).await?;
    let Some(raw) = raw else {
        return Ok(());
    };
    let stamp = origin(namespace, codec.optional(Cell::Origin(sequence), raw)?)?
        .context("missing transfer origin")?;
    let record = stamp
        .transfer
        .as_deref()
        .context("missing transfer state")?;
    if !record.active() {
        return Ok(());
    }
    let (scope, mode, _) = layout::private_owner(namespace).context("invalid transfer location")?;
    let home = key(scope, mode, record.session(), &stamp.kind)?;
    let name = home
        .rsplit_once('/')
        .context("invalid transfer location")?
        .1;
    // Usually the slot has this row's own mode. A composition's slot has the
    // composition's mode, which the row does not record.
    let prefix = format!("{scope}/");
    let suffix = format!("/transfer/{name}");
    let mut addresses = vec![home.clone()];
    if !holds(codec, tx, &home, sequence, &stamp).await? {
        let end =
            prefix_upper_bound(prefix.as_bytes()).context("transfer prefix has no upper bound")?;
        // Compare two hex digits per suffix byte. RIGHT on the raw key
        // would decode unrelated binary state as text.
        let found: Vec<Vec<u8>> = sqlx::query_scalar(
            "SELECT `key` FROM state WHERE `key` >= ? AND `key` < ? AND RIGHT(HEX(`key`), 2 * ?) = HEX(?)",
        )
        .bind(prefix.as_bytes())
        .bind(end)
        .bind(i64::try_from(suffix.len())?)
        .bind(suffix.as_bytes())
        .fetch_all(Observed(tx))
        .await?;
        addresses = found
            .into_iter()
            .map(String::from_utf8)
            .collect::<std::result::Result<_, _>>()?;
    }
    for address in addresses {
        if holds(codec, tx, &address, sequence, &stamp).await? {
            return set(codec, tx, address, None).await;
        }
    }
    bail!("the selected transfer is no longer active")
}

impl Write {
    pub(super) async fn update_transfer(
        self,
        codec: &Values,
        tx: &mut Transaction<'_, MySql>,
    ) -> Result<()> {
        let Self {
            namespace,
            session,
            mut origin,
            action,
        } = self;
        let (scope, home, _) =
            layout::private_owner(&namespace).context("invalid transfer location")?;
        let route = match action {
            Action::Remember { .. } => bail!("a private note cannot act as a transfer"),
            Action::Offer { route, .. } | Action::Advance { route, .. } => route,
        };
        let info = origin
            .transfer
            .as_deref()
            .context("missing transfer details")?;
        ensure!(
            info.active() && info.session() == session,
            "invalid or closed transfer"
        );
        let address = key(scope, route.mode, &session, &origin.kind)?;
        let previous = encode(&namespace, origin.clone())?;
        match action {
            Action::Remember { .. } => bail!("a private note cannot act as a transfer"),
            Action::Offer { text, .. } => {
                ensure!(
                    current(codec, tx, &address).await?.is_none(),
                    "this transfer slot is already occupied"
                );
                // The holder has a carried row. The author keeps a held one.
                let (author, other, capacity) = match info {
                    Transfer::Carried { holder, .. } => (route.peer, (home, holder.as_str()), 8192),
                    Transfer::Held { recipient, .. } => {
                        (home, (route.peer, recipient.as_str()), 256 * 1024)
                    }
                };
                ensure!(
                    !text.trim().is_empty() && text.len() <= capacity,
                    "invalid transfer size"
                );
                layout::check_transfer(codec, tx, scope, (author, &origin.owner), other).await?;
                let sequence = MessageInsert {
                    session: Some(&session),
                    origin: Some(&previous),
                    ..MessageInsert::new(&namespace, "transfer", &text)
                }
                .insert(codec, tx)
                .await?;
                ensure!(sequence > 0, "missing transfer sequence");
                set(codec, tx, address, Some(Slot { sequence, origin })).await
            }
            Action::Advance {
                sequence,
                version,
                step,
                ..
            } => {
                versioned_state::compare(
                    tx,
                    &[(address.clone(), StateExpectation::Version(version))],
                )
                .await?;
                ensure!(
                    holds(codec, tx, &address, sequence, &origin).await?,
                    "the selected transfer is no longer active"
                );
                // A fresh seal of the expected metadata has a different nonce.
                // Compare the selected before-image, then retain its exact wire
                // bytes for the guarded update in the same transaction.
                let previous = if codec.sealed() {
                    let raw: String = sqlx::query_scalar(
                        "SELECT item_origin FROM messages WHERE namespace=? AND sequence=?
                         AND session_id=? AND role='transfer' FOR UPDATE",
                    )
                    .bind(namespace.as_bytes())
                    .bind(sequence)
                    .bind(session.as_bytes())
                    .fetch_one(Observed(tx))
                    .await?;
                    ensure!(
                        codec.read(Cell::Origin(sequence), raw.clone())? == previous,
                        "the selected transfer has changed"
                    );
                    raw
                } else {
                    previous
                };
                let mut destination = namespace.clone();
                match (origin.transfer.as_deref_mut(), step) {
                    (Some(Transfer::Carried { holder, .. }), Step::Pass { holder: to }) => {
                        destination = layout::check_transfer(
                            codec,
                            tx,
                            scope,
                            (home, holder),
                            (route.peer, &to),
                        )
                        .await?
                        .notes;
                        *holder = to;
                    }
                    (Some(Transfer::Carried { released, .. }), Step::Release {}) => {
                        *released = true
                    }
                    (
                        Some(Transfer::Held {
                            recipient,
                            delivered,
                            ..
                        }),
                        Step::Deliver {},
                    ) => {
                        let location = layout::check_transfer(
                            codec,
                            tx,
                            scope,
                            (home, &origin.owner),
                            (route.peer, recipient),
                        )
                        .await?;
                        // Allocate a fresh sequence in the actual conversation.
                        // Reusing an older outbox sequence could put a new
                        // delivery behind the recipient's compaction cursor.
                        if codec.sealed() {
                            // The target has its own sequence and therefore its own address.
                            let raw: String = sqlx::query_scalar(
                                "SELECT content FROM messages WHERE namespace=? AND sequence=?
                                 AND session_id=? AND role='transfer' AND content_format='text-v1'
                                 AND BINARY item_origin=BINARY ? FOR UPDATE",
                            )
                            .bind(namespace.as_bytes())
                            .bind(sequence)
                            .bind(session.as_bytes())
                            .bind(&previous)
                            .fetch_one(Observed(tx))
                            .await?;
                            let content = codec.read(Cell::Message(sequence), raw)?;
                            MessageInsert {
                                session: Some(&session),
                                ..MessageInsert::new(&location.history, "user", &content)
                            }
                            .insert(codec, tx)
                            .await?;
                        } else {
                            let inserted=sqlx::query("INSERT INTO messages (namespace,session_id,role,content)
                            SELECT ?,session_id,'user',content FROM messages WHERE namespace=? AND sequence=? AND session_id=?
                            AND role='transfer' AND content_format='text-v1' AND BINARY item_origin=BINARY ?")
                            .bind(location.history.as_bytes()).bind(namespace.as_bytes()).bind(sequence)
                            .bind(session.as_bytes()).bind(&previous).execute(Observed(tx)).await?;
                            ensure!(
                                inserted.rows_affected() == 1,
                                "held message is no longer available"
                            );
                        }
                        *delivered = true;
                    }
                    _ => bail!("operation does not match the current transfer"),
                }
                let next = encode(&destination, origin.clone())?;
                let changed=sqlx::query("UPDATE messages SET namespace=?, item_origin=? WHERE namespace=? AND sequence=? AND session_id=?
                            AND role='transfer' AND BINARY item_origin=BINARY ?")
                    .bind(destination.as_bytes())
                    .bind(codec.write(Cell::Origin(sequence), &next)?)
                    .bind(namespace.as_bytes()).bind(sequence)
                    .bind(session.as_bytes()).bind(previous).execute(Observed(tx)).await?;
                ensure!(
                    changed.rows_affected() == 1,
                    "the selected transfer has changed"
                );
                let active = origin.transfer.as_deref().is_some_and(Transfer::active);
                set(
                    codec,
                    tx,
                    address,
                    active.then_some(Slot { sequence, origin }),
                )
                .await
            }
        }
    }
}
