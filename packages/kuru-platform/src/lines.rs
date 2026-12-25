//! Native standard handles can block indefinitely, including on shutdown.
//! A single bounded reader and writer live only for this process. They never
//! own the project or a running call. The async owner awaits each flush.
use std::io::{self, BufRead, BufReader, Read, Write};
use std::thread;
use tokio::sync::{mpsc, oneshot};

pub type Output = mpsc::Sender<(Vec<u8>, oneshot::Sender<std::io::Result<()>>)>;

fn frame(reader: &mut impl BufRead, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    let count = reader
        .take(limit.saturating_add(1) as u64)
        .read_until(b'\n', &mut bytes)?;
    if count == 0 {
        return Ok(None);
    }
    if count > limit || !bytes.ends_with(b"\n") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "oversized or unfinished line",
        ));
    }
    Ok(Some(bytes))
}

pub fn read(
    input: impl Read + Send + 'static,
    limit: usize,
) -> io::Result<mpsc::Receiver<io::Result<Vec<u8>>>> {
    let (tx, rx) = mpsc::channel(1);
    thread::Builder::new()
        .name("kuru-line-read".into())
        .spawn(move || {
            let mut reader = BufReader::new(input);
            while let Some(result) = frame(&mut reader, limit).transpose() {
                let failed = result.is_err();
                if tx.blocking_send(result).is_err() || failed {
                    break;
                }
            }
        })?;
    Ok(rx)
}

pub fn write(mut output: impl Write + Send + 'static) -> io::Result<Output> {
    let (tx, mut rx): (Output, _) = mpsc::channel(1);
    thread::Builder::new()
        .name("kuru-line-write".into())
        .spawn(move || {
            while let Some((bytes, done)) = rx.blocking_recv() {
                let result = output.write_all(&bytes).and_then(|()| output.flush());
                if done.send(result).is_err() {
                    break;
                }
            }
        })?;
    Ok(tx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, ErrorKind};

    async fn frames(input: impl Read + Send + 'static) -> Vec<Result<Vec<u8>, ErrorKind>> {
        let mut lines = read(input, 8).unwrap();
        let mut seen = Vec::new();
        while let Some(line) = lines.recv().await {
            seen.push(line.map_err(|error| error.kind()));
        }
        seen
    }

    #[tokio::test]
    async fn reads_whole_lines_until_input_ends_or_a_line_is_unusable() {
        let line = |text: &str| Ok(text.as_bytes().to_vec());
        assert_eq!(frames(Cursor::new("")).await, []);
        // The limit counts the newline. Nothing follows an unusable line.
        assert_eq!(
            frames(Cursor::new("one\n\n1234567\n")).await,
            [line("one\n"), line("\n"), line("1234567\n")]
        );
        for unusable in ["one\n12345678\nlater\n", "one\nunfinished"] {
            assert_eq!(
                frames(Cursor::new(unusable)).await,
                [line("one\n"), Err(ErrorKind::InvalidData)],
                "{unusable}"
            );
        }
    }

    /// Reports each write, and fails the one that contains `refuse`.
    struct Sink(std::sync::mpsc::Sender<Vec<u8>>);

    impl Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if bytes == b"refuse\n" {
                return Err(ErrorKind::BrokenPipe.into());
            }
            self.0.send(bytes.to_vec()).unwrap();
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn each_write_reports_its_own_result_and_an_abandoned_one_stops_the_writer() {
        let (written, seen) = std::sync::mpsc::channel();
        let output = write(Sink(written)).unwrap();
        let send = async |text: &str| {
            let (done, result) = oneshot::channel();
            output.send((text.as_bytes().to_vec(), done)).await.unwrap();
            result.await.unwrap().map_err(|error| error.kind())
        };
        assert_eq!(send("first\n").await, Ok(()));
        assert_eq!(send("refuse\n").await, Err(ErrorKind::BrokenPipe));
        assert_eq!(send("second\n").await, Ok(()));
        // The caller gave up, so no later line may follow this one out.
        let (abandoned, result) = oneshot::channel();
        drop(result);
        output.send((b"third\n".to_vec(), abandoned)).await.unwrap();
        output.closed().await;
        let lines: Vec<_> = seen.iter().collect();
        assert_eq!(lines, [&b"first\n"[..], b"second\n", b"third\n"]);
    }
}
