/// The task name and other fields need not be UTF-8. Accept only a
/// complete kernel umask line from the start of the task's status.
pub(super) fn parse(status: &[u8]) -> Option<u32> {
    let mut lines = status
        .split_inclusive(|&b| b == b'\n')
        .filter_map(|line| line.strip_prefix(b"Umask:\t"));
    let value = lines.next()?.strip_suffix(b"\n")?;
    if value.len() != 4 || !value.starts_with(b"0") || lines.next().is_some() {
        return None;
    }
    u32::from_str_radix(std::str::from_utf8(value).ok()?, 8).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_exact_creation_mask_is_usable() {
        assert_eq!(parse(b"Name:\t\xff\nUmask:\t0077\nState:\tS"), Some(0o77));
        assert_eq!(parse(b"Umask:\t0000\n"), Some(0));
        assert_eq!(parse(b"Umask:\t0777\n"), Some(0o777));
        for invalid in [
            b"Name:\tUmask:\t0000\n".as_slice(),
            b"Umask:\t0077",
            b"Umask:\t0088\n",
            b"Umask:\t1000\n",
            b"Umask:\t000\n",
            b"Umask:\t+000\n",
            b"Umask:\t0000\nUmask:\t0022\n",
        ] {
            assert_eq!(parse(invalid), None);
        }
    }
}
