//! Reuse the managed fixture's promoted episode, nested digest, report,
//! classified note, public exchange and two independent private histories.

use super::*;
use crate::{
    ContextSummaryCheckpoint, ContextSummaryRecord, SealOutcome, SearchHit, SearchKind,
    SearchQuery, SearchRequest, service,
    store::{MemoryStore, OpenOptions, project_directory, search::Read},
    test_support::{
        closing,
        engine_contract::{needles, scan},
    },
};

const TOOL: &str = "captured tool reply";
const SUMMARY: &str = "captured compacted context";
const PRIVATE: &str = "captured private history";
const SEARCHES: &[(SearchKind, &str)] = &[
    (SearchKind::Episode, "decision pending"),
    (SearchKind::Digest, "decision history"),
    (SearchKind::Report, "captured state"),
    (SearchKind::Note, "captured revised wording"),
    (SearchKind::Message, PRIVATE),
    (SearchKind::Message, "one question"),
    (SearchKind::Tool, TOOL),
    (SearchKind::Summary, SUMMARY),
];

pub(super) async fn capture(store: &MemoryStore, actor: &str) -> Result<Vec<SearchHit>> {
    store
        .append_session_message(actor, "writer", &kuru_core::Message::text("tool", TOOL))
        .await?;
    let source = store
        .session_source_snapshot(actor, "writer", actor, 0, 10)
        .await?;
    store
        .checkpoint_context_summary(&ContextSummaryCheckpoint {
            record: ContextSummaryRecord {
                actor_namespace: actor.into(),
                session_id: "writer".into(),
                source_namespace: actor.into(),
                summary_namespace: kuru_core::visibility::summary_namespace(actor),
                source_view: source.view,
                source_revision: source.revision,
                after_sequence: 0,
                through_sequence: source.through_inclusive.context("missing source history")?,
                turn_id: Some("summary-turn".into()),
                operation_id: None,
                producer_actor_id: None,
                invocation_id: "summary-call".into(),
                summary: SUMMARY.into(),
            },
            private_reasoning: vec![],
        })
        .await?;
    restored_search(store).await
}

async fn restored_search(store: &MemoryStore) -> Result<Vec<SearchHit>> {
    let read = |request| Read {
        actor: None,
        request,
    };
    let mut matches = Vec::new();
    for &(kind, text) in SEARCHES {
        let mut query = SearchQuery::new(text.into());
        if kind == SearchKind::Tool {
            query.kind = Some(kind);
        }
        let search = store.search(read(SearchRequest::Find { query })).await?;
        if text == PRIVATE {
            // The more recent sibling has all terms in a different order.
            // The exact phrase in writer's history must rank first.
            ensure!(search.hits.len() == 2 && search.hits[1].session.as_deref() == Some("sibling"));
        } else {
            ensure!(
                search.hits.len() == 1,
                "restored {kind:?} did not have one hit for {text}"
            );
        }
        let first = &search.hits[0];
        ensure!(first.session.as_deref() == Some("writer") && first.excerpt == text);
        for mut hit in search.hits {
            ensure!(hit.kind == kind);
            let page = store
                .search(read(SearchRequest::Open {
                    source: hit.source.clone(),
                }))
                .await?;
            ensure!(
                page.hits == std::slice::from_ref(&hit),
                "reopened {kind:?} changed"
            );
            // The source token binds this particular revision. Compare
            // every logical result field across independent snapshots.
            hit.source.clear();
            matches.push(hit);
        }
    }
    Ok(matches)
}

pub(super) async fn recover(
    mut options: OpenOptions,
    restored: &Path,
    original: &Path,
    expected: &[SearchHit],
) -> Result<()> {
    let image = options.data_dir.join("protected-image");
    let scopes = [
        service::canonical_project_scope(restored)?,
        options.project_scope.clone(),
    ];
    options.project_scope = scopes[0].clone();
    crate::sealing::tests::for_interruption(&mut options, true)?;
    let result = crate::MemoryStore::seal_project(options.clone(), restored, None).await?;
    ensure!(result == SealOutcome::Converted);
    let cancel = BackupCancellation::default();
    let sealed = MemoryStore::open(options.clone()).await?;
    closing::register(sealed.server_for_teardown());
    ensure!(
        restored_search(&sealed).await? == expected,
        "conversion changed search"
    );
    let captured = prepare(&sealed, restored, &image, &cancel)
        .await?
        .publish(&cancel)?;
    sealed.close().await?;
    ensure!(verify(&options, &image, &cancel).await? == captured);

    // The original project was purged. Restore the remapped and converted
    // project back to its original path without a live source connection.
    options.project_scope = scopes[1].clone();
    restore(options.clone(), original, &image, true, &cancel).await?;
    let copy = MemoryStore::open(options.clone()).await?;
    closing::register(copy.server_for_teardown());
    ensure!(
        restored_search(&copy).await? == expected,
        "restore changed search"
    );
    copy.close().await?;
    let words = SEARCHES
        .iter()
        .flat_map(|(_, text)| needles("protected", text))
        .collect::<Vec<_>>();
    for root in [
        image,
        project_directory(&options.data_dir, &scopes[0])?,
        project_directory(&options.data_dir, &scopes[1])?,
    ] {
        let (entries, hits) = scan(&root, &words)?;
        ensure!(
            !entries.is_empty() && hits.is_empty(),
            "protected image at {root:?} exposed {hits:?}"
        );
    }
    Ok(())
}
