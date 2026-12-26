use super::*;

#[tokio::test(start_paused = true)]
async fn slow_standard_reader_makes_progress_but_must_acknowledge_flush() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (tx, mut frames) = mpsc::channel(1);
        let mut output = Output::Stdio(tx);
        let bytes = vec![b'x'; 12_288];
        let read = async {
            let (frame, flushed, progress) = frames.recv().await.unwrap();
            assert_eq!(frame, bytes);
            for sent in [4096, 8192, frame.len()] {
                tokio::time::sleep(TIMEOUT / 2).await;
                if let Some(progress) = &progress {
                    progress.send_replace(sent);
                }
            }
            let _ = flushed.send(Ok(()));
        };
        let (sent, ()) = tokio::join!(output.write(bytes.clone()), read);
        sent?;

        let stalled = async {
            let (_, flushed, progress) = frames.recv().await.unwrap();
            progress.unwrap().send_replace(1);
            tokio::time::sleep(TIMEOUT * 2).await;
            assert!(flushed.send(Ok(())).is_err());
        };
        let (result, ()) = tokio::join!(output.write(vec![1]), stalled);
        assert!(result.unwrap_err().to_string().contains("stopped reading"));
        Ok(())
    })
    .await
}

#[tokio::test(start_paused = true)]
async fn handshake_observes_reads_and_still_refuses_silence() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (progress, changes) = watch::channel(0);
        let mut reader = Tracked(b"true\n".as_slice(), progress);
        let (sender, frames) = mpsc::channel(1);
        let mut input = Input::Stdio(frames, changes);
        let feed = async {
            let mut line = Vec::new();
            let mut buf = [0; 2];
            for _ in 0..3 {
                tokio::time::sleep(TIMEOUT / 2).await;
                let count = std::io::Read::read(&mut reader, &mut buf)?;
                line.extend_from_slice(&buf[..count]);
            }
            sender.send(Ok(line)).await?;
            Ok::<_, anyhow::Error>(())
        };
        let (value, ()) = tokio::try_join!(input.handshake(), feed)?;
        assert_eq!(value, Value::Bool(true));
        assert!(
            input
                .handshake()
                .await
                .unwrap_err()
                .to_string()
                .contains("timed out")
        );
        Ok(())
    })
    .await
}

#[tokio::test(start_paused = true)]
async fn local_lines_survive_selection_and_require_an_end() -> Result<()> {
    kuru_memory::test_support::closing(async {
        let (a, mut b) = tokio::io::duplex(64);
        let mut reader = BufReader::new(a);
        let mut bytes = Vec::new();
        let feed = async {
            for fragment in [b"a".as_slice(), b"b", b"c\nnext\nprefix"] {
                tokio::time::sleep(TIMEOUT / 2).await;
                b.write_all(fragment).await?;
            }
            Ok::<_, anyhow::Error>(())
        };
        let (first, ()) = tokio::try_join!(read_line(&mut reader, &mut bytes, true), feed)?;
        assert_eq!(first.unwrap(), b"abc\n");
        assert_eq!(
            read_line(&mut reader, &mut bytes, false).await?.unwrap(),
            b"next\n"
        );
        // A competing event cancels an ordinary read. Its partial prefix stays.
        assert!(
            timeout(TIMEOUT * 2, read_line(&mut reader, &mut bytes, false))
                .await
                .is_err()
        );
        b.write_all(b"-end\n").await?;
        assert_eq!(
            read_line(&mut reader, &mut bytes, false).await?.unwrap(),
            b"prefix-end\n"
        );
        assert!(
            read_line(&mut reader, &mut bytes, true)
                .await
                .unwrap_err()
                .to_string()
                .contains("timed out")
        );
        b.write_all(b"x").await?;
        drop(b);
        assert!(read_line(&mut reader, &mut bytes, true).await.is_err());
        let mut exact = vec![0; LIMIT];
        exact[LIMIT - 1] = b'\n';
        assert_eq!(
            read_line(&mut exact.as_slice(), &mut Vec::new(), true)
                .await?
                .unwrap(),
            exact
        );
        let mut over = vec![0; LIMIT + 1];
        over[LIMIT] = b'\n';
        assert!(
            read_line(&mut over.as_slice(), &mut Vec::new(), false)
                .await
                .is_err()
        );
        Ok(())
    })
    .await
}

#[tokio::test(start_paused = true)]
async fn local_output_waits_for_progress_and_rejects_a_blocked_pipe() -> Result<()> {
    kuru_memory::test_support::closing(async {
        use tokio::io::AsyncReadExt;
        let (mut a, mut b) = tokio::io::duplex(1);
        let drain = async {
            for expected in b"line\n" {
                tokio::time::sleep(TIMEOUT / 2).await;
                assert_eq!(b.read_u8().await?, *expected);
            }
            Ok::<_, anyhow::Error>(())
        };
        tokio::try_join!(write_line(&mut a, b"line\n"), drain)?;
        assert!(
            write_line(&mut a, b"stop\n")
                .await
                .unwrap_err()
                .to_string()
                .contains(STOPPED)
        );
        Ok(())
    })
    .await
}
