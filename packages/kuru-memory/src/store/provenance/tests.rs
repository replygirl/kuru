use super::*;
use crate as kuru_memory;
use kuru_core::ModeProfile;
use serde_json::json;

#[test]
fn storage_work_has_only_known_subjects() -> Result<()> {
    let codec = Values::default();
    let source = |text: &str| header(&codec, text, text.len()).map(|item| item.source);
    let import = format!("{IMPORT_PREFIX}{}", sha("legacy fixture"));
    for (subject, merge) in [
        (import.as_str(), false),
        (PROTECT_REFERENCES, false),
        (LIVE_MERGE, true),
        (RECHECK_MERGE, true),
    ] {
        assert_eq!(source(subject)?, RevisionSource::NoMode);
        assert_eq!(protect_message(&codec, subject, merge)?, subject);
        if merge {
            assert!(protect_message(&codec, subject, false).is_err());
        }
    }
    for invalid in [
        format!("{IMPORT_PREFIX}{}", "A".repeat(64)),
        format!("{import} [{}]", Uuid::new_v4()),
    ] {
        assert_eq!(source(&invalid)?, RevisionSource::Unrecorded);
        assert!(protect_message(&codec, &invalid, false).is_err());
    }
    for invalid in [
        format!(
            "Merge branch 'main' into candidate_{}",
            Uuid::nil().simple()
        ),
        format!("Merge branch '{}' into main", "a".repeat(32)),
        format!("Merge branch '{}' into candidate_unchecked", "a".repeat(32)),
    ] {
        assert_eq!(source(&invalid)?, RevisionSource::Unrecorded);
    }
    let unknown = "Merge unrelated branch";
    assert_eq!(source(unknown)?, RevisionSource::Unrecorded);
    assert_eq!(protect_message(&codec, unknown, true)?, unknown);
    assert!(protect_message(&codec, "Merge unrelated\nbranch", true).is_err());
    Ok(())
}

fn metadata() -> WriteProvenance {
    let mut version = ModeProfile::builtin(Mode::Ifs).version([0xab; 32]);
    version.label = Some("Second edition α".into());
    let mut writes = WriteProvenance::runtime(version, Some("session-a".into()));
    writes.turn_id = Some("turn-a".into());
    writes
}

fn part(id: &str) -> Writer {
    Writer::Part {
        id: id.into(),
        member: None,
        instruction_sha256: sha("part instruction"),
    }
}

#[test]
fn a_private_writer_must_name_a_member_with_parts_in_that_generation() -> Result<()> {
    use kuru_core::composition::{Parts, VersionMember};

    let mut writes = metadata();
    let author = |member| Writer::Part {
        id: "same-role".into(),
        member: Some(member),
        instruction_sha256: sha("role instruction"),
    };
    writes.writer = author(Mode::Ifs);
    assert!(writes.validate().is_err());
    let assembly = Mode::authored("workshop").unwrap();
    writes.version.mode = assembly;
    writes.version.members = vec![
        VersionMember {
            mode: Mode::Ifs,
            parts: Some(Parts::Existing),
        },
        VersionMember {
            mode: Mode::Freudian,
            parts: Some(Parts::Own),
        },
        VersionMember {
            mode: Mode::Jungian,
            parts: None,
        },
    ];
    let operation = Uuid::new_v4().to_string();
    let codec = Values::default();
    let encoded = message(&codec, "state", &operation, Some(&writes), None)?;
    assert_eq!(
        record(&codec, "hash".into(), &encoded, encoded.len())?
            .writes
            .as_ref(),
        Some(&writes)
    );
    assert!(writes.matches_private_mode(Mode::Ifs));
    assert!(!writes.matches_private_mode(assembly));
    writes.writer = author(Mode::Freudian);
    writes.validate()?;
    assert!(writes.matches_private_mode(assembly));
    assert!(!writes.matches_private_mode(Mode::Freudian));
    for invalid in [assembly, Mode::Jungian, Mode::Polyvagal] {
        let mut forged = writes.clone();
        forged.writer = author(invalid);
        assert!(message(&codec, "state", &operation, Some(&forged), None).is_err());
        forged.writer = Writer::Runtime;
        forged.attribute_state(
            "state",
            Writer::Relationship {
                id: "edge".into(),
                member: Some(invalid),
                instruction_sha256: sha("link instruction"),
            },
        );
        assert!(forged.validate().is_err());
    }
    for repeated in [assembly, Mode::Ifs] {
        writes.version.members[2].mode = repeated;
        assert!(!writes.version.valid());
    }
    writes.version.members.truncate(1);
    assert!(!writes.version.valid());
    Ok(())
}

