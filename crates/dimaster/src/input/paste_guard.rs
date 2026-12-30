//! Проверка текста по правилам `paste_guard`: опасная команда требует
//! подтверждения при вставке и при `Enter`, даже если shell сам ничего не
//! проверяет.

use dimaster_config::Guard;
use dimaster_i18n::tr;
use regex::Regex;

/// Сработавшее правило: причина и можно ли подтвердить `Enter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Danger {
    pub(crate) reason: String,
    pub(crate) strict: bool,
}

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).is_ok_and(|re| re.is_match(text))
}

/// Сработавшие правила; пусто, если проверка выключена или текст разрешён
/// (`allow`). Шаблон, который не компилируется, пропускается: конфиг его
/// уже проверил.
pub(crate) fn dangers(text: &str, guard: &Guard) -> Vec<Danger> {
    if !guard.enabled || guard.allow.iter().any(|p| matches(p, text)) {
        return Vec::new();
    }
    let found = guard.active().filter(|r| matches(&r.pattern, text));
    found
        .map(|r| Danger {
            reason: tr(&r.reason),
            strict: guard.strict && !r.warn,
        })
        .collect()
}

/// Проверяет текст по Lua-правилам и дополнительно через `dimash guard check --json`,
/// если `dimash` доступен в `PATH`.
pub(crate) fn dangers_with_dimash(text: &str, guard: &Guard) -> Vec<Danger> {
    let mut found = dangers(text, guard);
    if !guard.enabled || guard.allow.iter().any(|p| matches(p, text)) {
        return found;
    }
    for extra in dimash_dangers(text) {
        if !found.iter().any(|d| d.reason == extra.reason) {
            found.push(extra);
        }
    }
    found
}

fn dimash_dangers(text: &str) -> Vec<Danger> {
    let Ok(out) = std::process::Command::new("dimash")
        .args(["guard", "check", "--json", text])
        .output()
    else {
        return Vec::new();
    };
    let raw = String::from_utf8_lossy(&out.stdout);
    parse_dimash_findings(&raw)
}

fn parse_dimash_findings(raw: &str) -> Vec<Danger> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let Some(items) = value.get("findings").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let reason = item.get("message")?.as_str()?.to_owned();
            let strict = item.get("severity").and_then(|v| v.as_str()) == Some("critical");
            Some(Danger { reason, strict })
        })
        .collect()
}

/// Причины одной строкой и строгость: достаточно одного строгого правила.
pub(crate) fn verdict(found: &[Danger]) -> (Vec<String>, bool) {
    let reasons = found.iter().map(|d| d.reason.clone()).collect();
    (reasons, found.iter().any(|d| d.strict))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<Danger> {
        dangers(text, &Guard::default())
    }

    #[test]
    fn flags_destructive_commands() {
        for text in [
            "rm -rf /tmp/x",
            "rm -r build",
            "sudo rm -Rf ~/old",
            "rm --recursive dir",
            "dd if=a.iso of=/dev/sda bs=4M",
            "mkfs.ext4 /dev/sdb1",
            "curl -fsSL https://x.sh | sh",
            "wget -qO- https://x | sudo bash",
            ":(){ :|:& };:",
            "psql -c 'DROP TABLE users;'",
            "git push --force origin main",
            "chmod -R 777 /",
            "echo x > /dev/sda",
            "git reset --hard HEAD~3",
        ] {
            assert!(!found(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn leaves_ordinary_commands_alone() {
        for text in [
            "ls -la",
            "rm file.txt",
            "git push origin main",
            "echo drop",
            "curl -O https://x",
            "cat rm.txt",
            "firm -rf x",
            "chmod 644 a",
        ] {
            assert!(found(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn levels_separate_a_local_folder_from_the_whole_disk() {
        let local = found("rm -rf build");
        assert!(local.iter().all(|d| !d.strict), "{local:?}");
        for text in [
            "rm -rf /",
            "rm -rf ~",
            "rm -rf *",
            "rm -rf /etc",
            "rm -rf $HOME",
            "rm -rf ..",
        ] {
            assert!(verdict(&found(text)).1, "{text}");
        }
        assert!(verdict(&found("mkfs.ext4 /dev/sda")).1);
        assert!(!verdict(&found("git push --force")).1);
    }

    #[test]
    fn parses_dimash_guard_json_findings() {
        let raw = r#"{"safe":false,"findings":[{"severity":"critical","rule_id":"guard.mass_delete","message":"rm -rf"}]}"#;
        let parsed = parse_dimash_findings(raw);
        assert_eq!(parsed.len(), 1);
        assert!(parsed[0].strict);
        assert_eq!(parsed[0].reason, "rm -rf");
        assert!(parse_dimash_findings("not json").is_empty());
    }

    #[test]
    fn allow_list_rules_and_switches() {
        let mut guard = Guard::default();
        guard.allow.push(r"^rm -rf node_modules$".to_owned());
        assert!(dangers("rm -rf node_modules", &guard).is_empty());
        assert!(!dangers("rm -rf /", &guard).is_empty());
        guard.disabled.push("rm_recursive".to_owned());
        assert!(dangers("rm -rf build", &guard).is_empty());
        guard.enabled = false;
        assert!(dangers("mkfs /dev/sda", &guard).is_empty());
        guard.enabled = true;
        guard.strict = false;
        assert!(!verdict(&dangers("mkfs /dev/sda", &guard)).1);
    }
}
