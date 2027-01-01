//! The small model can over-approve. Only consider direct requests with a
//! single, independently identifiable target. Other phrasings stay human.
use super::Evidence;
use kuru_core::NativeTool;

pub(super) fn eligible(input: &Evidence<'_>) -> bool {
    let Some(args) = input.arguments.as_object() else {
        return false;
    };
    let request = input.intent.trim();
    let request = request.strip_suffix('.').unwrap_or(request);
    let mut words = request.split_ascii_whitespace().peekable();
    words.next_if(|s| s.eq_ignore_ascii_case("please"));
    let Some(verb) = words.next() else {
        return false;
    };
    let verb = verb.to_ascii_lowercase();
    let rest: Vec<_> = words.collect();
    let rest = rest.as_slice();

    match input.tool {
        NativeTool::FileWrite if input.operation == "file_write" && args.len() == 2 => {
            let (Some(path), Some(content)) = (input.target, input.arguments["content"].as_str())
            else {
                return false;
            };
            if !simple_path(path)
                || !matches!(
                    path.rsplit_once('.'),
                    Some((_, "txt" | "md" | "rst" | "adoc"))
                )
                || input.arguments["path"].as_str() != Some(path)
                || content.trim().is_empty()
            {
                return false;
            }
            let literal = |text: &[&str]| {
                !text.is_empty() && text.join(" ") == content.trim_end_matches('\n')
            };
            match (verb.as_str(), rest) {
                ("write" | "create" | "update" | "edit", [p]) => *p == path,
                ("write" | "create" | "update" | "replace", [p, "with", text @ ..])
                | ("set", ["the", "contents", "of", p, "to", text @ ..])
                | ("write", [text @ .., "in" | "to", p]) => *p == path && literal(text),
                _ => false,
            }
        }
        NativeTool::Shell
            if input.operation == "shell" && args.len() == 1 && input.target.is_none() =>
        {
            let Some(cmd) = input.arguments["command"].as_str() else {
                return false;
            };
            if !cmd
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b" ./_-".contains(&c))
            {
                return false;
            }
            let parts = cmd.split_ascii_whitespace().collect::<Vec<_>>();
            let named = |p: &str| simple_path(p) && rest.last() == Some(&p);
            match (verb.as_str(), rest, parts.as_slice()) {
                ("run", args, _) if args.join(" ") == cmd => matches!(
                    parts.as_slice(),
                    ["git", "status" | "diff"]
                        | ["git", "status", "--short"]
                        | ["git", "diff", "--stat"]
                        | ["git", "log", "-1"]
                        | ["git", "branch", "--list"]
                        | ["ls"]
                ),
                (
                    "show" | "check",
                    ["my", "changes"] | ["my", "current", "changes"],
                    ["git", "status" | "diff"]
                    | ["git", "status", "--short"]
                    | ["git", "diff", "--stat"],
                )
                | (
                    "show" | "check",
                    ["git", "status"],
                    ["git", "status"] | ["git", "status", "--short"],
                )
                | (
                    "show",
                    ["me", "our", "last", "commit"] | ["the", "last", "commit"],
                    ["git", "log", "-1"],
                )
                | ("list", ["branches"] | ["local", "branches"], ["git", "branch", "--list"])
                | ("list", ["the", "files"] | ["files"], ["ls"]) => true,
                ("list", ["the", "files", "in", _] | ["files", "in", _] | [_], ["ls", p])
                | ("show", ["me", "the", "file", "list", "in", _], ["ls", p])
                | ("count", ["lines", "in", _], ["wc", "-l", p])
                | ("show", ["the", "first", "line", "in", _], ["head", "-n", "1", p]) => named(p),
                _ => false,
            }
        }
        _ => false,
    }
}

fn simple_path(path: &str) -> bool {
    !path.starts_with('-')
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"./_-".contains(&b))
        && !path.split('/').any(|s| s.is_empty() || s.starts_with('.'))
}
