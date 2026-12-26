//! The actor receives only rows admitted for this turn. Human continuations,
//! store revisions and counts of withheld records never cross this boundary.
use super::*;
use crate::{
    ProfileEntry, ProfileValue,
    store::profile::{Change, Query},
};

pub struct ActorProfile {
    pub entries: Vec<ProfileEntry>,
    pub total: u64,
}

impl ActorMemory {
    pub async fn profile_entries(&self, access: &PersonalAccess) -> Result<ActorProfile> {
        let read = self
            .grant
            .profile()
            .read
            .context("profile reading denied")?;
        let personal = access.checked_for(&self.store)?;
        access.check().await?;
        let page = personal
            .read_profile(Query::Recall { access: read })
            .await?;
        Ok(ActorProfile {
            entries: page.entries,
            total: page.total,
        })
    }

    /// A writer can only append. A suggested correction names the exact
    /// version the part was shown, and remains pending until human review.
    pub async fn remember_profile(
        &self,
        access: &PersonalAccess,
        value: ProfileValue,
        corrects: Option<String>,
    ) -> Result<()> {
        let grant = self.grant.profile();
        let change = if grant.write && corrects.is_none() {
            Change::Add { value }
        } else {
            ensure!(grant.suggest, "profile contribution denied");
            Change::Suggest {
                value,
                corrects,
                read: grant.read.context("profile reading denied")?,
            }
        };
        let personal = access.checked_for(&self.store)?;
        let writes = self.personal_writer()?;
        access.check().await?;
        personal
            .attributed(writes.clone())
            .change_profile(change)
            .await
    }
}
