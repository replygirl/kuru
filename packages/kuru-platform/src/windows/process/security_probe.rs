//! Probe the native Windows environment inside controlled platform tests.
//! No production process, caller configuration or credential store uses it.

use super::{Attributes, invalid};
use flatbuffers::FlatBufferBuilder;
use std::{
    io,
    path::{Component, Path, Prefix},
};

mod fixtures;
mod native;

pub(super) use native::{Environment, SUSPENDED, own};

/// These paths come only from the fixture's existing on-disk directories.
/// The Windows contract requires absolute, fully qualified names.
fn checked(path: &Path) -> io::Result<&str> {
    let name = path
        .to_str()
        .ok_or_else(|| invalid("expected Unicode fixture path"))?;
    let mut parts = path.components();
    if !matches!(parts.next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        || !matches!(parts.next(), Some(Component::RootDir))
        || parts.next().is_none()
        || name.contains(['/', '\0', '*', '?'])
        || name.split('\\').any(|s| matches!(s, "." | ".." | ""))
    {
        return Err(invalid(
            "expected a local absolute fixture path below a volume root",
        ));
    }
    Ok(name)
}

// Field offsets from Microsoft's ProcessSecurityEnvironment.fbs, schema
// 1.0. The environment contains no custom executable, network proxy or
// blanket capability list. Each vector contains only controlled fixture paths.
fn specification(
    readonly: &[&Path],
    writable: &[&Path],
    denied: &[&Path],
    internet: bool,
) -> io::Result<Vec<u8>> {
    if denied.is_empty() || readonly.is_empty() && writable.is_empty() {
        return Err(invalid("incomplete native fixture policy"));
    }
    // An explicit child grant would reopen a withheld ancestor on Windows.
    if writable
        .iter()
        .chain(readonly)
        .any(|root| denied.iter().any(|deny| root.starts_with(deny)))
    {
        return Err(invalid("explicit grant inside withheld path"));
    }
    let mut builder = FlatBufferBuilder::new();
    let mut lists = Vec::new();
    for (field, paths) in [(12, writable), (14, readonly), (16, denied)] {
        if paths.is_empty() {
            continue;
        }
        let mut offsets = Vec::new();
        for path in paths {
            offsets.push(builder.create_string(checked(path)?));
        }
        lists.push((field, builder.create_vector(&offsets)));
    }
    let capability = internet.then(|| builder.create_string("internetClient"));
    let endpoint = builder.start_table();
    // FilterAction is a byte with deny = 0 and allow = 1. The operating
    // system's private-network and loopback capabilities stay absent.
    builder.push_slot_always(4, u8::from(internet));
    let endpoint = builder.end_table(endpoint);
    let network = builder.start_table();
    builder.push_slot_always(6, endpoint);
    let network = builder.end_table(network);
    let profile = builder.start_table();
    // The inline schema version is exactly two little-endian u16s, 1 and 0.
    builder.push_slot_always(4, 1_u32);
    if let Some(capability) = capability {
        builder.push_slot_always(6, capability);
    }
    for (field, paths) in lists {
        builder.push_slot_always(field, paths);
    }
    builder.push_slot_always(18, network);
    let profile = builder.end_table(profile);
    builder.finish(profile, Some("PSEC"));
    Ok(builder.finished_data().to_owned())
}

#[test]
fn fixture_policy_is_explicit_and_has_the_expected_native_layout() -> io::Result<()> {
    let root = Path::new(r"C:\work テスト");
    let private = root.join("private");
    for bad in [
        "file",
        r"C:\",
        r"C:folder",
        r"C:\data\..\escape",
        r"\\host\share\app",
        "C:\\bad\0value",
    ] {
        assert!(checked(Path::new(bad)).is_err(), "{bad:?}");
    }
    assert!(specification(&[], &[root], &[], false).is_err());
    assert!(specification(&[], &[&private.join("reopen")], &[&private], true).is_err());
    for internet in [false, true] {
        for writes in [false, true] {
            let paths = [root];
            let bytes = if writes {
                specification(&[], &paths, &[&private], internet)?
            } else {
                specification(&paths, &[], &[&private], internet)?
            };
            assert_eq!(&bytes[4..8], b"PSEC");
            // Independent inspection of our small, locally generated buffer.
            let word = |p: usize| u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap()) as usize;
            let offset = |p| p + word(p);
            let field = |table, index| {
                let p = table - word(table) + index;
                let off = u16::from_le_bytes(bytes[p..p + 2].try_into().unwrap()) as usize;
                (off > 0).then_some(table + off)
            };
            let profile = offset(0);
            assert_eq!(word(field(profile, 4).unwrap()), 1);
            assert_eq!(field(profile, 6).is_some(), internet);
            assert_eq!(field(profile, 12).is_some(), writes);
            assert_eq!(field(profile, 14).is_some(), !writes);
            let first_path = |index| {
                let vector = offset(field(profile, index).unwrap());
                assert_eq!(word(vector), 1);
                let value = offset(vector + 4);
                std::str::from_utf8(&bytes[value + 4..value + 4 + word(value)]).unwrap()
            };
            assert_eq!(first_path(if writes { 12 } else { 14 }), checked(root)?);
            assert_eq!(first_path(16), checked(&private)?);
            let network = offset(field(profile, 18).unwrap());
            let egress = offset(field(network, 6).unwrap());
            assert_eq!(bytes[field(egress, 4).unwrap()], u8::from(internet));
        }
    }
    Ok(())
}
