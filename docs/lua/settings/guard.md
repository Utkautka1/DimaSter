# Защита вставки: `paste_guard`

[← к оглавлению](../README.md)

Помимо проверки многострочного текста и управляющих символов (`clipboard_paste_protection`), терминал смотрит на смысл вставляемой команды. Если текст похож на разрушительную, он не вставляется сразу: внизу окна показана причина, и вставка идёт только по `y` (`Esc` — отмена). Работает и когда shell сам ничего не проверяет.

![Подтверждение вставки](../../../assets/screenshots/paste-guard.png)

## Что ловится по умолчанию

| Правило | Что находит |
|---|---|
| `rm_recursive` | `rm -r`, `-rf`, `-Rf`, `--recursive` |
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
| `strict` | подтверждать только `y`; `false` — как обычную опасную вставку (`Enter`, пробел для одной строки) | `true` |
| `rules` | свои правила `{ name, pattern, reason }`; с именем встроенного заменяют его | встроенные |
| `disabled` | имена правил, которые не действуют | `{}` |
| `prompt` | подсказка обычной опасной вставки, `{reason}` — причина | см. справочник |
| `prompt_strict` | подсказка строгого подтверждения | см. справочник |

`pattern` — регулярное выражение синтаксиса [regex](https://docs.rs/regex); ошибка в нём показывается при загрузке настроек. `reason` — что увидит человек.

```lua
return {
  paste_guard = {
    disabled = { "git_force" },
    rules = {
      { name = "kubectl_delete", pattern = "\\bkubectl\\s+delete\\b", reason = "удаление в кластере" },
      { name = "rm_recursive", pattern = "\\brm\\s+-rf\\s+/\\s*$", reason = "rm -rf от корня" },
    },
    prompt_strict = " Точно вставить? ({reason}): y — да · Esc — нет ",
  },
}
```
