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
    },
    Advance {
        sequence: i64,
        version: u64,
        step: Step,
    },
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

async fn confirm(
    tx: &mut Transaction<'_, MySql>,
    key: &str,
    sequence: i64,
    origin: &Origin,
) -> Result<()> {
    let existing = current(tx, key).await?;
    ensure!(
        existing.is_some_and(|slot| slot.sequence == sequence && slot.origin == *origin),
        "the selected transfer is no longer active"
    );
    Ok(())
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
    if record.active() {
        let (scope, mode, _) =
            layout::private_owner(namespace).context("invalid transfer location")?;
        let address = key(scope, mode, record.session(), &stamp.kind)?;
        confirm(tx, &address, sequence, &stamp).await?;
        set(tx, address, None).await?;
    }
    Ok(())
}

impl Write {
    pub(super) async fn update_transfer(self, tx: &mut Transaction<'_, MySql>) -> Result<()> {
        let Self {
            namespace,
            session,
            mut origin,
            action,
        } = self;
        let (scope, mode, _) =
            layout::private_owner(&namespace).context("invalid transfer location")?;
        let info = origin
            .transfer
            .as_deref()
            .context("missing transfer details")?;
        ensure!(
            info.active() && info.session() == session,
            "invalid or closed transfer"
        );
        let address = key(scope, mode, &session, &origin.kind)?;
        let previous = encode(&namespace, origin.clone())?;
        match action {
            Action::Remember { .. } => bail!("a private note cannot act as a transfer"),
            Action::Offer { text } => {
                ensure!(
                    current(tx, &address).await?.is_none(),
                    "this transfer slot is already occupied"
                );
                let (other, capacity) = match info {
                    Transfer::Carried { holder, .. } => (holder, 8192),
                    Transfer::Held { recipient, .. } => (recipient, 256 * 1024),
                };
                ensure!(
                    !text.trim().is_empty() && text.len() <= capacity,
                    "invalid transfer size"
                );
                layout::check_transfer(tx, scope, mode, &origin.owner, other).await?;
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
            } => {
                versioned_state::compare(
                    tx,
                    &[(address.clone(), StateExpectation::Version(version))],
                )
                .await?;
                confirm(tx, &address, sequence, &origin).await?;
                let mut destination = namespace.clone();
                match (origin.transfer.as_deref_mut(), step) {
                    (Some(Transfer::Carried { holder, .. }), Step::Pass { holder: to }) => {
                        destination = layout::check_transfer(tx, scope, mode, holder, &to)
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
                        let location =
                            layout::check_transfer(tx, scope, mode, &origin.owner, recipient)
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
