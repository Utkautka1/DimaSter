//! Генераторы shell-init скриптов (`zsh`, `bash`, `fish`) для `dimaster history`.

/// Поддерживаемые оболочки для интеграции записи и `Ctrl+R`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShellKind {
    /// Zsh с `preexec`/`precmd` и биндингом `Ctrl+R`.
    #[default]
    Zsh,
    /// Bash с `DEBUG` trap и `PROMPT_COMMAND`.
    Bash,
    /// Fish с `fish_postexec` и биндингом `\cr`.
    Fish,
}

impl ShellKind {
    /// Разбирает имя оболочки из строки.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "zsh" => Some(Self::Zsh),
            "bash" => Some(Self::Bash),
            "fish" => Some(Self::Fish),
            _ => None,
        }
    }
}

/// Возвращает скрипт для `eval "$(dimaster history init <shell>)"`.
pub fn init_script(shell: ShellKind, exe: &str) -> String {
    let q = format!("'{}'", exe.replace('\'', "'\\''"));
    match shell {
        ShellKind::Zsh => zsh_init(&q),
        ShellKind::Bash => bash_init(&q),
        ShellKind::Fish => fish_init(&q),
    }
}

fn zsh_init(exe: &str) -> String {
    [zsh_hooks(exe), zsh_widget(exe)].concat()
}

fn zsh_hooks(exe: &str) -> String {
    format!(
        r#"zmodload zsh/datetime 2>/dev/null
typeset -g _DIMASTER_HIST_SESSION="${{_DIMASTER_HIST_SESSION:-$(date +%s)-$$}}"
typeset -g _DIMASTER_HIST_CMD=""
typeset -g _DIMASTER_HIST_START=""
_dimaster_hist_preexec() {{ _DIMASTER_HIST_CMD="$1"; _DIMASTER_HIST_START="$EPOCHREALTIME"; }}
_dimaster_hist_precmd() {{
  local code=$?
  if [[ -n "$_DIMASTER_HIST_CMD" ]]; then
    local ms=0 diff=$(( (${{EPOCHREALTIME:-0}} - ${{_DIMASTER_HIST_START:-0}}) * 1000 ))
    [[ -n "$_DIMASTER_HIST_START" ]] && ms="${{diff%.*}}"
    ({exe} history record --cmd "$_DIMASTER_HIST_CMD" --cwd "$PWD" --exit "$code" --duration "$ms" --session "$_DIMASTER_HIST_SESSION" --shell zsh &) >/dev/null 2>&1
    _DIMASTER_HIST_CMD=""; _DIMASTER_HIST_START=""
  fi
}}
"#
    )
}

fn zsh_widget(exe: &str) -> String {
    format!(
        r#"_dimaster_hist_widget() {{
  local out="$({exe} history search --query "$BUFFER" --session "$_DIMASTER_HIST_SESSION")"
  if [[ "$out" == __DIMASTER_RUN__:* ]]; then
    BUFFER="${{out#__DIMASTER_RUN__:}}"; zle accept-line
  elif [[ "$out" == __DIMASTER_EDIT__:* ]]; then
    BUFFER="${{out#__DIMASTER_EDIT__:}}"; CURSOR=${{#BUFFER}}
  fi
  zle reset-prompt
}}
autoload -Uz add-zsh-hook
add-zsh-hook preexec _dimaster_hist_preexec
add-zsh-hook precmd _dimaster_hist_precmd
zle -N _dimaster_hist_widget
bindkey '^R' _dimaster_hist_widget
bindkey '^[[A' _dimaster_hist_widget
bindkey '^[OA' _dimaster_hist_widget
"#
    )
}

fn bash_init(exe: &str) -> String {
    format!(
        r#"_DIMASTER_HIST_SESSION="${{_DIMASTER_HIST_SESSION:-$(date +%s)-$$}}"
_dimaster_hist_search() {{
  local out
  out="$({exe} history search --query "$READLINE_LINE" --session "$_DIMASTER_HIST_SESSION")"
  if [[ "$out" == __DIMASTER_RUN__:* ]]; then
    READLINE_LINE="${{out#__DIMASTER_RUN__:}}"
    READLINE_POINT=${{#READLINE_LINE}}
  elif [[ "$out" == __DIMASTER_EDIT__:* ]]; then
    READLINE_LINE="${{out#__DIMASTER_EDIT__:}}"
    READLINE_POINT=${{#READLINE_LINE}}
  fi
}}
bind -x '"\C-r": _dimaster_hist_search'
bind -x '"\e[A": _dimaster_hist_search'
bind -x '"\eOA": _dimaster_hist_search'
"#
    )
}

fn fish_init(exe: &str) -> String {
    format!(
        r#"set -gx _DIMASTER_HIST_SESSION (test -n "$_DIMASTER_HIST_SESSION"; and echo "$_DIMASTER_HIST_SESSION"; or echo (date +%s)-$fish_pid)
function _dimaster_hist_postexec --on-event fish_postexec
  set -l code $status
  {exe} history record --cmd "$argv[1]" --cwd "$PWD" --exit $code --duration "$CMD_DURATION" --session "$_DIMASTER_HIST_SESSION" --shell fish >/dev/null 2>&1 &
end
function _dimaster_hist_search
  set -l out ({exe} history search --query (commandline) --session "$_DIMASTER_HIST_SESSION")
  if string match -q '__DIMASTER_RUN__:*' -- "$out"
    commandline -r (string replace '__DIMASTER_RUN__:' '' -- "$out")
    commandline -f execute
  else if string match -q '__DIMASTER_EDIT__:*' -- "$out"
    commandline -r (string replace '__DIMASTER_EDIT__:' '' -- "$out")
  end
end
bind \cr _dimaster_hist_search
bind \e\[A _dimaster_hist_search
bind -k up _dimaster_hist_search
"#
    )
}
