use super::*;
use crate as kuru_memory;
use crate::test_support;
use serde_json::json;

fn find(needle: &str) -> SearchRequest {
    SearchRequest::Find {
        query: SearchQuery::new(needle.into()),
    }
}

fn open(hit: &SearchHit) -> SearchRequest {
    SearchRequest::Open {
        source: hit.source.clone(),
    }
}

fn human(request: SearchRequest) -> Read {
    Read {
        actor: None,
        request,
    }
}

fn part(request: SearchRequest) -> Read {
    Read {
        actor: Some(Box::new(Principal {
            project: temporary_scope(),
            mode: Mode::Ifs,
            actor: "owner".into(),
            session: "today".into(),
            history: true,
            transcript: false,
            notes: true,
            cross_session: true,
            timeline: false,
            profile: None,
            items: None,
        })),
        request,
    }
}

#[test]
fn search_rejects_invalid_limits_filters_and_locators() {
    let mut query = SearchQuery::new("  ".into());
    assert!(query.check().is_err());
    query.query = "x".repeat(513);
    assert!(query.check().is_err());
    query.query = "full text".into();
    for limit in [0, 51] {
        query.limit = limit;
        assert!(query.check().is_err());
    }
    query.limit = 10;
    query.owner = Some(String::new());
    assert!(query.check().is_err());
    query.owner = None;
    query.session = Some(String::new());
    assert!(query.check().is_err());
    query.session = None;
    query.cursor = Some("bad locator".into());
    assert!(query.check().is_err());
    let read = human(SearchRequest::Open {
        source: "x".repeat(MAX_TOKEN + 1),
    });
    assert!(read.check(&temporary_scope()).is_err());
}

#[test]
fn outside_mail_search_keeps_only_the_text() {
    let envelope = json!({
        "client": "client name",
        "envelope": {
            "messageId": "id",
            "metadata": {"sender": "outside"},
            "parts": [{"text": "hello"}, {"text": "again"}]
        }
    });
    let outside = Message::text("outside-mcp", envelope.to_string());
    assert_eq!(
        records::searchable(&outside, SearchKind::Message).as_deref(),
        Some("hello\nagain")
    );
    assert!(
        records::searchable(
            &Message::text("outside-mcp", "malformed"),
            SearchKind::Message
        )
        .is_none()
    );
}

