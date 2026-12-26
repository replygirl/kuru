use super::*;
use flate2::{Compression, write::GzEncoder};
use tar::{Builder, EntryType, Header};

const SAMPLE: &str = include_str!("../../../../samples/field-notes/kuru-package.toml");

fn export(items: &[(&str, u8, &str)]) -> Result<Vec<u8>> {
    let mut builder = Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
    for &(name, kind, text) in items {
        let mut header = Header::new_ustar();
        header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
        header.set_entry_type(EntryType::new(kind));
        header.set_size(text.len() as u64);
        header.set_cksum();
        builder.append(&header, text.as_bytes())?;
    }
    Ok(builder.into_inner()?.finish()?)
}

#[test]
fn repository_export_binds_the_requested_commit_and_reviews_the_document() -> Result<()> {
    let commit = "d6f0686d44d11223344556677889900aabbccffe";
    let source = format!("github:replygirl/fixture@{commit}");
    let repository = PackageSource::parse(&source)?;
    let revision = repository.revision();
    assert_eq!(revision, Some(commit));
    let header = format!("52 comment={commit}\n");
    let entry = ("fixture-d6f0686/kuru-package.toml", b'0', SAMPLE);
    let data = export(&[("pax_global_header", b'g', &header), entry])?;
    let package = from_archive(&source, &data, revision, None)?;
    assert_eq!(
        package.digest(),
        prepare("local", SAMPLE.as_bytes(), None)?.digest()
    );
    assert_eq!(package.source(), source);
    assert!(from_archive(&source, &data, Some(&"0".repeat(40)), None).is_err());
    assert!(from_archive(&source, &export(&[entry])?, revision, None).is_err());
    Ok(())
}

#[test]
fn an_invalid_or_ambiguous_sibling_invalidates_the_entire_archive() -> Result<()> {
    let entry = (FILENAME, b'0', SAMPLE);
    for extra in [
        entry,
        ("../other", b'0', "unsafe"),
        (COLLECTION, b'0', "ambiguous"),
    ] {
        assert!(from_archive("file", &export(&[entry, extra])?, None, None).is_err());
    }
    let extended = export(&[("PaxHeader", b'x', "10 uid=42\n"), entry])?;
    let error = from_archive("file", &extended, None, None)
        .err()
        .context("accepted a per-file extension")?;
    let message = format!("{error:#}");
    assert!(
        message.contains("ustar") && message.contains("unsupported tar record"),
        "{message}"
    );
    let nested = ("root/sub/kuru-package.toml", b'0', SAMPLE);
    assert!(from_archive("file", &export(&[nested])?, None, None).is_err());
    let index = (COLLECTION, b'0', "format='1.0.0'\npackages=['other']");
    assert!(from_archive("file", &export(&[index])?, None, None).is_err());
    let large = "x".repeat(MAX_BYTES + 1);
    assert!(from_archive("file", &export(&[(FILENAME, b'0', &large)])?, None, None).is_err());
    Ok(())
}
