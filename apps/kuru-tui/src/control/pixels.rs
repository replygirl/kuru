//! Each messaging event has at most one normalized image. Recheck it at
//! the driver, requiring the same bytes for journal identity on redelivery.
use super::{Input, Output};
use anyhow::{Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use kuru_connectors::images::{Attachments, MAX_MESSAGE_IMAGE_BYTES, PreparedImage};
use kuru_core::ContentBlock;
use serde_json::Value;

const CHUNK: usize = 256 * 1024;

pub(crate) fn encode(images: &Attachments) -> Result<String> {
    match images.items() {
        [] => Ok(String::new()),
        [image] => match image.block() {
            ContentBlock::Image { data_base64, .. } => Ok(data_base64.as_str().to_owned()),
            _ => bail!("invalid prepared image"),
        },
        _ => bail!("only one channel image is supported"),
    }
}

pub(crate) async fn write(output: &mut Output, data: &str) -> Result<()> {
    for bytes in data.as_bytes().chunks(CHUNK) {
        output
            .send(&Value::String(std::str::from_utf8(bytes)?.to_owned()))
            .await?;
    }
    Ok(())
}

pub(crate) async fn read(input: &mut Input, size: usize) -> Result<Attachments> {
    let mut images = Attachments::default();
    if size == 0 {
        return Ok(images);
    }
    ensure!(size <= MAX_MESSAGE_IMAGE_BYTES, "channel image too large");
    let mut data = String::with_capacity(size);
    while data.len() < size {
        let Value::String(piece) = input.handshake().await? else {
            bail!("missing image bytes")
        };
        ensure!(
            piece.is_ascii() && piece.len() == CHUNK.min(size - data.len()),
            "invalid image frame"
        );
        data.push_str(&piece);
    }
    let (data, bytes) =
        tokio::task::spawn_blocking(move || STANDARD.decode(&data).map(|bytes| (data, bytes)))
            .await??;
    images.push(PreparedImage::from_bytes(bytes).await?)?;
    ensure!(encode(&images)? == data, "changed channel image");
    Ok(images)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::{
        endpoint::{Endpoint, Route, channel},
        io,
    };
    use kuru_connectors::images::fixture_png;
    use kuru_platform::fs::Directory;
    use uuid::Uuid;

    #[tokio::test]
    async fn private_channel_image_limits_and_identity_survive_local_frames() -> Result<()> {
        kuru_memory::test_support::closing(async {
            let temp = tempfile::tempdir()?;
            let data = Directory::ensure_private(&temp.path().join("private"))?;
            let session = Uuid::new_v4().to_string();
            let mut endpoint = Endpoint::bind(&data, "scope", &session)?;
            let mut source = Attachments::default();
            source.push(PreparedImage::from_bytes(fixture_png(7, 3)).await?)?;
            let png = encode(&source)?;
            ensure!(!png.is_empty());
            source.push(PreparedImage::from_bytes(fixture_png(4, 9)).await?)?;
            ensure!(encode(&source).is_err());
            let receive = async {
                let (socket, record) = endpoint.accept().await?;
                let (mut input, mut output) = io::socket(socket);
                ensure!(record.authenticate(&mut input, &mut output).await? == Route::Channel);
                ensure!(read(&mut input, 0).await?.items().is_empty());
                ensure!(read(&mut input, MAX_MESSAGE_IMAGE_BYTES + 1).await.is_err());
                ensure!(encode(&read(&mut input, png.len()).await?)? == png);
                ensure!(read(&mut input, 4).await.is_err());
                ensure!(read(&mut input, 4).await.is_err());
                ensure!(read(&mut input, CHUNK + 4).await.is_err());
                ensure!(encode(&read(&mut input, png.len()).await?)? == png);
                output.send(&Value::Bool(true)).await
            };
            let send = async {
                let (mut input, mut output) =
                    channel(data.path().to_owned(), "scope", &session).await?;
                write(&mut output, &png).await?;
                output.send(&Value::Bool(false)).await?;
                write(&mut output, "bad").await?;
                write(&mut output, &"A".repeat(CHUNK + 4)).await?;
                write(&mut output, &png).await?;
                ensure!(input.handshake().await? == Value::Bool(true));
                Ok::<_, anyhow::Error>(())
            };
            tokio::time::timeout(std::time::Duration::from_secs(30), async {
                tokio::try_join!(receive, send)
            })
            .await??;
            Ok(())
        })
        .await
    }
}