#[test]
fn invalid_labels_unknown_writes_and_incomplete_records_do_not_acquire_a_writer() -> Result<()> {
    let operation = Uuid::new_v4().to_string();
    let mut writes = metadata();
    let valid = message(
        &Default::default(),
        "state",
        &operation,
        Some(&writes),
        None,
    )?;
    assert_eq!(
        record(&Default::default(), "hash".into(), &valid, valid.len())?
            .writes
            .as_ref(),
        Some(&writes)
    );
    let fake = format!("text\n{valid}");
    assert!(matches!(
        record(&Default::default(), "hash".into(), &fake, fake.len())?
            .revision
            .provenance,
        RevisionSource::Unrecorded
    ));
    let widest = "🦀".repeat(128);
    assert!(
        message(
            &Default::default(),
            &widest,
            &operation,
            Some(&writes),
            None
        )
        .is_ok()
    );
    for bad in [
        format!("label\n{TAG}"),
        " ".into(),
        "\0".into(),
        format!("{widest}x"),
    ] {
        assert!(message(&Default::default(), &bad, &operation, Some(&writes), None).is_err());
        assert!(message(&Default::default(), &bad, &operation, None, None).is_err());
    }
    assert!(message(&Default::default(), "state", "unknown", Some(&writes), None).is_err());
    for bad in [
        valid.replace("turn-a", "turn-z"),
        valid.replace("ifs ", "jungian "),
        valid[..valid.len() - 1].to_owned(),
        format!("state [{operation}]\n{TAG} bogus\n{{}}"),
    ] {
        assert!(record(&Default::default(), "hash".into(), &bad, bad.len()).is_err());
    }
    assert!(record(&Default::default(), "hash".into(), &valid, valid.len() + 1).is_err());
    writes.turn_id = Some("abc\ndef".into());
    assert!(
        message(
            &Default::default(),
            "state",
            &operation,
            Some(&writes),
            None
        )
        .is_err()
    );
    writes.turn_id = None;
    writes.project = Some("personal".into());
    assert!(
        message(
            &Default::default(),
            "state",
            &operation,
            Some(&writes),
            None
        )
        .is_err()
    );
    writes.project = None;
    writes.writer = Writer::Relationship {
        id: "edge".into(),
        member: None,
        instruction_sha256: "wrong".into(),
    };
    assert!(
        message(
            &Default::default(),
            "state",
            &operation,
            Some(&writes),
            None
        )
        .is_err()
    );
    writes.writer = Writer::Runtime;
    writes.attribute_state("other", part("one"));
    assert!(
        message(
            &Default::default(),
            "state",
            &operation,
            Some(&writes),
            None
        )
        .is_err()
    );
    assert!(
        message(
            &Default::default(),
            "state",
            &operation,
            Some(&writes),
            Some(&Mutation::State(vec![("one".into(), "true".into())]))
        )
        .is_err()
    );
    writes.version.label = Some("line\nline".into());
    assert!(!writes.version.valid());
    Ok(())
}

#[tokio::test]
async fn bundled_engine_keeps_exact_mixed_authors_up_to_the_message_limit() -> Result<()> {
    mixed_authors(MemoryStore::temporary().await?).await
}

