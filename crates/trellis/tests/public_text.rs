//! The repository is public: nothing in its text may point at one machine, one person or
//! another project's private records. Every text file of the tree is read (no git needed)
//! and checked for a machine's absolute home path, a mail address, a local plan file and an
//! issue number of another repository. The needles are spelled in pieces so that this file
//! does not match itself.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// Entries of the tree that hold no committed text: build output, git's own (a folder in a
/// clone, a file naming the real one in a worktree), scanner caches.
const SKIPPED: &[&str] = &["target", ".git", "cache", "node_modules"];
/// Dot-folders whose files are committed, from the root; other dot-folders are a tool's local
/// state (an agent's settings, an editor's), which may well name the machine.
const DOT_DIRS: &[&str] = &[".github", ".shenshi", ".claude/skills"];
/// Files no text check applies to.
const BINARY_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "ico", "icns", "ttf", "otf", "woff", "woff2"];
/// Home folders that name no one: placeholders in examples and tests.
const PLACEHOLDER_USERS: &[&str] = &["someone", "user", "username", "me", "example", "name", "runner"];
/// Mail domains that reach no one: documentation domains and SSH's algorithm suffix.
const PLACEHOLDER_DOMAINS: &[&str] = &["example.com", "example.org", "example.net", "openssh.com"];
/// Documents whose `name.md#12-heading` is a link to a heading, not an issue.
const DOCUMENT_EXTENSIONS: &[&str] = &["md", "html", "htm"];
/// Words that may stand before `#<number>` without naming another repository: this one,
/// and the words that introduce an issue or a list.
const ISSUE_WORDS: &[&str] = &["trellis", "issue", "issues", "pr", "see", "and", "or", "fixes", "closes", "refs"];

fn workspace_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.ancestors().find(|dir| dir.join("Cargo.lock").is_file()).unwrap_or(manifest).to_path_buf()
}

fn text_files(root: &Path, dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if SKIPPED.contains(&name.as_str()) {
            continue;
        }
        if path.is_dir() {
            let relative = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            let committed = DOT_DIRS.iter().any(|d| d.starts_with(&relative) || relative.starts_with(d));
            let hidden = relative.split('/').any(|part| part.starts_with('.')) && !committed;
            if !hidden {
                text_files(root, &path, found);
            }
        } else {
            let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if !BINARY_EXTENSIONS.contains(&extension.as_str()) {
                found.push(path);
            }
        }
    }
}

/// `/home/<name>/`, `/Users/<name>/`, `C:\Users\<name>\` or, escaped in a string literal,
/// `C:\\Users\\<name>\\`, where the name is a person's.
fn home_paths(line: &str) -> Vec<String> {
    let windows = ":\\Us".to_owned() + "ers\\";
    let escaped = windows.replace('\\', "\\\\");
    let needles =
        [("/ho".to_owned() + "me/", "/"), ("/Us".to_owned() + "ers/", "/"), (windows, "\\"), (escaped, "\\\\")];
    let mut found = Vec::new();
    for (needle, separator) in &needles {
        for (at, _) in line.match_indices(needle.as_str()) {
            let rest = &line[at + needle.len()..];
            let user: String = rest.chars().take_while(|c| c.is_alphanumeric() || "._-".contains(*c)).collect();
            let closed = rest[user.len()..].starts_with(*separator);
            if !user.is_empty() && closed && !PLACEHOLDER_USERS.contains(&user.to_lowercase().as_str()) {
                found.push(format!("{}{user}", needle.trim_start_matches(':')));
            }
        }
    }
    found
}

/// A mail address (a local part, `@`, a domain with a dotted name) whose domain reaches someone.
fn mail_addresses(line: &str) -> Vec<String> {
    let local_char = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c);
    let domain_char = |c: char| c.is_ascii_alphanumeric() || ".-".contains(c);
    let mut found = Vec::new();
    for (at, _) in line.match_indices('@') {
        let local: String = line[..at].chars().rev().take_while(|c| local_char(*c)).collect();
        let domain: String = line[at + 1..].chars().take_while(|c| domain_char(*c)).collect();
        let domain = domain.trim_end_matches('.');
        let tld = domain.rsplit('.').next().unwrap_or("");
        let is_address = !local.is_empty() && domain.contains('.') && tld.len() >= 2;
        if is_address && tld.chars().all(|c| c.is_ascii_alphabetic()) {
            let domain = domain.to_lowercase();
            if !PLACEHOLDER_DOMAINS.iter().any(|d| domain == *d || domain.ends_with(&format!(".{d}"))) {
                found.push(format!("…@{domain}"));
            }
        }
    }
    found
}

/// A reference to a local plan file: `PLAN_` and a capital, as such files are named.
fn plan_files(line: &str) -> Vec<String> {
    let needle = "PLAN".to_owned() + "_";
    line.match_indices(needle.as_str())
        .filter(|(at, _)| {
            let before = line[..*at].chars().next_back();
            let after = line[at + needle.len()..].chars().next();
            !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                && after.is_some_and(|c| c.is_ascii_uppercase())
        })
        .map(|(at, _)| line[at..].chars().take(24).collect())
        .collect()
}