#[tokio::test]
async fn managed_search_finds_distant_rows_and_reopens_without_mutating_the_revision() -> Result<()>
{
    kuru_memory::test_support::closing(async {
        let root = test_support::tempdir()?;
        let scope = temporary_scope();
        let path = format!("{scope}/ifs/identity/owner");
        let options = test_support::warmed_open_options(root.path().join("private"), scope).await?;
        let memory = crate::MemoryStore::open(options).await?;
        let phrase = "灯台-8.2 / ŻÓŁĆ?";
        let long = format!("{} {phrase} {}", "á".repeat(360), "续".repeat(199));
        memory
            .append_session_message(&path, "before", &Message::text("assistant", &long))
            .await?;
        let mut tail = (0..=MAX_SESSION_SOURCE_ROWS)
            .map(|id| Message::text("user", format!("background {id}")))
            .collect::<Vec<_>>();
        tail[0] = tail[MAX_SESSION_SOURCE_ROWS].clone();
        memory
            .checkpoint_session(&path, "today", &tail, &[])
            .await?;
        let public = format!("{}/transcript/today", temporary_scope());
        memory
            .append_session_message(&public, "today", &tail[0])
            .await?;
        let revision = memory.revision().await?;
        let page = memory.search(find("灯台-8.2 / żółć?")).await?;
        assert_eq!(page.revision, revision);
        assert_eq!(page.hits.len(), 1);
        let hit = &page.hits[0];
        assert!(hit.excerpt.contains(phrase) && hit.excerpt.len() < EXCERPT_BYTES + 8);
        assert_eq!(hit.owner, "owner");
        assert_eq!(hit.session.as_deref(), Some("before"));
        let SearchAddress::Message { id } = &hit.address else {
            panic!("expected a message locator")
        };
        assert!(matches!(id.namespace.stream, MessageStream::History { .. }));
        let source = memory.search(open(hit)).await?;
        assert_eq!(source.hits[0].address, hit.address);
        assert_eq!(source.hits[0].excerpt, long);
        let page = memory.search(find("background")).await?;
        assert!(page.truncated && page.next.is_some());
        assert_eq!(page.hits.len(), 10);
        assert_eq!(
            page.hits[0].excerpt,
            format!("background {MAX_SESSION_SOURCE_ROWS}")
        );
        assert_ne!(page.hits[0].excerpt, page.hits[1].excerpt);
        assert_eq!(page.hits[0].owner, "owner");
        assert!(serde_json::to_vec(&page)?.len() <= PAGE_BYTES);
        assert!(memory.search(find("absent")).await?.hits.is_empty());
        assert_eq!(memory.revision().await?, revision);
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn part_scopes_continuations_and_reopen_to_current_eligible_words() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        let scope = temporary_scope();
        let notes = format!("{scope}/ifs/identity/owner/notes");
        let history = format!("{scope}/ifs/identity/owner");
        let other = format!("{scope}/ifs/identity/other/notes");
        memory
            .checkpoint_session(
                &other,
                "today",
                &vec![Message::text("note", "vermilion secret"); MAX_SESSION_SOURCE_ROWS + 1],
                &[],
            )
            .await?;
        memory
            .append_session_message(
                &history,
                "before",
                &Message::text("assistant", "vermilion secret"),
            )
            .await?;
        let hidden = memory.search(part(find("vermilion"))).await?;
        assert!(hidden.hits.is_empty() && hidden.next.is_none() && !hidden.truncated);
        memory
            .checkpoint_session(
                &notes,
                "before",
                &[
                    Message::text("note", "vermilion first vermilion"),
                    Message::text("note", "vermilion second"),
                ],
                &[],
            )
            .await?;
        memory
            .append_session_message(
                &history,
                "today",
                &Message::text("assistant", "vermilion third"),
            )
            .await?;
        let mut query = SearchQuery {
            limit: 1,
            ..SearchQuery::new("vermilion".into())
        };
        let request = |query: &SearchQuery| SearchRequest::Find {
            query: query.clone(),
        };
        let page = memory.search(part(request(&query))).await?;
        let first = &page.hits[0];
        assert_eq!(first.excerpt, "vermilion first vermilion");
        assert_eq!(first.session.as_deref(), Some("before"));
        assert!(!page.truncated);
        assert_eq!(memory.search(part(open(first))).await?.hits[0], *first);
        assert!(memory.search(human(open(first))).await.is_err());
        query.cursor = page.next;
        assert!(query.cursor.is_some());
        memory
            .append_session_message(&history, "today", &Message::text("tool", "vermilion later"))
            .await?;
        let page = memory.search(part(request(&query))).await?;
        assert_eq!(page.hits[0].excerpt, "vermilion third");
        assert!(page.next.is_some());
        for changed in [
            SearchQuery {
                query: "other".into(),
                ..query.clone()
            },
            SearchQuery {
                owner: Some("owner".into()),
                ..query.clone()
            },
            SearchQuery {
                order: SearchOrder::Oldest,
                ..query.clone()
            },
            SearchQuery {
                session: Some("before".into()),
                ..query.clone()
            },
            SearchQuery {
                tools: true,
                ..query.clone()
            },
            SearchQuery {
                kind: Some(SearchKind::Note),
                ..query.clone()
            },
        ] {
            assert!(memory.search(part(request(&changed))).await.is_err());
        }
        let mut denied = part(request(&query));
        denied.actor.as_mut().unwrap().notes = false;
        assert!(memory.search(denied).await.is_err());
        let SearchAddress::Message { id } = &first.address else {
            panic!("note address")
        };
        memory.forget_note(&notes, id.sequence).await?;
        assert!(memory.search(part(open(first))).await.is_err());
        assert!(memory.search(part(request(&query))).await.is_err());
        let page = memory.search(part(find("vermilion"))).await?;
        assert_eq!(page.hits.len(), 2);
        assert!(page.hits.iter().all(|h| !h.excerpt.contains("secret")));
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn human_matches_decoded_words_and_requested_tool_results_once() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        let scope = temporary_scope();
        let path = format!("{scope}/ifs/identity/owner");
        let other = format!("{scope}/ifs/identity/peer");
        let phrase = "case alias";
        let text = Message::text("user", phrase);
        let assistant = Message {
            role: "assistant".into(),
            blocks: vec![
                ContentBlock::Text {
                    text: "only ordinary words".into(),
                },
                ContentBlock::Image {
                    media_type: "image/png".into(),
                    data_base64: "ZG8tbm90LWluZGV4".into(),
                },
                ContentBlock::ReasoningSummary {
                    text: "hidden thinking".into(),
                },
                ContentBlock::CacheBoundary {
                    kind: "hidden cursor".into(),
                },
            ],
        };
        let invocation = Message {
            role: "assistant".into(),
            blocks: vec![
                ContentBlock::Text {
                    text: "hidden companion".into(),
                },
                ContentBlock::ToolUse {
                    id: "call".into(),
                    name: "remember".into(),
                    arguments: json!({"note":"hidden argument"}),
                    mcp: None,
                },
            ],
        };
        let result = |id: &str, output| ContentBlock::ToolResult {
            call_id: id.into(),
            output,
            is_error: false,
        };
        let tools = Message {
            role: "tool".into(),
            blocks: vec![
                result(
                    "one",
                    json!([
                        {"type":"text","text":"result sentinel"},
                        {"type":"image","data":"hidden image"},
                        {"type":"resource","resource":{"uri":"hidden","blob":"hidden blob"}}
                    ]),
                ),
                result("two", json!({"private":true,"data":"hidden recall"})),
                result(
                    "three",
                    json!(r#"{"type":"reasoning","text":"hidden json"}"#),
                ),
            ],
        };
        for location in [&path, &other, &format!("{scope}/transcript/today")] {
            memory
                .append_session_message(location, "today", &text)
                .await?;
        }
        memory
            .checkpoint_session(&path, "today", &[assistant, invocation, tools], &[])
            .await?;
        memory.append_session_message(&other, "next", &text).await?;
        let find_as = |q| human(SearchRequest::Find { query: q });
        let page = memory.search(human(find(phrase))).await?;
        assert_eq!(page.hits.len(), 2);
        assert_eq!(page.hits[0].session.as_deref(), Some("next"));
        let mut q = SearchQuery {
            order: SearchOrder::Oldest,
            ..SearchQuery::new(phrase.into())
        };
        assert_eq!(
            memory.search(find_as(q.clone())).await?.hits[0]
                .session
                .as_deref(),
            Some("today")
        );
        q.order = SearchOrder::Newest;
        q.owner = Some("peer".into());
        q.session = Some("today".into());
        let selected = memory.search(find_as(q)).await?;
        assert_eq!(selected.hits.len(), 1);
        assert_eq!(selected.hits[0].owner, "peer");
        assert_eq!(
            memory.search(human(find("ordinary"))).await?.hits[0].excerpt,
            "only ordinary words"
        );
        for needle in ["hidden", "ZG8tbm90", "cache_boundary", "call_id"] {
            let selection = SearchQuery {
                tools: true,
                ..SearchQuery::new(needle.into())
            };
            assert!(memory.search(find_as(selection)).await?.hits.is_empty());
        }
        assert!(
            memory
                .search(human(find("result sentinel")))
                .await?
                .hits
                .is_empty()
        );
        let selection = SearchQuery {
            kind: Some(SearchKind::Tool),
            ..SearchQuery::new("result sentinel".into())
        };
        let hit = memory.search(find_as(selection)).await?.hits.remove(0);
        assert_eq!(hit.excerpt, "result sentinel");
        assert_eq!(memory.search(human(open(&hit))).await?.hits[0], hit);
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn current_summary_search_crosses_sessions_only_with_its_own_grant() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        let path = format!("{}/ifs/identity/owner", temporary_scope());
        let session = "before";
        memory
            .append_session_message(
                &path,
                session,
                &Message::text("user", "prior private answer"),
            )
            .await?;
        let source = memory
            .session_source_snapshot(&path, session, &path, 0, 10)
            .await?;
        memory
            .checkpoint_context_summary(&ContextSummaryCheckpoint {
                record: ContextSummaryRecord {
                    actor_namespace: path.clone(),
                    session_id: session.into(),
                    source_namespace: path.clone(),
                    summary_namespace: kuru_core::visibility::summary_namespace(&path),
                    source_view: source.view.clone(),
                    source_revision: source.revision.clone(),
                    after_sequence: 0,
                    through_sequence: source.through_inclusive.unwrap(),
                    turn_id: Some("previous".into()),
                    operation_id: None,
                    producer_actor_id: None,
                    invocation_id: "prior-summary".into(),
                    summary: "prior decision".into(),
                },
                private_reasoning: vec![],
            })
            .await?;
        let page = memory.search(part(find("prior"))).await?;
        assert_eq!(page.hits.len(), 1);
        let summary = &page.hits[0];
        assert_eq!(summary.kind, SearchKind::Summary);
        assert_eq!(summary.excerpt, "prior decision");
        assert_eq!(summary.session.as_deref(), Some(session));
        assert_eq!(memory.search(part(open(summary))).await?.hits[0], *summary);
        let mut denied = part(find("prior"));
        denied.actor.as_mut().unwrap().cross_session = false;
        assert!(memory.search(denied.clone()).await?.hits.is_empty());
        denied.request = open(summary);
        assert!(memory.search(denied).await.is_err());
        memory.close().await
    })
    .await
}

#[tokio::test]
async fn owner_search_over_authenticated_fixture_does_not_write_readable_text() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use crate::test_support::engine_contract::{needles, scan};
        use ring::{
            aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
            rand::{SecureRandom, SystemRandom},
        };
        let root = test_support::tempdir()?;
        let private = root.path().join("private");
        let options = test_support::warmed_open_options(private.clone(), temporary_scope()).await?;
        let namespace = format!("{}/ifs/identity/owner/notes", temporary_scope());
        let marker = "canary-983b59e9 no disk copy";
        let plain = MemoryStore::temporary().await?;
        plain.append(&namespace, "note", marker).await?;
        let expected = plain
            .search(human(find("canary-983b59e9")))
            .await?
            .hits
            .remove(0);
        plain.close().await?;
        let mut key = [0u8; 32];
        SystemRandom::new().fill(&mut key).unwrap();
        let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &key).unwrap());
        // The fixture seals exactly one value under this single-use key.
        let mut sealed = marker.as_bytes().to_vec();
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key([0; 12]),
            Aad::from(namespace.as_bytes()),
            &mut sealed,
        )
        .unwrap();
        let memory = MemoryStore::open(options).await?;
        memory
            .append(&namespace, "note", &URL_SAFE_NO_PAD.encode(&sealed))
            .await?;
        let query = human(find("canary-983b59e9"));
        assert!(memory.search(query.clone()).await?.hits.is_empty());
        let decrypt = |path: &str, _sequence: i64, encoded: String| -> Result<String> {
            let mut bytes = URL_SAFE_NO_PAD.decode(&encoded)?;
            let value = key
                .open_in_place(
                    Nonce::assume_unique_for_key([0; 12]),
                    Aad::from(path.as_bytes()),
                    &mut bytes,
                )
                .map_err(|_| anyhow::anyhow!("fixture authentication failed"))?;
            Ok(String::from_utf8(value.to_vec())?)
        };
        let page = memory.search_with(query, &decrypt).await?;
        let hit = &page.hits[0];
        assert_eq!(hit.excerpt, expected.excerpt);
        assert_eq!(hit.address, expected.address);
        assert_eq!(hit.owner, expected.owner);
        assert_eq!(
            memory.search_with(human(open(hit)), &decrypt).await?.hits[0],
            *hit
        );
        memory.close().await?;
        let (files, matches) =
            tokio::task::spawn_blocking(move || scan(&private, &needles("decrypted", marker)))
                .await??;
        assert!(!files.is_empty() && matches.is_empty(), "{matches:?}");
        Ok(())
    })
    .await
}

