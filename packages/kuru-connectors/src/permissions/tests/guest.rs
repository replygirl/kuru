use super::*;
use crate::{ToolHost, is_permission_denied, is_permission_required};
use serde_json::json;

const CONTENT: &str = "guest authorization fixture";

fn checked(directory: &TempDir, root: &Directory, config: &Config) -> Result<PermissionBinding> {
    let snapshot =
        ConfigSnapshot::parse(None, directory.path(), None, InvocationOverrides::default())?;
    PermissionBinding::checked(root, snapshot.manifest().full_digest(), config)
}

fn rule(action: PermissionAction) -> PermissionRule {
    PermissionRule {
        action,
        selector: PermissionSelector::native(NativeTool::FileRead),
        path: None,
    }
}

/// The same actor call and arguments run under each service. The response
/// to an actual scoped request is the only varying input.
async fn read(host: &ToolHost, file: &str, answer: Option<ApprovalAnswer>) -> Result<String> {
    let args = json!({"path":file});
    let Some(answer) = answer else {
        return host
            .execute_for_actor("file_read", args, None, None)
            .await
            .result;
    };
    let (send, mut receive) = mpsc::channel(1);
    let sender = ApprovalSender::new(send);
    let mut call = Box::pin(host.execute_for_actor("file_read", args, Some(&sender), None));
    let request = tokio::select! {
        _ = &mut call => panic!("the invocation skipped its required review"),
        Some(request) = receive.recv() => request,
        _ = tokio::time::sleep(std::time::Duration::from_secs(10)) => anyhow::bail!("no permission request arrived for {file}"),
    };
    assert_eq!(request.scope.target().unwrap().as_str(), file);
    request.reply.send(answer).unwrap();
    call.await.result
}

#[tokio::test]
async fn session_and_saved_file_grants_remain_the_owners() -> Result<()> {
    let (directory, root, mut config, _) = fixture();
    let root = Arc::new(root);
    config.permissions = vec![rule(PermissionAction::Ask)];
    let binding = checked(&directory, &root, &config)?;
    let owner = Arc::new(PermissionService::new(
        config.clone(),
        binding.clone(),
        Arc::new(MemoryStore::default()),
    )?);
    let usual = ToolHost::with_permission_service(root.clone(), &config, owner.clone())?;
    for (file, answer) in [
        ("session.txt", ApprovalAnswer::Session),
        ("saved.txt", ApprovalAnswer::Always),
    ] {
        tokio::fs::write(directory.path().join(file), CONTENT).await?;
        assert!(read(&usual, file, Some(answer)).await?.contains(CONTENT));
        let guest = Arc::new(PermissionService::guest(config.clone(), binding.clone())?);
        let restricted = ToolHost::with_permission_service(root.clone(), &config, guest.clone())?;
        assert_eq!(owner.binding(), guest.binding());
        assert!(read(&usual, file, None).await?.contains(CONTENT));
        for invalid in [
            None,
            Some(ApprovalAnswer::Session),
            Some(ApprovalAnswer::Always),
        ] {
            let refusal = read(&restricted, file, invalid).await.unwrap_err();
            assert!(is_permission_required(&refusal));
            assert!(!format!("{refusal:#}").contains(CONTENT));
        }
        let denied = read(&restricted, file, Some(ApprovalAnswer::Deny))
            .await
            .unwrap_err();
        assert!(is_permission_denied(&denied) && !is_permission_required(&denied));
        assert!(
            read(&restricted, file, Some(ApprovalAnswer::Once))
                .await?
                .contains(CONTENT)
        );
        assert!(is_permission_required(
            &read(&restricted, file, None).await.unwrap_err()
        ));
        let state = guest.inspect()?;
        assert!(state.session.is_empty() && state.persistent.is_empty());
        assert!(read(&usual, file, None).await?.contains(CONTENT));
    }
    let state = owner.inspect()?;
    assert_eq!(state.session.len(), 1);
    assert_eq!(state.persistent.len(), 1);
    Ok(())
}

#[tokio::test]
async fn guest_obeys_normal_rules_defaults_and_checked_workspace() -> Result<()> {
    let (directory, root, mut config, binding) = fixture();
    let root = Arc::new(root);
    let (_other, foreign, _, _) = fixture();
    let name = "allowed.txt";
    tokio::fs::write(directory.path().join(name), CONTENT).await?;
    for action in [
        None,
        Some(PermissionAction::Allow),
        Some(PermissionAction::Deny),
    ] {
        config.permissions = action.map(rule).into_iter().collect();
        let selected = checked(&directory, &root, &config)?;
        let guest = Arc::new(PermissionService::guest(config.clone(), selected)?);
        assert!(guest.validate_context(&foreign, &config).is_err());
        let host = ToolHost::with_permission_service(root.clone(), &config, guest)?;
        let result = read(&host, name, None).await;
        if action == Some(PermissionAction::Deny) {
            let denied = result.unwrap_err();
            assert!(is_permission_denied(&denied) && !is_permission_required(&denied));
        } else {
            assert!(result?.contains(CONTENT));
        }
    }
    config.allow_shell = true;
    assert!(PermissionService::guest(config, binding).is_err());
    Ok(())
}