/// `owner/repo#N`, `repo#N` or `repo #N` (N a number) where the repository is not this one. A colour
/// (`#fff`, `#1e1e1e`), an attribute (`#[derive]`), a heading (`## Usage`) and a format
/// flag (`{:#x}`) are not numbers ended by a word boundary, so they are not issues; nor is a
/// link to a document's heading, whatever script names the document (`guide.md#2-usage`).
fn foreign_issues(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    for (at, _) in line.match_indices('#') {
        let digits = bytes[at + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
        let next = bytes.get(at + 1 + digits).copied();
        if digits == 0 || digits > 5 || next.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_') {
            continue;
        }
        let before = line[..at].chars().next_back();
        let attached = before.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let end = if attached {
            at
        } else if before == Some(' ') {
            at - 1
        } else {
            continue;
        };
        let token_char = |c: char| c.is_alphanumeric() || "_-./'".contains(c);
        let token: String = line[..end].chars().rev().take_while(|c| token_char(*c)).collect();
        let token: String = token.chars().rev().collect();
        let token = token.trim_end_matches("'s").trim_matches(|c| ".'".contains(c));
        let name = token.rsplit('/').next().unwrap_or("").to_lowercase();
        let document = name.rsplit_once('.').is_some_and(|(_, extension)| DOCUMENT_EXTENSIONS.contains(&extension));
        if attached && document {
            continue;
        }
        // A repository's name is ASCII: where prose in another script runs into it, the name
        // starts after that prose.
        let repository = name.rsplit(|c: char| !c.is_ascii()).next().unwrap_or("");
        let named = repository.chars().next().is_some_and(|c| c.is_ascii_alphabetic());
        if named && !ISSUE_WORDS.contains(&repository) {
            found.push(format!("{token} #{}", &line[at + 1..at + 1 + digits]));
        }
    }
    found
}

#[test]
fn the_tree_names_no_machine_person_plan_or_foreign_issue() {
    let root = workspace_root();
    let mut files = Vec::new();
    text_files(&root, &root, &mut files);
    assert!(files.len() > 100, "only {} files under {}", files.len(), root.display());
    let mut problems = Vec::new();
    for file in &files {
        let Ok(text) = fs::read_to_string(file) else { continue };
        let shown = file.strip_prefix(&root).unwrap_or(file).display().to_string();
        for (number, line) in text.lines().enumerate() {
            let checks: [(&str, Vec<String>); 4] = [
                ("home path", home_paths(line)),
                ("mail address", mail_addresses(line)),
                ("plan file", plan_files(line)),
                ("another repository's issue", foreign_issues(line)),
            ];
            for (kind, hits) in checks {
                for hit in hits {
                    problems.push(format!("{shown}:{}: {kind}: {hit}", number + 1));
                }
            }
        }
    }
    assert!(problems.is_empty(), "text that should not be public:\n{}", problems.join("\n"));
}

#[test]
fn the_checks_tell_references_from_look_alikes() {
    let home = "/ho".to_owned() + "me/";
    assert_eq!(home_paths(&format!("{home}alice/projects")), [format!("{home}alice")]);
    assert!(home_paths(&format!("{home}someone/projects")).is_empty());
    assert!(home_paths(&format!("C{}", ":\\Us".to_owned() + "ers\\")).is_empty());
    let windows = ":\\Us".to_owned() + "ers\\";
    assert_eq!(home_paths(&format!("C{windows}alice\\x")), [format!("{}alice", &windows[1..])]);
    // As a string literal spells it in source, every backslash doubled.
    let escaped = windows.replace('\\', "\\\\");
    assert_eq!(home_paths(&format!("let p = \"C{escaped}alice\\\\x\";")), [format!("{}alice", &escaped[1..])]);
    assert!(home_paths(&format!("let p = \"C{escaped}someone\\\\x\";")).is_empty());
    assert_eq!(mail_addresses(&format!("mail bob{}corp.io", '@')).len(), 1);
    assert!(mail_addresses(&format!("sk-ssh-ed25519{}openssh.com, x {} 1..=3, pkg{}1.2.3", '@', '@', '@')).is_empty());
    assert_eq!(plan_files(&("see ".to_owned() + "PLAN" + "_UI.md")).len(), 1);
    assert!(plan_files("const MY_PLAN_X: u8 = 1;").is_empty());
    // Spelled with `~` for `#`, so that this file does not match itself.
    for issue in [
        "widgets ~12", "widgets~12", "owner/widgets~3", "Widgets's ~4", "other-repo~12", "org/repo~3",
        "参见other-repo~12",
    ] {
        let issue = issue.replace('~', "#");
        assert_eq!(foreign_issues(&issue).len(), 1, "{issue}");
    }
    for fine in
        ["trellis #9", "(#10)", "issue #11", "#fff", "#1e1e1e", "fill #000000", "#[derive]", "## Usage", "{:#04x}"]
    {
        assert!(foreign_issues(fine).is_empty(), "{fine}");
    }
    // A link to a numbered heading of a document is not an issue, whatever script names it.
    for anchor in [
        "guide.md~12-usage", "(docs/design.md~3)", "page.html~2", "中文名.md~2-标题", "(文档/设计.md~3)",
        "见说明.html~4",
    ] {
        let anchor = anchor.replace('~', "#");
        assert!(foreign_issues(&anchor).is_empty(), "{anchor}");
    }
}

#[test]
fn git_s_own_entry_is_skipped_as_a_folder_or_a_worktree_s_file() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("public-text-tree");
    // Left over from an earlier run, or absent: either way the tree is made afresh.
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).expect("the target's temporary folder is writable");
    fs::create_dir_all(root.join("clone/.git")).expect("the target's temporary folder is writable");
    fs::write(root.join("clone/.git/config"), "[core]").expect("the target's temporary folder is writable");
    fs::write(root.join(".git"), "gitdir: elsewhere").expect("the target's temporary folder is writable");
    fs::write(root.join("src/lib.rs"), "").expect("the target's temporary folder is writable");
    let mut found = Vec::new();
    text_files(&root, &root, &mut found);
    assert_eq!(found, [root.join("src/lib.rs")]);
}
