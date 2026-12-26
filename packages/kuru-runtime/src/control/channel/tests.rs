use super::*;

fn delivery() -> Delivery<'static> {
    Delivery {
        source: ChannelSource {
            channel: "fixture".into(),
            conversation: "room:1".into(),
            scheduled: false,
        },
        installation: "bot",
        sender: "a",
        event: "bc",
    }
}

#[test]
fn delivery_identity_uses_all_five_components_without_boundary_aliases() -> Result<()> {
    let id = delivery().turn()?;
    assert_eq!(id, delivery().turn()?);
    let mut other = delivery();
    other.source.scheduled = true;
    assert_ne!(id, other.turn()?);
    assert!(admit("session".into(), other, "check in".into(), Some(100)).is_err());
    let mut other = delivery();
    other.source.channel = "other".into();
    assert_ne!(id, other.turn()?);
    let mut other = delivery();
    other.source.conversation = "elsewhere".into();
    assert_ne!(id, other.turn()?);
    for different in [
        Delivery {
            installation: "bot-two",
            ..delivery()
        },
        Delivery {
            sender: "ab",
            event: "c",
            ..delivery()
        },
        Delivery {
            sender: "owner",
            ..delivery()
        },
        Delivery {
            event: "bc1",
            ..delivery()
        },
    ] {
        assert_ne!(id, different.turn()?);
    }
    for invalid in ["", "bc\0", "id\n", &"c".repeat(257)] {
        ensure!(
            Delivery {
                event: invalid,
                ..delivery()
            }
            .turn()
            .is_err()
        );
    }
    ensure!(admit("s".into(), delivery(), " ".into(), None).is_err());
    Ok(())
}

#[tokio::test]
async fn a_channel_cannot_steer_or_see_new_instructions() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use crate::control::review::Request;
        use kuru_connectors::InstructionReviewSender;

        let (admitted, mut reviewer) =
            admit("s".into(), delivery(), "hello".into(), Some(TEXT_LIMIT))?;
        ensure!(!admitted.local && admitted.active.inbox.offer("additional").is_none());
        let (send, mut receive) = tokio::sync::mpsc::channel(1);
        let sender = InstructionReviewSender::new(send);
        let mut pending = Box::pin(sender.ask("private instructions".into(), true));
        let request = tokio::select! {
            _ = &mut pending => anyhow::bail!("instruction gate skipped"),
            Some(request) = receive.recv() => request,
            _ = tokio::time::sleep(crate::tests::TURN_SETTLEMENT) => anyhow::bail!("instruction query did not reach the control driver"),
        };
        admitted.host.review(Request::Instructions(request));
        ensure!(reviewer.0.reviews.try_recv().is_err());
        ensure!(
            tokio::time::timeout(crate::tests::TURN_SETTLEMENT, pending)
                .await?
                .is_none()
        );
        Ok(())
    })
    .await
}