#[tokio::test]
async fn transferred_words_are_found_by_the_person_and_never_by_a_part() -> Result<()> {
    use kuru_core::items::{Disposition, Origin, Transfer};
    kuru_memory::test_support::closing(async {
        let memory = MemoryStore::temporary().await?;
        let scope = temporary_scope();
        let mode = Mode::Ifs;
        let profile = kuru_core::ModeProfile::builtin(mode);
        let parts = profile.roles.seeds();
        let (author, holder) = (&parts[0].id, &parts[1].id);
        let notes = profile.locations(&scope, holder)?.notes;
        memory
            .put(
                &profile.memory.state_keys(&scope, mode).membership,
                &json!({"record_format":"membership.v1", "parts":parts,"relationships":[]}),
            )
            .await?;
        memory
            .create_session_catalog("today", mode, "today")
            .await?;
        let (driver, _claim) = layout::claim(&memory, "today").await?;
        driver
            .write_item(items::Write {
                namespace: notes.clone(),
                session: "today".into(),
                origin: Origin {
                    owner: author.clone(),
                    kind: "token".into(),
                    tie: None,
                    transfer: Some(Box::new(Transfer::Carried {
                        session: "today".into(),
                        holder: holder.clone(),
                        disposition: Disposition::Borrowed,
                        released: false,
                    })),
                    state: Default::default(),
                },
                action: items::transfer::Action::Offer {
                    route: items::transfer::Route { mode, peer: mode },
                    text: "carried ochre words".into(),
                },
            })
            .await?;
        let page = memory.search(human(find("ochre"))).await?;
        assert_eq!(page.hits.len(), 1);
        let hit = &page.hits[0];
        assert_eq!((hit.kind, &hit.owner), (SearchKind::Note, holder));
        assert_eq!(memory.search(human(open(hit))).await?.hits[0], *hit);
        for id in [author, holder] {
            let mut read = part(find("ochre"));
            read.actor.as_mut().unwrap().actor.clone_from(id);
            let hidden = memory.search(read).await?;
            assert!(hidden.hits.is_empty() && !hidden.truncated);
        }
        memory.close().await
    })
    .await
}
