use super::*;
use flate2::{Compression, write::GzEncoder};
use std::io::Write;
use tar::{Builder, EntryType, Header};

const LIMITS: Limits = Limits {
    max_compressed_bytes: 64 * 1024,
    max_expanded_bytes: 128 * 1024,
    max_records: 16,
};

fn stream(items: &[(&str, u8, &[u8])]) -> Result<Vec<u8>> {
    let mut builder = Builder::new(Vec::new());
    for &(name, kind, data) in items {
        let mut header = Header::new_ustar();
        // The builder's path setter would refuse or normalize unsafe names.
        header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
        header.set_entry_type(EntryType::new(kind));
        if matches!(kind, b'1' | b'2') {
            header.set_link_name("target")?;
        }
        header.set_size(data.len() as u64);
        header.set_cksum();
        builder.append(&header, data)?;
    }
    Ok(builder.into_inner()?)
}

fn compress(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(bytes)?;
    Ok(encoder.finish()?)
}

fn rejected(items: &[(&str, u8, &[u8])]) -> Result<()> {
    let input = compress(&stream(items)?)?;
    ensure!(
        Archive::open(&input, LIMITS).is_err(),
        "accepted invalid entries {items:?}"
    );
    Ok(())
}

#[test]
fn reads_a_complete_source_tree_at_the_exact_limits() -> Result<()> {
    let revision = "d6f0686d44d11223344556677889900aabbccffe";
    let comment = format!("52 comment={revision}\n");
    let raw = stream(&[
        ("pax_global_header", b'g', comment.as_bytes()),
        ("./", b'5', b""),
        ("./project/", b'5', b""),
        ("project/empty", b'0', b""),
        ("project/note", b'0', b"field notes\n"),
        ("project/blob", b'0', &[0xff, 0, 3]),
    ])?;
    let input = compress(&raw)?;
    let limits = Limits {
        max_compressed_bytes: input.len(),
        max_expanded_bytes: raw.len(),
        max_records: 6,
    };
    let archive = Archive::open(&input, limits)?;
    assert_eq!(archive.comment(), Some(revision));
    assert_eq!(
        archive.names().collect::<Vec<_>>(),
        ["project/blob", "project/empty", "project/note"]
    );
    assert_eq!(
        archive.get("project/note"),
        Some(b"field notes\n".as_slice())
    );
    assert_eq!(archive.get("project/empty"), Some(b"".as_slice()));
    assert_eq!(archive.get("project/blob"), Some([0xff, 0, 3].as_slice()));
    assert!(archive.get("project").is_none());
    for smaller in [
        Limits {
            max_records: 5,
            ..limits
        },
        Limits {
            max_expanded_bytes: raw.len() - 1,
            ..limits
        },
        Limits {
            max_compressed_bytes: input.len() - 1,
            ..limits
        },
    ] {
        assert!(Archive::open(&input, smaller).is_err());
    }
    Ok(())
}

#[test]
fn refuses_unsafe_unused_members_and_conflicting_directory_trees() -> Result<()> {
    let first = ("manifest", b'0', b"text".as_slice());
    for name in [
        "manifest",
        "./manifest",
        "a/../b",
        "a/./b",
        "",
        "/abs",
        "a//b",
        "file/",
        "C:x",
        "a\\b",
        "control\n",
        "manifest/child",
    ] {
        rejected(&[first, (name, b'0', b"")])?;
    }
    for &code in b"12346LKxg" {
        rejected(&[first, ("other", code, b"")])?;
    }
    rejected(&[first, ("manifest/", b'5', b"")])?;
    rejected(&[first, ("dir/", b'5', b"payload")])?;
    rejected(&[("dir", b'5', b""), ("dir/", b'5', b""), first])?;
    rejected(&[("dir/", b'5', b"")])?;
    rejected(&[("manifest/child", b'0', b""), first])?;
    for metadata in [
        b"12 path=bad\n".as_slice(),
        b"91 comment=hello\n",
        b"16 comment=hello",
        b"14 comment=x\ny\n",
        &[0; 1025],
    ] {
        rejected(&[("pax_global_header", b'g', metadata), first])?;
    }
    Ok(())
}

#[test]
fn checks_the_whole_stream_even_after_the_requested_file() -> Result<()> {
    let raw = stream(&[("./one", b'0', b"ok")])?;
    let valid = compress(&raw)?;
    let parsed = Archive::open(&valid, LIMITS)?;
    assert_eq!(parsed.get("one"), Some(b"ok".as_slice()));
    assert_eq!(parsed.comment(), None);
    assert!(Archive::open(&valid[..valid.len() - 1], LIMITS).is_err());
    assert!(Archive::open(&[&valid[..], &valid[..]].concat(), LIMITS).is_err());
    assert!(Archive::open(&[&valid[..], b"x"].concat(), LIMITS).is_err());
    let mut broken = valid.clone();
    broken[valid.len() - 8] ^= 1;
    assert!(Archive::open(&broken, LIMITS).is_err());
    for len in [100, 513, 1024, 1536, raw.len() - 1] {
        assert!(Archive::open(&compress(&raw[..len])?, LIMITS).is_err());
    }
    for index in [1, 514, raw.len() - 1] {
        let mut broken = raw.clone();
        broken[index] ^= 1;
        assert!(Archive::open(&compress(&broken)?, LIMITS).is_err());
    }
    assert!(
        Archive::open(
            &compress(&[raw.as_slice(), raw.as_slice()].concat())?,
            LIMITS
        )
        .is_err()
    );
    Ok(())
}
