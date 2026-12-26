use super::*;
use crate::{ApprovalAnswer, images::fixture_png, is_permission_denied, is_permission_required};
use kuru_core::{PermissionAction, PermissionRule};

fn rule(path: &str, action: PermissionAction) -> PermissionRule {
    PermissionRule {
        selector: PermissionSelector::native(NativeTool::FileRead),
        path: Some(path.into()),
        action,
    }
}

fn image_rule(path: &str, action: PermissionAction) -> PermissionRule {
    PermissionRule {
        selector: PermissionSelector::native(NativeTool::ImageRead),
        ..rule(path, action)
    }
}

#[tokio::test]
async fn image_rules_cannot_overrule_file_access_on_any_path_spelling() -> Result<()> {
    use PermissionAction::{Allow, Ask, Deny};
    let root = tempfile::tempdir()?;
    let path = root.path().join("private.png");
    std::fs::write(&path, fixture_png(3, 4))?;
    let mut spellings = vec!["./private.png", "private.png"];
    if root.path().join("PRIVATE.PNG").exists() {
        spellings.push("PRIVATE.PNG");
    }
    for (file, image, ask) in [
        (Deny, Allow, false),
        (Allow, Deny, false),
        (Ask, Deny, false),
        (Deny, Ask, false),
        (Ask, Allow, true),
        (Allow, Ask, true),
    ] {
        let config = Config {
            permissions: vec![rule("private.png", file), image_rule("private.png", image)],
            ..Default::default()
        };
        let host = ToolHost::new(root.path(), &config)?;
        for spelling in &spellings {
            let run = host
                .execute_for_actor("image_read", json!({"path":spelling}), None, None)
                .await;
            assert!(run.image.is_none());
            let error = run.result.unwrap_err();
            assert!(is_permission_denied(&error), "{error}");
            assert_eq!(is_permission_required(&error), ask);
        }
        host.shutdown().await?;
    }
    for tool in [NativeTool::ImageRead, NativeTool::FileRead] {
        let config = Config {
            permissions: vec![PermissionRule {
                selector: PermissionSelector::native(tool),
                path: None,
                action: Deny,
            }],
            ..Default::default()
        };
        let host = ToolHost::new(root.path(), &config)?;
        assert!(
            !host
                .specs()
                .await?
                .iter()
                .any(|tool| tool.name == "image_read")
        );
        host.shutdown().await?;
    }
    Ok(())
}

#[tokio::test]
async fn file_approval_does_not_approve_instructions_or_a_changed_image() -> Result<()> {
    struct Review;
    #[async_trait::async_trait]
    impl InstructionGate for Review {
        async fn review(
            &self,
            targets: &[ProjectRelativeTarget],
            _: Option<&InstructionReviewSender>,
        ) -> Result<InstructionGateOutcome> {
            assert_eq!(targets.len(), 1);
            assert_eq!(targets[0].as_str(), "docs");
            Ok(InstructionGateOutcome::Required(
                "review nested instructions".into(),
            ))
        }
    }
    let root = tempfile::tempdir()?;
    std::fs::create_dir(root.path().join("docs"))?;
    let path = root.path().join("docs/review");
    let secret = root.path().join("other");
    std::fs::write(&path, fixture_png(4, 3))?;
    std::fs::write(&secret, fixture_png(5, 3))?;
    let config = Config {
        permissions: vec![rule("docs/**", PermissionAction::Ask)],
        ..Default::default()
    };
    let host = ToolHost::new(root.path(), &config)?.with_instruction_gate(Arc::new(Review));
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    let approvals = ApprovalSender::new(tx);
    for replace in [false, true] {
        let read = host.execute_for_actor(
            "image_read",
            json!({"path":"docs/review"}),
            Some(&approvals),
            None,
        );
        let allow = async {
            let request = rx.recv().await.unwrap();
            assert!(request.display.scope.contains("docs/review"));
            if replace {
                std::fs::remove_file(&path).unwrap();
                std::fs::hard_link(&secret, &path).unwrap();
            }
            request.reply.send(ApprovalAnswer::Once).unwrap();
        };
        let (outcome, ()) =
            tokio::time::timeout(Duration::from_secs(15), async { tokio::join!(read, allow) })
                .await
                .context("image tool review did not settle")?;
        assert!(outcome.image.is_none());
        let error = outcome.result.unwrap_err();
        assert_eq!(is_permission_required(&error), !replace, "{error}");
        if !replace {
            assert!(error.to_string().contains("review nested instructions"));
        }
    }
    host.shutdown().await
}

