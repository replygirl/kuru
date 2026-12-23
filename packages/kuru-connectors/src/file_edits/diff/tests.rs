use super::*;
use crate::file_edits::project_checked_page;

fn read(before: &str, after: &str, cursor: Option<DiffCursor>) -> (String, DiffPage) {
    let CheckpointDiff::Available {
        text,
        page,
        truncated,
    } = project_checked_page(Some(before.as_bytes()), Some(after.as_bytes()), cursor)
    else {
        panic!("expected checked patch");
    };
    assert_eq!(truncated, page.hidden_lines + page.partial_lines > 0);
    assert!(
        text.capacity() + size_of_val(page.changed.as_ref()) + size_of::<CheckpointDiff>()
            <= MAX_DIFF_OUTPUT_BYTES
    );
    for bytes in &page.changed {
        assert!(
            text.get(bytes.start as usize..bytes.end as usize)
                .is_some_and(|s| !s.is_empty())
        );
    }
    (text, page)
}

#[test]
fn distant_replacements_keep_context_and_only_changed_words() {
    let before = "one\n\tlet café = red; // keep\nthree\nfour\nunrelated gap\nsix\nseven\n// old phrase 🦀\nnine\n";
    let after = before.replace("red", "blue").replace("old", "new");
    let (text, page) = read(before, &after, None);
    assert!(text.contains("@@ -1,4 +1,4 @@\n one\n-\tlet café = red; // keep\n+\tlet café = blue; // keep\n three\n four\n"), "{text}");
    assert!(
        text.contains(
            "@@ -6,4 +6,4 @@\n six\n seven\n-// old phrase 🦀\n+// new phrase 🦀\n nine\n"
        ),
        "{text}"
    );
    assert!(!text.contains("unrelated gap"));
    let words = page
        .changed
        .iter()
        .map(|span| &text[span.start as usize..span.end as usize])
        .collect::<Vec<_>>();
    assert_eq!(words, ["red", "blue", "old", "new"]);
    assert_eq!(page.next, None);
}

#[test]
fn wider_than_the_preview_keeps_both_sides_and_reaches_every_hunk() {
    let before = (0..20)
        .map(|i| format!("old {i}\n{}\n", "a\nb\nc\nd\ne"))
        .collect::<String>();
    let after = before.replace("old ", "new ");
    let (text, mut page) = read(&before, &after, None);
    assert!(
        text.contains("-old 0\n+new 0") && text.contains("-old 19\n+new 19"),
        "{text}"
    );
    assert_eq!(page.hidden_hunks, 12);
    assert_eq!(page.hidden_lines, 20 * 6 - 2 - 16);
    assert!(text.contains("12 hunks, 102 lines hidden"));
    let mut removed = Vec::new();
    let mut added = Vec::new();
    for _ in 0..4 {
        let Some(cursor) = page.next else { break };
        let (text, next) = read(&before, &after, Some(cursor));
        for line in text.lines() {
            if let Some(num) = line.strip_prefix("-old ") {
                removed.push(num.parse::<usize>().unwrap());
            }
            if let Some(num) = line.strip_prefix("+new ") {
                added.push(num.parse::<usize>().unwrap());
            }
        }
        page = next;
    }
    assert_eq!(page.next, None);
    assert_eq!(removed, (0..20).collect::<Vec<_>>());
    assert_eq!(added, removed);
}

#[test]
fn unequal_sides_and_partial_unicode_lines_reveal_the_entire_change() {
    let before = "removed\n".repeat(850);
    let after = "added\n";
    let (text, page) = read(&before, after, None);
    assert!(text.contains("-removed") && text.contains("+added"));
    assert_eq!(page.hidden_lines, 851 - OVERVIEW_LINES);
    assert_eq!(text.matches("…\n").count(), 1);
    assert_eq!(page.hidden_hunks, 0);

    let source = "行🦀".repeat(3000);
    let (text, mut page) = read("", &source, None);
    assert!(text.contains("1 clipped"));
    let mut body = String::new();
    for _ in 0..8 {
        let (text, next) = read("", &source, Some(page.next.unwrap()));
        let row = text
            .lines()
            .skip(3)
            .find_map(|line| line.strip_prefix('+'))
            .unwrap();
        body.push_str(row.trim_matches('…'));
        page = next;
        if page.next.is_none() {
            assert!(text.ends_with("clipped]\n"));
            assert!(text.contains(DIFF_NO_NEWLINE));
            break;
        }
    }
    assert_eq!(page.next, None);
    assert_eq!(body, source);
    assert!(matches!(
        super::page(
            "",
            "é\n",
            Some(DiffCursor {
                line: 0,
                byte: 1,
                ..Default::default()
            })
        ),
        CheckpointDiff::Unavailable { .. }
    ));
}

#[test]
fn projection_precedes_inline_matching_and_page_selection() {
    let before = format!(
        "-----BEGIN PRIVATE KEY-----\n{}SECRET_LEFT\n-----END PRIVATE KEY-----\nold public\n",
        "private\n".repeat(60)
    );
    let after = before
        .replace("SECRET_LEFT", "SECRET_RIGHT")
        .replace("old public", "new public");
    let (text, page) = read(&before, &after, None);
    assert!(
        text.contains("+new public") && !text.contains("SECRET_"),
        "{text}"
    );
    assert_eq!(page.hidden_hunks, 0);
}

#[test]
fn large_repeated_input_stays_bounded() {
    let before = "one\ntwo\nthree\n".repeat(1_000);
    let after = "one\nNEW\nthree\n".repeat(1_000);
    let (text, page) = read(&before, &after, None);
    assert!(text.contains("-two") && text.contains("+NEW"), "{text}");
    assert!(page.hidden_lines > 2_900);
}

#[test]
fn pages_preserve_redaction_markers_at_utf8_boundaries_and_make_progress() {
    let marker = crate::redaction::MARKER;
    let source = format!("猫{marker}尾");
    for point in 3..3 + marker.len() {
        assert_eq!(cut_at(&source, point), 3);
    }
    assert_eq!(cut_at(&source, 3 + marker.len()), 3 + marker.len());
    let data = format!("{}\n{}", "日".repeat(2100), "a\nb\n".repeat(80));
    let (_, mut page) = read("", &data, None);
    let mut seen = 0;
    for _ in 0..8 {
        let Some(cursor) = page.next else { break };
        let (text, next) = read("", &data, Some(cursor));
        assert_ne!(next.next, Some(cursor));
        seen += text
            .lines()
            .filter(|row| matches!(*row, "+a" | "+b"))
            .count();
        page = next;
    }
    assert_eq!(page.next, None);
    assert_eq!(seen, 160);
}
