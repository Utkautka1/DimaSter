//! Отбор, сортировка и дерево: из всех процессов — строки таблицы.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::process::Process;

/// Процесс в таблице и его глубина в дереве.
pub(crate) type Row = (usize, usize);

fn order(column: &str, a: &Process, b: &Process) -> Ordering {
    match column {
        "pid" => a.pid.cmp(&b.pid),
        "user" => a.user.cmp(&b.user),
        "nice" => a.nice.cmp(&b.nice),
        "threads" => b.threads.cmp(&a.threads),
        "memory" | "mem" => b.memory.cmp(&a.memory),
        "state" => a.state.cmp(&b.state),
        "time" => b.ticks.cmp(&a.ticks),
        "command" => a.command.cmp(&b.command),
        _ => b.cpu.total_cmp(&a.cpu),
    }
}

// потомки выводятся под родителем в том же порядке сортировки
fn tree(all: &[Process], sorted: &[usize]) -> Vec<Row> {
    let present: HashSet<i32> = sorted.iter().map(|&i| all[i].pid).collect();
    let mut children: HashMap<i32, Vec<usize>> = HashMap::new();
    let mut roots = Vec::new();
    for &index in sorted {
        let parent = all[index].parent;
        match present.contains(&parent) && parent != all[index].pid {
            true => children.entry(parent).or_default().push(index),
            false => roots.push(index),
        }
    }
    let mut stack: Vec<Row> = roots.into_iter().rev().map(|i| (i, 0)).collect();
    walk_tree(all, sorted, &mut children, &mut stack)
}

fn walk_tree(
    all: &[Process],
    sorted: &[usize],
    children: &mut HashMap<i32, Vec<usize>>,
    stack: &mut Vec<Row>,
) -> Vec<Row> {
    let mut rows = Vec::with_capacity(sorted.len());
    loop {
        while let Some((index, depth)) = stack.pop() {
            rows.push((index, depth));
            let below = children.remove(&all[index].pid).unwrap_or_default();
            stack.extend(below.into_iter().rev().map(|i| (i, depth + 1)));
        }
        // Если гонка в /proc дала цикл родителей, оставшиеся узлы выводим как корни.
        let Some(&next) = sorted
            .iter()
            .find(|&&i| children.contains_key(&all[i].parent))
        else {
            break;
        };
        if let Some(group) = children.remove(&all[next].parent) {
            stack.extend(group.into_iter().rev().map(|i| (i, 0)));
        }
    }
    rows
}

pub(crate) struct Filter<'a> {
    pub(crate) text: &'a str,
    pub(crate) user: Option<u32>,
    pub(crate) sort: &'a str,
    pub(crate) reverse: bool,
    pub(crate) tree: bool,
}

pub(crate) fn rows(all: &[Process], filter: &Filter) -> Vec<Row> {
    let wanted = filter.text.to_lowercase();
    let fits = |p: &Process| {
        filter.user.is_none_or(|u| p.user == u)
            && (p.command.to_lowercase().contains(&wanted) || p.pid.to_string() == wanted)
    };
    let mut found: Vec<usize> = (0..all.len()).filter(|&i| fits(&all[i])).collect();
    found.sort_by(|&a, &b| {
        let by = order(filter.sort, &all[a], &all[b]).then(all[a].pid.cmp(&all[b].pid));
        if filter.reverse { by.reverse() } else { by }
    });
    match filter.tree {
        true => tree(all, &found),
        false => found.into_iter().map(|i| (i, 0)).collect(),
    }
}
