//! Проверка вставляемого текста по правилам `paste_guard`: опасная команда
//! требует подтверждения, даже если shell сам ничего не проверяет.

use dimaster_config::Guard;
use dimaster_i18n::tr;
use regex::Regex;

/// Причины, по которым текст опасен, по одной на сработавшее правило.
/// Шаблон, который не компилируется, пропускается: конфиг его уже проверил.
pub(crate) fn dangers(text: &str, guard: &Guard) -> Vec<String> {
    if !guard.enabled {
        return Vec::new();
    }
    let hit = |pattern: &str| Regex::new(pattern).is_ok_and(|re| re.is_match(text));
    let found = guard.active().filter(|rule| hit(&rule.pattern));
    found.map(|rule| tr(&rule.reason)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dangerous(text: &str) -> bool {
        !dangers(text, &Guard::default()).is_empty()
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
            assert!(dangerous(text), "{text}");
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
            assert!(!dangerous(text), "{text}");
        }
    }

    #[test]
    fn rules_can_be_disabled_and_the_guard_switched_off() {
        let mut guard = Guard::default();
        guard.disabled.push("rm_recursive".to_owned());
        assert!(dangers("rm -rf x", &guard).is_empty());
        guard.enabled = false;
        assert!(dangers("mkfs /dev/sda", &guard).is_empty());
    }
}
