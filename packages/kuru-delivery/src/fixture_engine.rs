use crate::archive::digest;
use anyhow::{Context, Result};
use kuru_archive::zip::{self, Limits, MemberKind, WriteMember};
use serde_json::{Value, json};
use std::io::Write;

/// Generate real gzip and ZIP streams around synthetic payloads. The
/// executable itself is never run or fetched from a release.
pub(crate) fn engine(asset: &mut Value) -> Result<Vec<u8>> {
    let stem = asset["stem"]
        .as_str()
        .context("missing asset stem")?
        .to_owned();
    let binary = format!("synthetic {stem}");
    let exe = asset["executable_name"]
        .as_str()
        .context("missing executable name")?;
    let mut files = vec![
        (format!("{stem}/"), ""),
        (format!("{stem}/bin/"), ""),
        (format!("{stem}/bin/{exe}"), binary.as_str()),
        (format!("{stem}/LICENSES"), "L"),
    ];
    if let Some(notices) = asset["notices"].as_array_mut() {
        for notice in notices {
            files.push((
                format!(
                    "{stem}/{}",
                    notice["name"].as_str().context("missing notice name")?
                ),
                "N",
            ));
            notice["bytes"] = json!(1);
            notice["sha256"] = json!(digest(b"N"));
        }
    }
    let members: Vec<_> = files
        .iter()
        .map(|(name, content)| WriteMember {
            name,
            kind: if content.is_empty() {
                MemberKind::Directory
            } else {
                MemberKind::File
            },
            bytes: content.as_bytes(),
            executable: *content == binary,
        })
        .collect();
    let (payload, expanded) = if asset["format"] == "zip" {
        let sizes = members.iter().map(|m| m.bytes.len()).sum::<usize>();
        (
            zip::write(
                &members,
                Limits {
                    max_compressed_bytes: 8192,
                    max_expanded_bytes: 8192,
                    allow_ntfs_timestamps: false,
                },
            )?,
            sizes,
        )
    } else {
        let mut tar = tar::Builder::new(Vec::new());
        for member in members {
            let mut header = tar::Header::new_ustar();
            header.set_size(member.bytes.len() as u64);
            if member.kind == MemberKind::Directory {
                header.set_entry_type(tar::EntryType::Directory);
            }
            header.set_mode(
                if member.executable || member.kind == MemberKind::Directory {
                    0o755
                } else {
                    0o644
                },
            );
            header.set_cksum();
            tar.append_data(&mut header, member.name, member.bytes)?;
        }
        let data = tar.into_inner()?;
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gzip.write_all(&data)?;
        (gzip.finish()?, data.len())
    };
    for (key, bytes) in [
        ("executable", binary.as_bytes()),
        ("license", b"L".as_slice()),
    ] {
        asset[format!("{key}_bytes")] = json!(bytes.len());
        asset[format!("{key}_sha256")] = json!(digest(bytes));
    }
    asset["compressed_bytes"] = json!(payload.len());
    asset["expanded_bytes"] = json!(expanded);
    asset["archive_sha256"] = json!(digest(&payload));
    Ok(payload)
}
