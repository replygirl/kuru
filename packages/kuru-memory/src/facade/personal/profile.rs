//! Human maintenance is explicit on the personal store. Actor access is
//! narrower and goes through a checked grant and an attributed clone.
use super::*;
use crate::{
    ProfileCursor, ProfilePage, ProfileValue,
    store::profile::{Change, Query},
};

impl PersonalStore {
    pub async fn profile(
        &self,
        limit: usize,
        cursor: Option<ProfileCursor>,
    ) -> Result<ProfilePage> {
        self.read_profile(Query::Inspect { limit, cursor }).await
    }

    pub async fn add_profile(&self, value: ProfileValue) -> Result<()> {
        self.change_profile(Change::Add { value }).await
    }

    pub async fn correct_profile(&self, sequence: i64, value: ProfileValue) -> Result<()> {
        self.change_profile(Change::Correct { sequence, value })
            .await
    }

    pub async fn forget_profile(&self, sequence: i64) -> Result<()> {
        self.change_profile(Change::Forget { sequence }).await
    }

    pub(in crate::facade) async fn read_profile(&self, query: Query) -> Result<ProfilePage> {
        self.identity.revalidate_async().await?;
        query.check(self.scope())?;
        match &self.store.backend {
            Backend::Local(store) => store.profile_page(query).await,
            Backend::Remote(remote) => {
                match remote.call(ViewOperation::ProfilePage { query }).await? {
                    ServiceValue::ProfilePage(page) => Ok(page),
                    _ => bail!("wrong personal profile response"),
                }
            }
        }
    }

    pub(crate) async fn change_profile(&self, change: Change) -> Result<()> {
        self.identity.revalidate_async().await?;
        change.check(self.scope(), self.store.provenance())?;
        match &self.store.backend {
            Backend::Local(store) => store.change_profile(change).await,
            Backend::Remote(remote) => {
                remote.ensure_writable()?;
                unit(remote.call(ViewOperation::ChangeProfile { change }).await?)
            }
        }
    }
}
