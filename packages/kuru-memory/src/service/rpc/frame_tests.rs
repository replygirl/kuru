use super::*;
use tokio::io::{AsyncWriteExt, DuplexStream, duplex};
use tokio::time::sleep;

// Stall neither endpoint for a full interval. Backpressure carries each
// delay to the production writer, including a fragmented length header.
async fn transfer(value: &impl Serialize, peer: &mut DuplexStream) -> Result<()> {
    let (mut sender, mut relay) = duplex(3);
    let send = async {
        write_frame(&mut sender, value, OPERATION_FRAME_LIMIT, OPERATION_TIMEOUT).await?;
        sender.shutdown().await?;
        Ok::<_, anyhow::Error>(())
    };
    let forward = async {
        let mut bytes = [0; 3];
        loop {
            let received = relay.read(&mut bytes).await?;
            if received == 0 {
                return Ok::<_, anyhow::Error>(());
            }
            sleep(OPERATION_TIMEOUT / 3).await;
            peer.write_all(&bytes[..received]).await?;
        }
    };
    tokio::try_join!(send, forward)?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn authenticated_transfers_outlive_their_silence_window() -> Result<()> {
    let request = ServiceRequest::with_id("current", Uuid::new_v4(), ServiceCall::Revision);
    let (mut client, mut owner) = duplex(8);
    let permits = Arc::new(Semaphore::new(1));
    let began = Instant::now();
    let send = async {
        // Waiting for the first byte on an idle attachment has no deadline.
        sleep(OPERATION_TIMEOUT * 2).await;
        transfer(&request, &mut client).await
    };
    let (_, received) = tokio::try_join!(send, read_next(&mut owner, permits.clone()))?;
    let (actual, guard) = received.context("request lost")?;
    assert_eq!(serde_json::to_vec(&actual)?, serde_json::to_vec(&request)?);
    assert_eq!(permits.available_permits(), 0);
    assert!(began.elapsed() > OPERATION_TIMEOUT * 3);
    let reply = ServiceReply {
        id: actual.id,
        generation: actual.generation,
        response: ServiceResponse::Success(Box::new(ServiceValue::Unit)),
    };
    let began = Instant::now();
    let (_, response) = tokio::try_join!(
        transfer(&reply, &mut owner),
        progress::read_reply(&mut client, &request)
    )?;
    assert!(matches!(resolve_response(response)?, ServiceValue::Unit));
    assert!(began.elapsed() > OPERATION_TIMEOUT);
    drop(guard);
    assert_eq!(permits.available_permits(), 1);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn stalled_or_invalid_operation_frames_release_admission() -> Result<()> {
    for (admission, prefix) in [
        (1, &[0][..]),         // Incomplete header
        (0, &[0, 0, 0, 2]),    // No frame memory
        (1, &[0, 0, 0, 2, 1]), // Incomplete payload
    ] {
        let permits = Arc::new(Semaphore::new(admission));
        let (mut client, mut owner) = duplex(16);
        client.write_all(prefix).await?;
        let began = Instant::now();
        let error = read_next(&mut owner, permits.clone()).await.unwrap_err();
        assert!(error.is::<tokio::time::error::Elapsed>(), "{error:#}");
        assert!(began.elapsed() >= OPERATION_TIMEOUT);
        assert_eq!(permits.available_permits(), admission);
    }
    let permits = Arc::new(Semaphore::new(1));
    for invalid in [0, u32::MAX] {
        let header = invalid.to_be_bytes();
        let error = read_next(&mut header.as_slice(), permits.clone())
            .await
            .unwrap_err();
        assert!(error.to_string().contains("exceeds its limit"), "{error:#}");
        assert_eq!(permits.available_permits(), 1);
    }
    let error = read_next(&mut &[0, 0, 0, 2, 1][..], permits.clone())
        .await
        .unwrap_err();
    assert!(super::super::is_peer_closed(&error), "{error:#}");
    assert_eq!(permits.available_permits(), 1);
    let (mut client, _owner) = duplex(1);
    let error = write_frame(
        &mut client,
        &ServiceCall::Revision,
        OPERATION_FRAME_LIMIT,
        OPERATION_TIMEOUT,
    )
    .await
    .unwrap_err();
    assert!(
        error.to_string().contains("frame write deadline"),
        "{error:#}"
    );
    Ok(())
}
