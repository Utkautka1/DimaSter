//! Генерация shell-init скриптов для `zsh`, `bash` и `fish`.
//!
//! Скрипт запоминает время старта команды, её код возврата и вызывает
//! `dimaster prompt --shell <shell> --status <code> --duration <ms>`.

use crate::context::ShellKind;

/// Возвращает готовый скрипт инициализации для `eval "$(dimaster prompt init <shell>)"`.
pub fn init_script(shell: ShellKind, exe: &str) -> String {
    let quoted = shell_quote(exe);
    match shell {
        ShellKind::Zsh => zsh_init(&quoted),
        ShellKind::Bash => bash_init(&quoted),
        ShellKind::Fish => fish_init(&quoted),
        ShellKind::Plain => String::new(),
    }
}

fn shell_quote(path: &str) -> String {
    let escaped = path.replace('\'', "'\\''");
    format!("'{escaped}'")
}

fn zsh_init(exe: &str) -> String {
    format!(
        r#"if [[ "${{TERM_PROGRAM:-}}" == "dimaster" ]]; then
zmodload zsh/datetime 2>/dev/null
typeset -g _DIMASTER_CMD_START=""
_dimaster_preexec() {{
  _DIMASTER_CMD_START=$EPOCHREALTIME
}}
_dimaster_precmd() {{
  local code=$?
  local args=(--shell zsh --status "$code")
  if [[ -n "$_DIMASTER_CMD_START" ]]; then
    local now=$EPOCHREALTIME
    local ms=$(( (now - _DIMASTER_CMD_START) * 1000 ))
    args+=(--duration "${{ms%.*}}")
    _DIMASTER_CMD_START=""
  fi
  PROMPT="$({exe} prompt "${{args[@]}}")"
}}
autoload -Uz add-zsh-hook
add-zsh-hook preexec _dimaster_preexec
add-zsh-hook precmd _dimaster_precmd
setopt prompt_subst
fi
"#
    )
}

fn bash_init(exe: &str) -> String {
    format!(
        r#"if [[ "${{TERM_PROGRAM:-}}" == "dimaster" ]]; then
_DIMASTER_CMD_START=""
_dimaster_preexec() {{
  [[ -z "$_DIMASTER_CMD_START" ]] && _DIMASTER_CMD_START=$(date +%s%3N)
}}
_dimaster_prompt_command() {{
  local code=$?
  local args=(--shell bash --status "$code")
  if [[ -n "$_DIMASTER_CMD_START" ]]; then
    local now=$(date +%s%3N)
    local ms=$((now - _DIMASTER_CMD_START))
    args+=(--duration "$ms")
    _DIMASTER_CMD_START=""
  fi
  PS1="$({exe} prompt "${{args[@]}}")"
}}
trap '_dimaster_preexec' DEBUG
PROMPT_COMMAND="_dimaster_prompt_command"
fi
"#
    )
}

fn fish_init(exe: &str) -> String {
    format!(
        r#"if test "$TERM_PROGRAM" = "dimaster"
function fish_prompt
  set -l code $status
  set -l dur $CMD_DURATION
  if test -n "$dur"
    {exe} prompt --shell fish --status $code --duration $dur
  else
    {exe} prompt --shell fish --status $code
  end
end
end
"#
    )
}
