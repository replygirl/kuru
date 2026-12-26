//! A proc memory write can bypass page permissions. Only an ordinary
//! writable, private, anonymous return area is eligible for the image path.
pub(crate) fn output(maps: &str, address: u64, count: usize) -> bool {
    let Some(end) = address.checked_add(count as u64) else {
        return false;
    };
    if count == 0 || address == 0 || end > i64::MAX as u64 {
        return false;
    }
    maps.lines().any(|line| {
        let mut fields = line.split_ascii_whitespace();
        let Some((low, high)) = fields.next().and_then(|pair| pair.split_once('-')) else {
            return false;
        };
        fields.next() == Some("rw-p")
            && fields.next() == Some("00000000")
            && fields.next() == Some("00:00")
            && fields.next() == Some("0")
            && matches!(fields.next(), None | Some("[stack]" | "[heap]"))
            && fields.next().is_none()
            && u64::from_str_radix(low, 16).is_ok_and(|start| start <= address)
            && u64::from_str_radix(high, 16).is_ok_and(|stop| end <= stop)
    })
}

#[cfg(test)]
mod tests {
    use super::output;

    #[test]
    fn the_complete_response_fits_one_private_writable_anonymous_mapping() {
        for name in ["", "[heap]", "[stack]"] {
            let maps = format!("1000-2000 rw-p 00000000 00:00 0    {name}\n");
            assert!(output(&maps, 0x1000, 0x1000));
            assert!(output(&maps, 0x1fff, 1));
            for (pointer, count) in [
                (0x1fff, 2),
                (0xfff, 2),
                (0x1000, 0),
                (0x2000, 1),
                (u64::MAX, 8),
            ] {
                assert!(!output(&maps, pointer, count));
            }
        }
        for row in [
            "r--p 00000000 00:00 0",
            "rw-s 00000000 00:00 0",
            "rwxp 00000000 00:00 0",
            "rw-p 00000000 08:01 123 /foo",
            "rw-p 00000000 00:00 0 [anon:unexpected]",
            "rw-p",
        ] {
            assert!(!output(&format!("1000-2000 {row}\n"), 0x1040, 8));
        }
        let split = "1000-2000 rw-p 00000000 00:00 0\n2000-3000 rw-p 00000000 00:00 0\n";
        assert!(!output(split, 0x1fff, 2));
    }
}
