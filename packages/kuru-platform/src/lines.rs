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
