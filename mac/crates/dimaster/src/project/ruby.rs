//! Ruby: задачи Rakefile и команды Rails.

use regex::Regex;

use super::source::{Source, plain};

const FILES: [&str; 3] = ["Rakefile", "rakefile", "Rakefile.rb"];

// `task :name`, `task "ns:name"`, `task name: [deps]`, `task default: :build`
fn task_names(text: &str) -> Vec<String> {
    let re =
        Regex::new(r#"^\s*task\s*\(?\s*[:"']?([A-Za-z0-9_][A-Za-z0-9_:.-]*)"#).expect("шаблон");
    let found = text
        .lines()
        .filter_map(|l| Some(re.captures(l)?[1].trim_end_matches(':').to_owned()));
    found.filter(|n| plain(n)).collect()
}

fn rails(source: &Source) -> Vec<String> {
    if !source.exists("bin/rails") {
        return Vec::new();
    }
    ["server", "test", "console", "routes"]
        .map(|c| format!("bin/rails {c}"))
        .to_vec()
}

pub(super) fn commands(source: &Source) -> Vec<String> {
    let text = source.first(&FILES).unwrap_or_default();
    let mut found: Vec<String> = task_names(&text)
        .iter()
        .map(|n| format!("rake {n}"))
        .collect();
    found.extend(rails(source));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_every_rake_task_style() {
        let text = "task :build\ntask \"ns:test\" do\nend\n  task lint: [:x]\ntask default: :build\n# task :commented\nputs 'task'\n";
        assert_eq!(task_names(text), ["build", "ns:test", "lint", "default"]);
    }
}
