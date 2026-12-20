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
