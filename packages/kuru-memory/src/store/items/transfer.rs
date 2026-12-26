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

async fn current(tx: &mut Transaction<'_, MySql>, key: &str) -> Result<Option<Slot>> {
    let raw: Option<String> =
        sqlx::query_scalar("SELECT value FROM state WHERE `key` = ? FOR UPDATE")
            .bind(key.as_bytes())
            .fetch_optional(Observed(tx))
            .await?;
    let Some(raw) = raw else {
        return Ok(None);
    };
    ensure!(raw.len() <= MAX_ORIGIN, "oversized transfer marker");
    serde_json::from_str(&raw).context("invalid transfer marker")
}

async fn set(tx: &mut Transaction<'_, MySql>, key: String, slot: Option<Slot>) -> Result<()> {
    let value = serde_json::to_string(&slot)?;
    ensure!(value.len() <= MAX_ORIGIN, "oversized transfer marker");
    versioned_state::upsert(tx, true, vec![(key, value)]).await
}

async fn holds(
    tx: &mut Transaction<'_, MySql>,
    key: &str,
    sequence: i64,
    origin: &Origin,
) -> Result<bool> {
    let existing = current(tx, key).await?;
    Ok(existing.is_some_and(|slot| slot.sequence == sequence && slot.origin == *origin))
}

pub(in crate::store) async fn clear_selected(
    tx: &mut Transaction<'_, MySql>,
    namespace: &str,
    sequence: i64,
) -> Result<()> {
    let raw:Option<Option<String>>=sqlx::query_scalar("SELECT item_origin FROM messages WHERE namespace = ? AND sequence = ? AND role = 'transfer' FOR UPDATE")
        .bind(namespace.as_bytes()).bind(sequence).fetch_optional(Observed(tx)).await?;
    let Some(raw) = raw else {
        return Ok(());
    };
    let stamp = origin(namespace, raw)?.context("missing transfer origin")?;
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
    if !holds(tx, &home, sequence, &stamp).await? {
        let found: Vec<Vec<u8>> = sqlx::query_scalar(
            "SELECT `key` FROM state WHERE LEFT(`key`, ?) = ? AND RIGHT(`key`, ?) = ?",
        )
        .bind(i64::try_from(prefix.len())?)
        .bind(prefix.as_bytes())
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
        if holds(tx, &address, sequence, &stamp).await? {
            return set(tx, address, None).await;
        }
    }
    bail!("the selected transfer is no longer active")
}

impl Write {
    pub(super) async fn update_transfer(self, tx: &mut Transaction<'_, MySql>) -> Result<()> {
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
                    current(tx, &address).await?.is_none(),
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
                layout::check_transfer(tx, scope, (author, &origin.owner), other).await?;
                let result=sqlx::query("INSERT INTO messages (namespace,session_id,role,content,item_origin) VALUES (?,?,'transfer',?,?)")
                    .bind(namespace.as_bytes()).bind(session.as_bytes()).bind(text).bind(previous)
                    .execute(Observed(tx)).await?;
                let sequence = i64::try_from(result.last_insert_id())?;
                ensure!(sequence > 0, "missing transfer sequence");
                set(tx, address, Some(Slot { sequence, origin })).await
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
                    holds(tx, &address, sequence, &origin).await?,
                    "the selected transfer is no longer active"
                );
                let mut destination = namespace.clone();
                match (origin.transfer.as_deref_mut(), step) {
                    (Some(Transfer::Carried { holder, .. }), Step::Pass { holder: to }) => {
                        destination =
                            layout::check_transfer(tx, scope, (home, holder), (route.peer, &to))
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
                            tx,
                            scope,
                            (home, &origin.owner),
                            (route.peer, recipient),
                        )
                        .await?;
                        // Allocate a fresh sequence in the actual conversation.
                        // Reusing an older outbox sequence could put a new
                        // delivery behind the recipient's compaction cursor.
                        let inserted=sqlx::query("INSERT INTO messages (namespace,session_id,role,content)
                            SELECT ?,session_id,'user',content FROM messages WHERE namespace=? AND sequence=? AND session_id=?
                            AND role='transfer' AND content_format='text-v1' AND BINARY item_origin=BINARY ?")
                            .bind(location.history.as_bytes()).bind(namespace.as_bytes()).bind(sequence)
                            .bind(session.as_bytes()).bind(&previous).execute(Observed(tx)).await?;
                        ensure!(
                            inserted.rows_affected() == 1,
                            "held message is no longer available"
                        );
                        *delivered = true;
                    }
                    _ => bail!("operation does not match the current transfer"),
                }
                let next = encode(&destination, origin.clone())?;
                let changed=sqlx::query("UPDATE messages SET namespace=?, item_origin=? WHERE namespace=? AND sequence=? AND session_id=?
                            AND role='transfer' AND BINARY item_origin=BINARY ?")
                    .bind(destination.as_bytes()).bind(next).bind(namespace.as_bytes()).bind(sequence)
                    .bind(session.as_bytes()).bind(previous).execute(Observed(tx)).await?;
                ensure!(
                    changed.rows_affected() == 1,
                    "the selected transfer has changed"
                );
                let active = origin.transfer.as_deref().is_some_and(Transfer::active);
                set(tx, address, active.then_some(Slot { sequence, origin })).await
            }
        }
    }
}