#[tokio::test]
async fn actor_image_is_always_separate_from_projected_tool_output() -> Result<()> {
    let root = tempfile::tempdir()?;
    std::fs::write(root.path().join("graph.bin"), fixture_png(4096, 4))?;
    std::fs::write(root.path().join("unknown"), b"UNTRUSTED")?;
    std::fs::write(root.path().join("truncated"), b"\x89PNG\r\n\x1a\nUNTRUSTED")?;
    std::fs::write(
        root.path().join("animated"),
        crate::images::fixture_animated_gif(),
    )?;
    std::fs::File::create(root.path().join("over"))?.set_len(MAX_SOURCE_BYTES as u64 + 1)?;
    let host = ToolHost::new(root.path(), &Config::default())?;
    assert!(
        host.specs()
            .await?
            .iter()
            .any(|tool| tool.name == "image_read")
    );
    let args = json!({"path":"graph.bin"});
    let response = host
        .execute_for_actor("image_read", args.clone(), None, None)
        .await;
    let image = response.image.context("checked actor pixels missing")?;
    assert_eq!(image.dimensions(), (2048, 2));
    let output = response.result?;
    assert_eq!(output, host.execute("image_read", args).await?);
    assert_eq!(
        serde_json::from_str::<Value>(&output)?,
        json!({
            "media_type":"image/png","width":2048,"height":2,"original_width":4096,"original_height":4,"scaled":true
        })
    );
    for (path, reason) in [
        ("unknown", "expected a PNG"),
        ("truncated", "could not be decoded"),
        ("animated", "animated images"),
        ("over", "20 MiB"),
    ] {
        let run = host
            .execute_for_actor("image_read", json!({"path":path}), None, None)
            .await;
        assert!(run.image.is_none());
        let failure = run.result.unwrap_err().to_string();
        assert!(
            failure.contains(reason) && !failure.contains("UNTRUSTED"),
            "{failure}"
        );
    }
    let pretend = host
        .execute_for_actor(
            "file_read",
            json!({"path":"unknown","image":"forged"}),
            None,
            None,
        )
        .await;
    assert!(pretend.image.is_none());
    host.shutdown().await
}

#[tokio::test]
async fn selected_images_use_the_file_read_target_and_recheck_after_approval() -> Result<()> {
    let root = tempfile::tempdir()?;
    let path = root.path().join("review.txt");
    std::fs::write(&path, fixture_png(4096, 4))?;
    std::fs::write(root.path().join("denied.png"), fixture_png(3, 3))?;
    let cfg = Config {
        permissions: vec![
            rule("denied.png", PermissionAction::Deny),
            rule("review.txt", PermissionAction::Ask),
        ],
        ..Default::default()
    };
    let host = ToolHost::new(root.path(), &cfg)?;
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    let answers = ApprovalSender::new(tx);
    let denied = host
        .capture_image("denied.png", Some(&answers), None)
        .await
        .unwrap_err();
    assert!(is_permission_denied(&denied) && !is_permission_required(&denied));
    assert!(rx.try_recv().is_err());
    let required = host
        .capture_image("review.txt", None, None)
        .await
        .unwrap_err();
    assert!(is_permission_required(&required));
    for replace in [false, true] {
        let read = host.capture_image("review.txt", Some(&answers), None);
        let review = async {
            let request = rx.recv().await.unwrap();
            assert!(request.display.scope.contains("review.txt"));
            if replace {
                std::fs::remove_file(&path).unwrap();
                std::fs::hard_link(root.path().join("denied.png"), &path).unwrap();
            }
            request.reply.send(ApprovalAnswer::Once).unwrap();
        };
        let (result, ()) = tokio::time::timeout(Duration::from_secs(15), async {
            tokio::join!(read, review)
        })
        .await
        .context("image read did not settle after review")?;
        if replace {
            assert!(result.is_err());
        } else {
            let image = result?;
            let original = image.block();
            assert_eq!(image.original_dimensions(), (4096, 4));
            assert_eq!(image.dimensions(), (2048, 2));
            std::fs::write(&path, fixture_png(1, 2))?;
            assert_eq!(image.block(), original);
        }
    }
    host.shutdown().await
}

#[tokio::test]
async fn invalid_private_and_over_limit_files_fail_before_pixels_leave_the_root() -> Result<()> {
    let root = tempfile::tempdir()?;
    let private = root.path().join("hidden");
    std::fs::create_dir(&private)?;
    std::fs::write(private.join("secret.png"), fixture_png(5, 5))?;
    std::fs::write(root.path().join("bad.png"), b"not an image")?;
    std::fs::File::create(root.path().join("over"))?.set_len(MAX_SOURCE_BYTES as u64 + 1)?;
    let host = ToolHost::new(root.path(), &Config::default())?
        .with_directory_exclusion(Arc::new(DirectoryExclusion::new(&private)?))?;
    for (path, reason) in [
        ("hidden/secret.png", UNREADABLE),
        ("../outside.png", UNREADABLE),
        ("bad.png", "expected a PNG"),
        ("over", "20 MiB"),
        ("", UNREADABLE),
        ("x\nINVALID", UNREADABLE),
        ("hidden", UNREADABLE),
    ] {
        let error = host.capture_image(path, None, None).await.unwrap_err();
        assert!(error.to_string().contains(reason), "{path}: {error:#}");
        assert!(!error.to_string().contains("secret.png"));
    }
    host.shutdown().await
}
