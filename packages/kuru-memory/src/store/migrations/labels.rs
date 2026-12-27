//! Schemas 7–14 hold 1024 characters of label. When an old catalog
//! must be sealed, place the rest of its ASCII frame before the optional
//! encrypted prefix. Schema 15 rejoins the exact frame under the wider
//! column. Neither half is ever used without authenticating the whole.
use super::*;

const WIDTH: usize = 1024;
const CONTINUED: &str = "+label:"; // outside the URL-safe frame alphabet

impl Values {
    pub(crate) fn old_catalog(
        &self,
        id: &str,
        label: &str,
        legacy: Option<String>,
    ) -> Result<(String, Option<String>)> {
        let mut stored = self.write(Cell::Label(id), label)?.into_owned();
        let mut prefix = legacy
            .map(|value| self.write_owned(Cell::Legacy(id), value))
            .transpose()?;
        if self.sealed() && stored.len() > WIDTH {
            let tail = stored.split_off(WIDTH);
            prefix = Some(format!(
                "{CONTINUED}{tail}\n{}",
                prefix.as_deref().unwrap_or_default()
            ));
        }
        Ok((stored, prefix))
    }

    pub(crate) fn catalog(
        &self,
        id: &str,
        mut label: String,
        legacy: Option<String>,
    ) -> Result<(String, Option<String>)> {
        let mut legacy = legacy;
        if self.sealed()
            && let Some(rest) = legacy.as_deref().and_then(|p| p.strip_prefix(CONTINUED))
        {
            let (tail, prefix) = rest
                .split_once('\n')
                .context("damaged historical session label")?;
            ensure!(
                !tail.is_empty() && label.len() == WIDTH,
                "invalid historical label span"
            );
            label.push_str(tail);
            legacy = (!prefix.is_empty()).then(|| prefix.to_owned());
        }
        Ok((
            self.read(Cell::Label(id), label)?,
            self.optional(Cell::Legacy(id), legacy)?,
        ))
    }
}

pub(super) async fn widen(codec: &Values, connection: &mut MySqlConnection) -> Result<()> {
    if !codec.sealed() {
        return Ok(());
    }
    let mut after = Vec::new();
    loop {
        let page = bounded_query(
            sqlx::query(
                "SELECT session_id,label,legacy_prefix FROM session_catalog
             WHERE session_id>? AND legacy_prefix LIKE '+label:%' ORDER BY session_id LIMIT 64",
            )
            .bind(&after)
            .fetch_all(&mut *connection),
        )
        .await?;
        if page.is_empty() {
            return Ok(());
        }
        for row in page {
            after = row.try_get("session_id")?;
            let id = std::str::from_utf8(&after)?;
            let (label, prefix) =
                codec.catalog(id, row.try_get("label")?, row.try_get("legacy_prefix")?)?;
            super::super::bounded_session_label("legacy label", &label)?;
            let change = bounded_query(
                sqlx::query(
                    "UPDATE session_catalog SET label = ?,legacy_prefix = ? WHERE session_id=?",
                )
                .bind(codec.write(Cell::Label(id), &label)?)
                .bind(
                    prefix
                        .map(|p| codec.write_owned(Cell::Legacy(id), p))
                        .transpose()?,
                )
                .bind(&after)
                .execute(&mut *connection),
            )
            .await?;
            ensure!(change.rows_affected() == 1, "lost historical session label");
        }
    }
}
