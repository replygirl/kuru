//! Human inspection stays on the privileged handles. A part has no way to
//! request an arbitrary namespace or broaden a caller-provided selection.
use super::*;
use crate::store::search::{Principal, Read};
use crate::{SearchPage, SearchRefusal, SearchRequest};
use kuru_core::ActorPhase;

impl MemoryStore {
    pub async fn search(&self, request: SearchRequest) -> Result<SearchPage> {
        self.search_view(Read {
            actor: None,
            request,
        })
        .await
    }

    async fn search_view(&self, read: Read) -> Result<SearchPage> {
        ensure!(
            self.selected_view_name() == "main",
            "search requires live memory"
        );
        // Explain bad input here. An attached owner answers only with a typed
        // refusal or a failure.
        read.request.check()?;
        let page = match &self.backend {
            Backend::Local(store) => Box::pin(store.search(read)).await,
            Backend::Remote(remote) => remote
                .call(ViewOperation::Search {
                    read: Box::new(read),
                })
                .await
                .and_then(|value| match value {
                    ServiceValue::Search(page) => Ok(page),
                    _ => bail!("unexpected search response"),
                }),
        };
        page.map_err(SearchRefusal::explain)
    }
}

impl ActorMemory {
    fn search_read(&self, request: SearchRequest, personal: bool) -> Result<Read> {
        let grant = &self.grant;
        let current = grant.request();
        ensure!(
            current.view == "main"
                && matches!(
                    current.phase,
                    ActorPhase::Speak | ActorPhase::Deliberate | ActorPhase::Consult
                ),
            "search requires an active turn"
        );
        let notes = grant.notes() && personal == grant.personal_notes();
        let profile = if personal { grant.profile().read } else { None };
        ensure!(
            !personal || notes || profile.is_some(),
            "personal search withheld"
        );
        Ok(Read {
            actor: Some(Box::new(Principal {
                project: current.scope.into(),
                // Private streams stay with the member that owns the part.
                mode: grant.storage_mode(),
                actor: current.actor.into(),
                session: current.session.into(),
                history: !personal && grant.history(),
                transcript: !personal && grant.transcript(),
                cross_session: grant.cross_session(),
                notes,
                timeline: !personal && grant.timeline(),
                profile,
                items: if notes && !personal {
                    grant.items().cloned()
                } else {
                    None
                },
            })),
            request,
        })
    }

    pub async fn search(&self, request: SearchRequest) -> Result<SearchPage> {
        self.store
            .search_view(self.search_read(request, false)?)
            .await
    }

    pub async fn search_personal(
        &self,
        access: &PersonalAccess,
        request: SearchRequest,
    ) -> Result<SearchPage> {
        let read = self.search_read(request, true)?;
        let selected = access.checked_view(&self.store)?;
        access.check().await?;
        let page = selected.store.search_view(read).await?;
        access.check().await?;
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SearchQuery;
    use crate::facade::managed_coverage_contract_tests::checked_owner_case;

    #[tokio::test]
    async fn managed_search_explains_each_refusal_like_a_local_store() -> Result<()> {
        checked_owner_case("search refusals", async |writer, reader, _, _| {
            Box::pin(refusals(writer, reader)).await
        })
        .await
    }

    #[tokio::test]
    async fn local_search_explains_each_refusal() -> Result<()> {
        crate::test_support::closing(async {
            let memory = MemoryStore::temporary().await?;
            Box::pin(refusals(&memory, &memory)).await
        })
        .await
    }

    async fn refusals(writer: &MemoryStore, reader: &MemoryStore) -> Result<()> {
        let query = |text: &str| SearchQuery::new(text.into());
        let find = |query: &SearchQuery| SearchRequest::Find {
            query: query.clone(),
        };
        let refused = async |request: SearchRequest, expected: SearchRefusal| {
            let error = reader.search(request).await.unwrap_err();
            ensure!(
                error.downcast_ref::<SearchRefusal>() == Some(&expected),
                "expected {expected:?}, got {error:#}"
            );
            Ok::<_, anyhow::Error>(())
        };
        let long = (0..17)
            .map(|n| format!("w{n}"))
            .collect::<Vec<_>>()
            .join(" ");
        refused(find(&query(&long)), SearchRefusal::Terms).await?;
        refused(find(&query("  ")), SearchRefusal::Text).await?;
        let mut wide = query("ochre");
        wide.limit = 51;
        refused(find(&wide), SearchRefusal::Limit).await?;
        let open = |source: &str| SearchRequest::Open {
            source: source.into(),
        };
        refused(open("no locator"), SearchRefusal::Reference).await?;

        let project = writer.status().await?.project;
        let notes = format!(
            "{}/ifs/identity/owner/notes",
            writer.history_scope(&project)?
        );
        for text in ["ochre one", "ochre two"] {
            writer.append(&notes, "note", text).await?;
        }
        let mut paged = query("ochre");
        paged.limit = 1;
        let page = reader.search(find(&paged)).await?;
        paged.cursor = page.next;
        let sequence = writer.notes(&notes, 2).await?[1].sequence;
        writer.forget_note(&notes, sequence).await?;
        refused(find(&paged), SearchRefusal::Changed).await?;
        refused(open(&page.hits[0].source), SearchRefusal::Source).await
    }
}