#[tokio::test]
async fn sealed_commits_preserve_full_authorship_without_exposing_its_wording() -> Result<()> {
    kuru_memory::test_support::closing(sealed_tests::exercise("Second edition α", mixed_authors))
        .await
}

async fn mixed_authors(mut store: MemoryStore) -> Result<()> {
    let original = store.revisions(30).await?;
    assert!(
        original
            .iter()
            .any(|entry| entry.provenance == RevisionSource::NoMode)
    );
    let membership = format!("{}/ifs/membership", store.history_scope());
    let rows = (0..MAX_STATE_BATCH_KEYS - 1)
        .map(|i| (format!("private-{i}"), json!(i)))
        .chain([(membership.clone(), json!({"name":"before"}))])
        .collect::<Vec<_>>();
    let mut writes = metadata();
    for (key, _) in &rows[..MAX_STATE_BATCH_KEYS - 1] {
        writes.attribute_state(key, part(&format!("part-{key}")));
    }
    // Fill the remaining space exactly. The first line uses a fixed-width
    // UUID, and the byte count remains five digits throughout.
    let mutation = Mutation::State(encode_state(&rows)?);
    let operation = Uuid::new_v4().to_string();
    let initial = message(
        &Default::default(),
        "state",
        &operation,
        Some(&writes),
        Some(&mutation),
    )?
    .len();
    let mut extra = MAX_MESSAGE - initial;
    for (index, (key, _)) in rows.iter().enumerate().take(MAX_STATE_BATCH_KEYS - 1) {
        let count = extra.min(900);
        if count == 0 {
            break;
        }
        writes.attribute_state(
            key,
            part(&format!("part-private-{index}{}", "x".repeat(count))),
        );
        extra -= count;
    }
    assert_eq!(
        message(
            &Default::default(),
            "state",
            &operation,
            Some(&writes),
            Some(&mutation)
        )?
        .len(),
        MAX_MESSAGE
    );
    let mut over = writes.clone();
    over.version.label.as_mut().unwrap().push('!');
    assert!(
        message(
            &Default::default(),
            "state",
            &operation,
            Some(&over),
            Some(&mutation)
        )
        .is_err()
    );
    store.writes = Some(Arc::new(writes.clone()));
    store.put_many(&rows).await?;
    let hash = store.revision().await?;
    let list = store.revisions(1).await?;
    assert_eq!(list[0].hash, hash);
    assert!(serde_json::to_vec(&list)?.len() < 512);
    assert!(!list[0].message.contains(TAG));
    let detail = store.revision_record(&hash, true).await?;
    assert_eq!(detail.writes.as_ref(), Some(&writes));
    assert_eq!(detail.membership, Some(json!({"name":"before"})));
    assert_eq!(detail.revision, list[0]);
    assert_eq!(detail.operation_id.as_deref(), receipt(&list[0].message));
    for (key, _) in &rows[..MAX_STATE_BATCH_KEYS - 1] {
        assert!(matches!(writes.state_writer(key), Writer::Part { .. }));
    }
    assert_eq!(writes.state_writer(&membership), &Writer::Runtime);
    store.writes = None;
    let imitation = message(
        &Default::default(),
        "state",
        &operation,
        Some(&metadata()),
        None,
    )?;
    store
        .put(&membership, &json!({"name":"after", "text":imitation}))
        .await?;
    let later = store.revision().await?;
    assert!(store.revision_record(&later, true).await?.writes.is_none());
    assert!(matches!(
        store
            .revision_record(&later, true)
            .await?
            .revision
            .provenance,
        RevisionSource::Unrecorded
    ));
    assert_eq!(store.revision_record(&hash, true).await?, detail);
    assert!(
        store
            .revision_record(&hash, false)
            .await?
            .membership
            .is_none()
    );
    assert!(store.revision_record("main", false).await.is_err());
    assert!(store.revision_record(&"0".repeat(32), false).await.is_err());
    store.close().await?;
    Ok(())
}
