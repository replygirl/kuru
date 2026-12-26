//! Temporarily borrow the owner's driver without lending a guest the owner's
//! grants, personal store, private recovery handles or running tool processes.
use super::*;

pub(crate) enum Delivery {
    Fresh,
    ReplayOnly,
}

pub(crate) struct Scope<'a> {
    pub(crate) harness: &'a mut Harness,
    tools: Option<Arc<ToolHost>>,
    personal: Option<Box<crate::personal::Personal>>,
    results: Option<ToolResults>,
}

impl<'a> Scope<'a> {
    pub(crate) fn enter(
        harness: &'a mut Harness,
        delivery: Delivery,
        guest: Option<Arc<ToolHost>>,
        group: bool,
    ) -> Self {
        let private = group || guest.is_some();
        let tools = guest.map(|host| std::mem::replace(&mut harness.tools, host));
        let personal = if private {
            harness.personal.take()
        } else {
            None
        };
        let results = private.then(|| std::mem::take(&mut harness.tool_results));
        harness.channel_turn = Some(delivery);
        Self {
            harness,
            tools,
            personal,
            results,
        }
    }

    pub(crate) async fn close(&self) -> Result<()> {
        if self.tools.is_some() {
            let lifetime = self.harness.driver.retain_for_cleanup()?;
            self.harness.tools.shutdown_with_lifetime(lifetime).await?;
        }
        Ok(())
    }
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        if let Some(tools) = self.tools.take() {
            self.harness.tools = tools;
        }
        if let Some(personal) = self.personal.take() {
            self.harness.personal = Some(personal);
        }
        if let Some(results) = self.results.take() {
            self.harness.tool_results = results;
        }
        self.harness.channel_turn = None;
    }
}
