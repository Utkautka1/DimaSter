# Защита вставки: `paste_guard`

[← к оглавлению](../README.md)

Помимо проверки многострочного текста и управляющих символов (`clipboard_paste_protection`), терминал смотрит на смысл команды. Проверяются и **вставка**, и **команда, набранная руками или вызванная из истории**: при `Enter` на приглашении (нужна интеграция с shell). Если команда похожа на разрушительную, она не выполняется сразу: внизу окна причина.

Правила бывают двух уровней:

| Уровень | Что подтверждает |
|---|---|
| строгий (по умолчанию) | только `y`; `Enter` не подтверждает: `mkfs`, `dd` на устройство, `curl \| sh`, форк-бомба, `rm -r` корня, дома, `*`, `..` и системных каталогов |
| мягкий (`level = "warn"`) | и `Enter`: `rm -r` обычной папки, `git push --force`, `git reset --hard`, `DROP TABLE` |

![Подтверждение вставки](../../../assets/screenshots/paste-guard.webp)

## Что ловится по умолчанию

| Правило | Что находит |
|---|---|
| `rm_root` | `rm -r` на `/`, `~`, `$HOME`, `*`, `.`, `..`, `/etc`, `/usr` и другие системные каталоги (строгое) |
| `rm_recursive` | `rm -r`, `-rf`, `-Rf`, `--recursive` на остальное (мягкое) |
| `dd_device` | `dd … of=/dev/…` |
| `mkfs` | `mkfs`, `mkfs.ext4` и другие |
| `redirect_device` | `> /dev/sda` |
| `chmod_root` | `chmod -R` и `chown -R` от корня |
| `pipe_to_shell` | `curl … \| sh`, `wget … \| sudo bash` |
| `fork_bomb` | `:(){ :\|:& };:` |
| `drop_sql` | `DROP TABLE`, `DROP DATABASE`, `TRUNCATE TABLE` |
| `git_force` | `git push --force`, `-f` |
| `git_reset_hard` | `git reset --hard` |
| `wipe_tools` | `wipefs`, `shred` |

## Ключи

| Ключ | Что делает | По умолчанию |
|---|---|---|
| `enabled` | включить проверку | `true` |
| `strict` | строгие правила подтверждаются только `y`; `false` — все правила как мягкие | `true` |
| `check_typed` | проверять и набранную руками команду при `Enter` | `true` |
| `allow` | список регулярных выражений: подходящий текст не проверяется (`"^rm -rf node_modules$"`) | `{}` |
| `rules` | свои правила `{ name, pattern, reason, level }` (`level` — `"strict"` или `"warn"`); с именем встроенного заменяют его | встроенные |
| `disabled` | имена правил, которые не действуют | `{}` |
| `prompt`, `prompt_strict` | подсказки вставки: мягкая и строгая, `{reason}` — причина | см. справочник |
| `prompt_run`, `prompt_run_strict` | то же при `Enter` (выполнить) | см. справочник |

`pattern` — регулярное выражение синтаксиса [regex](https://docs.rs/regex); ошибка в нём показывается при загрузке настроек. `reason` — что увидит человек.

```lua
return {
  paste_guard = {
    disabled = { "git_force" },
    allow = { "^rm -rf node_modules$", "^rm -rf target$" },
    rules = {
      { name = "kubectl_delete", pattern = "\\bkubectl\\s+delete\\b", reason = "удаление в кластере", level = "warn" },
      { name = "rm_recursive", pattern = "\\brm\\s+-rf\\s+/\\s*$", reason = "rm -rf от корня" },
    },
    prompt_strict = " Точно вставить? ({reason}): y — да · Esc — нет ",
  },
}
```
