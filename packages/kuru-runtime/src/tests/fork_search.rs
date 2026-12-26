//! A fork shows its part the conversation it was made from, so the part can
//! look those words up as well.
use super::{fixture_mode::*, *};
use anyhow::Context;
use kuru_core::ActorPhase;
use kuru_memory::{SearchOrder, SearchPage, SearchQuery, SearchRequest};

async fn search(h: &Harness, query: SearchQuery) -> Result<SearchPage> {
    h.actor_memory(&h.memory, "a", ActorPhase::Speak)
        .await?
        .search(SearchRequest::Find { query })
        .await
}

/// The conversation's own lines. A part that speaks also keeps the request it
/// was given, which quotes the prompt and is a separate private record.
fn lanterns(page: &SearchPage) -> Vec<(&str, Option<&str>)> {
    page.hits
        .iter()
        .filter(|hit| !hit.excerpt.starts_with("User request:"))
        .map(|hit| (hit.excerpt.as_str(), hit.session.as_deref()))
        .collect()
}

#[tokio::test]
async fn a_part_searches_the_conversation_its_fork_inherited() -> Result<()> {
    kuru_memory::test_support::closing(Box::pin(inherited_words())).await
}

async fn inherited_words() -> Result<()> {
    let root = tempfile::tempdir()?;
    let data = kuru_memory::test_support::tempdir()?;
    // A search belongs to one project, so the store needs this project's scope.
    let options = kuru_memory::test_support::warmed_open_options(
        data.path().to_owned(),
        crate::project_scope(root.path())?,
    )
    .await?;
    let memory = MemoryStore::open(options).await?;
    let provider = Fake::new(|_| answer("done"));
    let mut h = open(&root, &memory, profile(&[])?, provider, None).await?;
    let first = h.session.id.clone();
    h.run("lantern one").await?;
    h.run("lantern two").await?;
    let node = |id: String| {
        let memory = memory.clone();
        async move {
            memory
                .session_catalog_record(&id)
                .await?
                .context("missing session")?
                .head_node_id
                .context("missing settled turn")
        }
    };
    let boundary = node(first.clone()).await?;
    // The source keeps growing. Its later words belong to no fork, and one of
    // them repeats an inherited line exactly.
    h.run("lantern two").await?;
    h.run("lantern unseen").await?;
    let second = h.fork_session(&first, &boundary, "second").await?;
    let oldest = |text: &str| SearchQuery {
        order: SearchOrder::Oldest,
        ..SearchQuery::new(text.into())
    };
    let fresh = search(&h, oldest("lantern")).await?;
    assert_eq!(
        lanterns(&fresh),
        [
            ("lantern one", Some(first.as_str())),
            ("lantern two", Some(first.as_str())),
        ]
    );

    // A fork of that fork reads one stream for each session it came from.
    h.run("lantern three").await?;
    let boundary = node(second.clone()).await?;
    h.run("lantern later").await?;
    let third = h.fork_session(&second, &boundary, "third").await?;
    h.run("lantern four").await?;
    let page = search(&h, oldest("lantern")).await?;
    let expected = [
        ("lantern one", Some(first.as_str())),
        ("lantern two", Some(first.as_str())),
        ("lantern three", Some(second.as_str())),
        ("lantern four", Some(third.as_str())),
    ];
    assert_eq!(lanterns(&page), expected);
    // The same rows as before. The opaque source is bound to who asked, and
    // that includes the session.
    for (again, before) in page.hits.iter().zip(&fresh.hits) {
        assert_eq!(again.address, before.address);
    }
    // The current session is the whole conversation this part can see.
    let mut current = oldest("lantern");
    current.session = Some(third.clone());
    assert_eq!(lanterns(&search(&h, current).await?), expected);
    let mut source = oldest("lantern");
    source.session = Some(second.clone());
    assert_eq!(lanterns(&search(&h, source).await?), expected[2..3]);

    // The source said one line twice. The inherited one is the earlier row.
    let mut twice = oldest("lantern two");
    twice.owner = Some("user".into());
    twice.session = Some(first.clone());
    let person = memory.search(SearchRequest::Find { query: twice }).await?;
    assert_eq!(person.hits.len(), 2);
    assert_ne!(person.hits[0].address, person.hits[1].address);
    assert_eq!(page.hits[1].address, person.hits[0].address);
    let actor = h.actor_memory(&h.memory, "a", ActorPhase::Speak).await?;
    for hit in &page.hits {
        let opened = actor
            .search(SearchRequest::Open {
                source: hit.source.clone(),
            })
            .await?;
        assert_eq!(opened.hits, std::slice::from_ref(hit));
    }
    h.shutdown(false).await?;
    memory.close().await
}
