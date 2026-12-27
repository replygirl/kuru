//! A public archive requested by the installer. Only the reviewed document
//! inside the archive can later become part of the user's configuration.
use super::{FETCH_IDLE, PublicResolver, Resolver, Url, bounded_bytes, request};
use anyhow::{Context, Result, ensure};
use reqwest::{StatusCode, header};

pub const MAX_PACKAGE_ARCHIVE_BYTES: usize = 8 * 1024 * 1024;

pub struct PackageSource {
    url: Url,
    revision: Option<String>,
}

impl PackageSource {
    /// Accept direct public HTTPS links and full GitHub commit coordinates.
    /// Never read local configuration or credentials to interpret a source.
    pub fn parse(value: &str) -> Result<Self> {
        ensure!(
            value.len() <= 4096 && !value.chars().any(|c| c.is_control() || c.is_whitespace()),
            "invalid package address"
        );
        if let Some(coordinate) = value.strip_prefix("github:") {
            let (repository, revision) = coordinate
                .split_once('@')
                .context("expected github:OWNER/REPO@COMMIT")?;
            let (owner, repo) = repository
                .split_once('/')
                .context("expected github:OWNER/REPO@COMMIT")?;
            ensure!(
                (1..=39).contains(&owner.len())
                    && owner
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && !owner.starts_with('-')
                    && !owner.ends_with('-')
                    && (1..=100).contains(&repo.len())
                    && !matches!(repo, "." | "..")
                    && repo
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b)),
                "invalid package repository"
            );
            ensure!(
                revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()),
                "expected a full 40-digit GitHub commit ID"
            );
            let revision = revision.to_ascii_lowercase();
            let url = Url::parse(&format!(
                "https://codeload.github.com/{owner}/{repo}/tar.gz/{revision}"
            ))?;
            return Ok(Self {
                url,
                revision: Some(revision),
            });
        }

        let authority = value
            .strip_prefix("https://")
            .and_then(|s| s.split('/').next())
            .context("expected a direct public HTTPS archive")?;
        ensure!(
            !authority.is_empty() && !authority.contains('@') && !value.contains(['\\', '?', '#']),
            "package address cannot include credentials, query parameters or fragments"
        );
        Ok(Self {
            url: super::parse_url(value)?,
            revision: None,
        })
    }

    /// A pinned source must supply the same revision in its archive.
    pub fn revision(&self) -> Option<&str> {
        self.revision.as_deref()
    }

    pub async fn download(&self) -> Result<Vec<u8>> {
        download(&self.url, &PublicResolver, MAX_PACKAGE_ARCHIVE_BYTES).await
    }
}

pub(super) async fn download(url: &Url, resolver: &impl Resolver, limit: usize) -> Result<Vec<u8>> {
    let response = request(url, resolver, FETCH_IDLE).await?;
    ensure!(
        response.status() == StatusCode::OK
            && !response.headers().contains_key(header::CONTENT_RANGE),
        "expected a complete package archive from a direct address (HTTP {})",
        response.status().as_u16()
    );
    bounded_bytes(response, limit).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web_fetch::tests::{FixtureResolver, received, response, serve_once};
    use std::time::Duration;

    #[tokio::test]
    async fn direct_archive_or_exact_hosted_revision_only() -> Result<()> {
        let revision = "d6f0686d4c15abbfc289350d9619c329c095afa9";
        let source = PackageSource::parse(&format!(
            "github:abc-123/notes.v1@{}",
            revision.to_ascii_uppercase()
        ))?;
        assert_eq!(source.revision(), Some(revision));
        assert_eq!(
            source.url.as_str(),
            format!("https://codeload.github.com/abc-123/notes.v1/tar.gz/{revision}")
        );

        for repository in [
            "a", "a/b/c", "a/..", "a/.", "a/b%2Fc", "a/b?c", "/b", "a/", "-a/b",
        ] {
            assert!(PackageSource::parse(&format!("github:{repository}@{revision}")).is_err());
        }
        for address in [
            "github:one/two",
            "github:one/two@main",
            "github:one/two@d6f0686",
            "github:one/two@zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
            "http://public.fixture/pkg",
            "https:///no-host",
            "https://@public.fixture/",
            "https://u:p@public.fixture/",
            "https://public.fixture/pkg?a=token",
            "https://public.fixture/pkg#token",
            "https://public.fixture\\path",
            "https://pub\nlic.fixture/",
        ] {
            assert!(PackageSource::parse(address).is_err());
        }
        let direct = PackageSource::parse("https://127.0.0.1/fixture.tar.gz")?;
        assert_eq!(direct.revision(), None);
        assert!(
            direct
                .download()
                .await
                .unwrap_err()
                .to_string()
                .contains("not a public address")
        );
        Ok(())
    }

    async fn exchange(wire: Vec<u8>, limit: usize) -> (Result<Vec<u8>>, String) {
        let (address, task) = serve_once(wire, Duration::ZERO).await;
        let url = Url::parse(&format!("http://public.fixture:{}/notes", address.port())).unwrap();
        let resolver = FixtureResolver::default().route("public.fixture", address);
        let result = download(&url, &resolver, limit).await;
        (result, received(task).await)
    }

    #[tokio::test]
    async fn bounded_archive_bytes_are_neither_decoded_nor_projected() -> Result<()> {
        let mut reply = response("200 OK", "Content-Encoding: identity\r\n", "abc");
        let content = [0x1f, 0x8b, 0xff];
        let offset = reply.len() - content.len();
        reply[offset..].copy_from_slice(&content);
        let (result, request) = exchange(reply, content.len()).await;
        assert_eq!(result?, content);
        let request = request.to_ascii_lowercase();
        assert!(request.starts_with("get /notes http/1.1"));
        assert!(request.contains("accept-encoding: identity"));
        assert!(!request.contains("authorization:") && !request.contains("cookie:"));
        Ok(())
    }

    #[tokio::test]
    async fn no_redirect_partial_archive_encoding_or_overrun() {
        for reply in [
            response(
                "302 Found",
                "Location: https://other.fixture/escape\r\n",
                "",
            ),
            response("404 Not Found", "", ""),
            response("206 Partial Content", "", "ok"),
            response("200 OK", "Content-Range: bytes 0-1/5\r\n", "ok"),
            response("200 OK", "Content-Encoding: gzip\r\n", "ok"),
            response(
                "200 OK",
                "Content-Encoding: identity\r\nContent-Encoding: br\r\n",
                "ok",
            ),
            response("200 OK", "", "1234"),
            b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nab".to_vec(),
            b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nab\r\n2\r\ncd\r\n0\r\n\r\n"
                .to_vec(),
        ] {
            let (result, _) = exchange(reply, 3).await;
            assert!(result.is_err(), "{result:?}");
        }
    }
}
