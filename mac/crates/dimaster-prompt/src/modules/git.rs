//! Модули Git: определение ветки на чистом Rust и разбор статуса репозитория.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{GitStatusSymbols, PromptConfig};
use crate::context::Context;
use crate::render::pill;

/// Разобранные флаги состояния рабочего дерева Git.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RepoStatus {
    /// Имя ветки или короткий хеш detached HEAD.
    pub branch: Option<String>,
    /// Есть конфликт слияния.
    pub conflicted: bool,
    /// Есть staged-изменения.
    pub staged: bool,
    /// Есть изменённые отслеживаемые файлы.
    pub modified: bool,
    /// Есть удалённые файлы.
    pub deleted: bool,
    /// Есть переименованные файлы.
    pub renamed: bool,
    /// Есть неотслеживаемые файлы.
    pub untracked: bool,
    /// Есть коммиты впереди удалённой ветки.
    pub ahead: usize,
    /// Есть коммиты позади удалённой ветки.
    pub behind: usize,
}

/// Находит каталог `.git` (поддерживая обычные репозитории и worktree).
pub fn find_git_dir(start: &Path) -> Option<PathBuf> {
    for dir in start.ancestors() {
        let dot = dir.join(".git");
        if dot.is_dir() {
            return Some(dot);
        }
        if dot.is_file() {
            return read_gitdir_file(dir, &dot);
        }
    }
    None
}

fn read_gitdir_file(repo_root: &Path, file: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(file).ok()?;
    let raw = text.lines().next()?.strip_prefix("gitdir:")?.trim();
    let path = PathBuf::from(raw);
    Some(if path.is_absolute() {
        path
    } else {
        repo_root.join(path)
    })
}

/// Читает текущую ветку (или короткий SHA) напрямую из `.git/HEAD`.
pub fn read_head_branch(git_dir: &Path) -> Option<String> {
    let head = std::fs::read_to_string(git_dir.join("HEAD")).ok()?;
    let line = head.trim();
    if let Some(ref_path) = line.strip_prefix("ref: ") {
        let branch = ref_path
            .strip_prefix("refs/heads/")
            .unwrap_or(ref_path)
            .to_owned();
        return Some(branch);
    }
    line.get(..7).map(str::to_owned)
}

/// Рендерит сегмент `git_branch`.
pub fn render_branch(cfg: &PromptConfig, ctx: &Context) -> String {
    if !cfg.git_branch.enabled {
        return String::new();
    }
    let Some(branch) = find_git_dir(&ctx.cwd).and_then(|d| read_head_branch(&d)) else {
        return String::new();
    };
    pill::render_pill(
        &cfg.git_branch,
        &branch,
        &cfg.left_cap,
        &cfg.right_cap,
        &cfg.separator,
        ctx.shell,
    )
}

/// Рендерит сегмент `git_status` с настраиваемыми символами.
pub fn render_status(cfg: &PromptConfig, ctx: &Context) -> String {
    if !cfg.git_status.enabled || find_git_dir(&ctx.cwd).is_none() {
        return String::new();
    }
    let status = query_git_status(&ctx.cwd);
    let has_stash = find_git_dir(&ctx.cwd).is_some_and(has_stash_entry);
    let text = format_status(&status, &cfg.git_symbols, has_stash);
    pill::render_pill(
        &cfg.git_status,
        &text,
        &cfg.left_cap,
        &cfg.right_cap,
        &cfg.separator,
        ctx.shell,
    )
}

fn has_stash_entry(git_dir: PathBuf) -> bool {
    std::fs::metadata(git_dir.join("refs/stash")).is_ok()
}

fn query_git_status(cwd: &Path) -> RepoStatus {
    let Ok(out) = Command::new("git")
        .args([
            "--no-optional-locks",
            "status",
            "--porcelain=v1",
            "--branch",
        ])
        .current_dir(cwd)
        .output()
    else {
        return RepoStatus::default();
    };
    if !out.status.success() {
        return RepoStatus::default();
    }
    parse_porcelain(&String::from_utf8_lossy(&out.stdout))
}

/// Разбирает вывод `git status --porcelain=v1 --branch`.
pub fn parse_porcelain(output: &str) -> RepoStatus {
    let mut st = RepoStatus::default();
    for line in output.lines() {
        if let Some(header) = line.strip_prefix("## ") {
            parse_branch_header(header, &mut st);
        } else if line.len() >= 2 {
            parse_entry_flags(&line[..2], &mut st);
        }
    }
    st
}

fn parse_branch_header(header: &str, st: &mut RepoStatus) {
    let name = header.split("...").next().unwrap_or(header).trim();
    if !name.is_empty() {
        st.branch = Some(name.to_owned());
    }
    if let Some(meta) = header.split('[').nth(1).and_then(|s| s.strip_suffix(']')) {
        for part in meta.split(',') {
            let part = part.trim();
            if let Some(n) = part.strip_prefix("ahead ") {
                st.ahead = n.trim().parse().unwrap_or(0);
            } else if let Some(n) = part.strip_prefix("behind ") {
                st.behind = n.trim().parse().unwrap_or(0);
            }
        }
    }
}

fn parse_entry_flags(xy: &str, st: &mut RepoStatus) {
    if xy == "??" {
        st.untracked = true;
        return;
    }
    let bytes = xy.as_bytes();
    let (x, y) = (bytes[0], bytes[1]);
    if matches!(xy, "DD" | "AU" | "UD" | "UA" | "DU" | "AA" | "UU") {
        st.conflicted = true;
        return;
    }
    if matches!(x, b'A' | b'M' | b'T' | b'C') {
        st.staged = true;
    }
    if x == b'R' || y == b'R' {
        st.renamed = true;
    }
    if x == b'D' || y == b'D' {
        st.deleted = true;
    }
    if y == b'M' || y == b'T' {
        st.modified = true;
    }
}

/// Собирает строку символов `git_status` в порядке Starship.
pub fn format_status(st: &RepoStatus, sym: &GitStatusSymbols, has_stash: bool) -> String {
    let mut out = String::new();
    push_if(&mut out, st.conflicted, &sym.conflicted);
    push_if(&mut out, st.staged, &sym.staged);
    push_if(&mut out, st.deleted, &sym.deleted);
    push_if(&mut out, st.renamed, &sym.renamed);
    push_if(&mut out, st.modified, &sym.modified);
    push_if(&mut out, st.untracked, &sym.untracked);
    push_if(&mut out, has_stash, &sym.stashed);
    match (st.ahead > 0, st.behind > 0) {
        (true, true) => out.push_str(&sym.diverged),
        (true, false) => out.push_str(&sym.ahead),
        (false, true) => out.push_str(&sym.behind),
        (false, false) => {}
    }
    out
}

fn push_if(out: &mut String, cond: bool, text: &str) {
    if cond {
        out.push_str(text);
    }
}
