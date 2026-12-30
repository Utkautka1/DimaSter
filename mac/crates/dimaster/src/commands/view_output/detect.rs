//! Что за данные в тексте: JSON, строки JSON, таблица любого вида или просто
//! строки. Вид таблицы определяется по разделителю, по пробелам между
//! столбцами или по выравниванию относительно заголовка.

use regex::Regex;
use serde_json::Value;

/// Расширение файла для `dimaster view` и его содержимое.
pub(crate) type Found = (&'static str, String);

type Rows = Vec<Vec<String>>;

fn json(text: &str) -> Option<Found> {
    let trimmed = text.trim();
    if trimmed.starts_with(['{', '[']) && serde_json::from_str::<Value>(trimmed).is_ok() {
        return Some(("json", trimmed.to_owned()));
    }
    // по одному JSON в строке (логи, `journalctl -o json`) — это массив
    let lines: Vec<&str> = trimmed.lines().filter(|l| !l.trim().is_empty()).collect();
    let all = lines.len() > 1
        && lines
            .iter()
            .all(|l| serde_json::from_str::<Value>(l).is_ok());
    all.then(|| ("json", format!("[{}]", lines.join(","))))
}

// столбцы по разделителю: одинаковое число у большинства строк
fn consistent(rows: Rows) -> Option<Rows> {
    let width = rows.first()?.len();
    let same = rows.iter().filter(|r| r.len() == width).count();
    (rows.len() >= 2 && width >= 2 && same * 10 >= rows.len() * 8).then_some(rows)
}

// разделительные строки markdown и psql: `|---|---|`, `---+---`
fn is_rule(line: &str) -> bool {
    let line = line.trim();
    !line.is_empty()
        && line.contains('-')
        && line
            .chars()
            .all(|c| matches!(c, '-' | '|' | '+' | ':' | ' '))
}

fn by_delimiter(lines: &[&str], delimiter: char) -> Option<Rows> {
    let rows = lines.iter().filter(|l| !is_rule(l));
    let split = |l: &&str| {
        let inner = l
            .trim()
            .trim_start_matches(delimiter)
            .trim_end_matches(delimiter);
        inner
            .split(delimiter)
            .map(|c| c.trim().to_owned())
            .collect()
    };
    consistent(rows.map(split).collect())
}

fn by_gap(lines: &[&str], gap: usize) -> Option<Rows> {
    if gap == 0 {
        return None;
    }
    let re = Regex::new(&format!(" {{{gap},}}")).ok()?;
    consistent(
        lines
            .iter()
            .map(|l| re.split(l.trim()).map(str::to_owned).collect())
            .collect(),
    )
}

// начала слов заголовка, перед которыми у большинства строк пустое место
fn cuts(header: &[char], body: &[Vec<char>]) -> Vec<usize> {
    let starts = (1..header.len()).filter(|&i| header[i] != ' ' && header[i - 1] == ' ');
    let gutter = |&i: &usize| {
        let blank = body
            .iter()
            .filter(|r| r.get(i - 1).is_none_or(|c| *c == ' '))
            .count();
        blank * 10 >= body.len() * 8
    };
    starts.filter(gutter).collect()
}

// столбцы фиксированной ширины по положению слов заголовка (`ps`, `df -h`)
fn by_position(lines: &[&str]) -> Option<Rows> {
    let chars: Vec<Vec<char>> = lines.iter().map(|l| l.chars().collect()).collect();
    let cuts = cuts(chars.first()?, &chars[1..]);
    if cuts.is_empty() {
        return None;
    }
    let cell = |row: &Vec<char>, from: usize, to: usize| {
        let end = to.min(row.len());
        row.get(from..end.max(from)).map_or(String::new(), |s| {
            s.iter().collect::<String>().trim().to_owned()
        })
    };
    let edges: Vec<usize> = std::iter::once(0).chain(cuts).chain([usize::MAX]).collect();
    let split = |row: &Vec<char>| edges.windows(2).map(|w| cell(row, w[0], w[1])).collect();
    let rows: Rows = chars.iter().map(split).collect();
    // в настоящей таблице почти нет пустых ячеек; у обычного текста они есть
    let body = &rows[1..];
    let full = body
        .iter()
        .filter(|r| r.iter().all(|c| !c.is_empty()))
        .count();
    let table = body.len() >= 2 && full * 10 >= body.len() * 9;
    consistent(rows).filter(|_| table)
}

fn tsv(rows: &Rows) -> String {
    rows.iter()
        .map(|r| r.join("\t"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Таблица любого вида; `None`, если на таблицу не похоже.
fn table(text: &str, gap: usize) -> Option<Found> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() < 2 {
        return None;
    }
    if by_delimiter(&lines, '\t').is_some() {
        return Some(("tsv", lines.join("\n")));
    }
    if by_delimiter(&lines, ',').is_some() && !lines[0].starts_with('|') {
        return Some(("csv", lines.join("\n")));
    }
    let rows = by_delimiter(&lines, '|')
        .or_else(|| by_delimiter(&lines, ';'))
        .or_else(|| by_gap(&lines, gap))
        .or_else(|| by_position(&lines))?;
    Some(("tsv", tsv(&rows)))
}

// любой текст как один столбец: открывать можно всегда
fn as_lines(text: &str) -> Option<Found> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let quoted = lines
        .iter()
        .map(|l| format!("\"{}\"", l.replace('"', "\"\"")));
    let body: Vec<String> = quoted.collect();
    (!body.is_empty()).then(|| ("csv", format!("line\n{}", body.join("\n"))))
}

/// JSON, таблица или, если `lines`, текст по строкам.
pub(crate) fn detect(text: &str, gap: usize, lines: bool) -> Option<Found> {
    let known = json(text).or_else(|| table(text, gap));
    known.or_else(|| as_lines(text).filter(|_| lines))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(text: &str) -> Option<&'static str> {
        detect(text, 2, false).map(|f| f.0)
    }

    #[test]
    fn recognizes_json_lines_and_delimited_tables() {
        assert_eq!(kind("{\"a\": 1}"), Some("json"));
        let lines = detect("{\"a\":1}\n{\"a\":2}\n", 2, false).expect("jsonl");
        assert_eq!(lines, ("json", "[{\"a\":1},{\"a\":2}]".to_owned()));
        assert_eq!(kind("a\tb\n1\t2"), Some("tsv"));
        assert_eq!(kind("a,b\n1,2\n3,4"), Some("csv"));
        assert_eq!(
            detect("a;b\n1;2", 2, false),
            Some(("tsv", "a\tb\n1\t2".to_owned()))
        );
    }

    #[test]
    fn markdown_and_psql_tables_lose_their_borders() {
        let markdown = "| name | port |\n|---|---|\n| web | 80 |\n| db | 5432 |";
        assert_eq!(
            detect(markdown, 2, false),
            Some(("tsv", "name\tport\nweb\t80\ndb\t5432".to_owned()))
        );
        let psql = " id | name\n----+------\n  1 | ann\n  2 | bob";
        assert_eq!(
            detect(psql, 2, false),
            Some(("tsv", "id\tname\n1\tann\n2\tbob".to_owned()))
        );
    }

    #[test]
    fn aligned_tables_with_spaces_inside_cells_follow_the_header() {
        let gap = "NAME  STATUS\nweb   up\ndb    down";
        assert_eq!(
            detect(gap, 2, false),
            Some(("tsv", "NAME\tSTATUS\nweb\tup\ndb\tdown".to_owned()))
        );
        // `df`: в последнем заголовке пробел, в ячейках пути с пробелами и без
        let df = "Filesystem     Size Used Mounted on\n/dev/sda1       50G  20G /\ntmpfs          2.0G    0 /run/user\n/dev/sdb1      100G  10G /mnt/my disk";
        let rows = detect(df, 2, false).expect("df").1;
        assert!(
            rows.contains("/dev/sdb1\t100G\t10G\t/mnt/my disk"),
            "{rows}"
        );
        assert!(
            rows.starts_with("Filesystem\tSize\tUsed\tMounted on"),
            "{rows}"
        );
    }

    #[test]
    fn plain_text_opens_line_by_line_only_when_allowed() {
        assert_eq!(kind("привет мир"), None);
        assert_eq!(kind("a b\nc d e\nf"), None);
        let text = detect("привет \"мир\"\nвторая", 2, true).expect("строки");
        assert_eq!(
            text,
            ("csv", "line\n\"привет \"\"мир\"\"\"\n\"вторая\"".to_owned())
        );
        assert_eq!(detect("   \n", 2, true), None);
    }
}
