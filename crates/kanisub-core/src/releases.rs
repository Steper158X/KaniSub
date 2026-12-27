//! The versions of KaniSub that GitHub lists: which of them is news to whoever
//! runs this one, and what its text says. All of it comes from outside, so
//! nothing here trusts it: docs/decisions/updates.md.

use semver::Version;
use serde_json::Value;

/// Where the versions are. No other address is ever opened.
const PAGE: &str = "https://github.com/Steper158X/KaniSub/releases/tag/";
/// More are not looked at, nor more characters of a text or rows of it.
const MOST: usize = 100;
const MOST_TEXT: usize = 20_000;
const MOST_ROWS: usize = 400;

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    /// As it is written on GitHub, without the `v`.
    pub name: String,
    version: Version,
    /// For trying out.
    pub is_test: bool,
    /// As it was written, for [`what_is_new`].
    pub text: String,
}

/// `v0.2.0`, or `0.3.0-beta.1`.
fn version(tag: &str) -> Option<Version> {
    // Nothing that would mean something in an address.
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    let tag = tag.strip_prefix('v').unwrap_or(tag);
    (tag.len() <= 40 && tag.chars().all(is_plain)).then(|| Version::parse(tag).ok()).flatten()
}

impl Release {
    /// `None` when the tag is no version.
    pub fn new(tag: &str, is_test: bool, text: &str) -> Option<Self> {
        let version = version(tag)?;
        let is_test = is_test || !version.pre.is_empty();
        Some(Release { name: version.to_string(), version, is_test, text: text.chars().take(MOST_TEXT).collect() })
    }

    /// The page to download it from.
    pub fn page(&self) -> String {
        format!("{PAGE}v{}", self.name)
    }
}

/// The versions in an answer of GitHub, without drafts and what has no version
/// for its tag. `None` when it is no list at all.
pub fn read(answer: &[u8]) -> Option<Vec<Release>> {
    let list: Value = serde_json::from_slice(answer).ok()?;
    let one = |one: &Value| {
        let is_out = one["draft"] == Value::Bool(false);
        // Without the mark it is not known to be a finished one.
        let is_test = one["prerelease"] != Value::Bool(false);
        Release::new(one["tag_name"].as_str().filter(|_| is_out)?, is_test, one["body"].as_str().unwrap_or_default())
    };
    Some(list.as_array()?.iter().take(MOST).filter_map(one).collect())
}

/// The newest of `all` that is news to who runs `mine`. A test version hears
/// of test versions too, a finished one only of finished ones.
pub fn news<'a>(all: &'a [Release], mine: &str) -> Option<&'a Release> {
    let mine = Version::parse(mine).ok()?;
    let own = all.iter().find(|one| one.version == mine);
    // One that GitHub does not list: before 1.0.0 all are taken for tests.
    let hears_tests = own.map_or(mine.major == 0 || !mine.pre.is_empty(), |own| own.is_test);
    let is_news = |one: &&Release| one.version > mine && (hears_tests || !one.is_test);
    all.iter().filter(is_news).max_by(|a, b| a.version.cmp(&b.version))
}

/// A row of a release's text, with none of the signs that format it.
#[derive(Debug, Clone, PartialEq)]
pub enum Row {
    Heading(String),
    Point(String),
    Plain(String),
}

impl Row {
    pub fn text(&self) -> &str {
        let (Row::Heading(text) | Row::Point(text) | Row::Plain(text)) = self;
        text
    }
}

/// How a release's text is put together for its readers: docs/releasing.md.
#[derive(Debug, Clone, Copy)]
pub struct Reader<'a> {
    /// The language wanted, by its own name for itself. Its part begins with
    /// that as a heading; what comes before the first such is in English.
    pub language: &'a str,
    /// All languages there are, by the same names.
    pub languages: &'a [String],
    /// The heading over what is new, in each of them.
    pub news: &'a [String],
}

/// What `text` says is new, or all it says in that language where it has no
/// such heading.
pub fn what_is_new(text: &str, reader: Reader) -> Vec<Row> {
    let rows = rows(text);
    let is_language = |row: &(usize, Row)| matches!(&row.1, Row::Heading(name) if row.0 > 0 && reader.languages.iter().any(|language| language == name));
    let first = rows.iter().position(is_language).unwrap_or(rows.len());
    let wanted = rows.iter().position(|row| is_language(row) && row.1.text() == reader.language);
    let mut part = match wanted {
        Some(at) => {
            let rest = &rows[at + 1..];
            &rest[..rest.iter().position(is_language).unwrap_or(rest.len())]
        }
        None if first > 0 => &rows[..first],
        None => &rows[..],
    };
    let same = |text: &str, news: &String| text.to_lowercase() == news.to_lowercase();
    let is_news = |row: &(usize, Row)| row.0 > 0 && reader.news.iter().any(|news| same(row.1.text(), news));
    if let Some(at) = part.iter().position(is_news) {
        let level = part[at].0;
        let rest = &part[at + 1..];
        let end = rest.iter().position(|row| row.0 > 0 && row.0 <= level).unwrap_or(rest.len());
        if end > 0 {
            part = &rest[..end];
        }
    }
    // The English part tells the others where theirs is.
    let is_for_others = |row: &Row| {
        !row.text().contains(|c: char| c.is_ascii_alphanumeric()) && row.text().contains(char::is_alphabetic)
    };
    let has_own = wanted.is_none() && part.iter().any(|(_, row)| !is_for_others(row));
    let part = part.iter().filter(|(_, row)| !(has_own && is_for_others(row)));
    part.take(MOST_ROWS).map(|(_, row)| row.clone()).collect()
}

/// Takes out what is no text: control characters, signs that turn the text
/// around them, and what cannot be seen at all.
fn clean(text: &str) -> String {
    let is_bad = |c: char| {
        matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}')
            || matches!(c, '\u{feff}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
            || c.is_control() && c != '\n'
    };
    text.replace("\r\n", "\n")
        .chars()
        .map(|c| match c {
            '\t' => ' ',
            '\r' | '\u{2028}' | '\u{2029}' => '\n',
            other => other,
        })
        .filter(|c| !is_bad(*c))
        .collect()
}

/// Without the comments, which GitHub does not show either.
fn without_comments(text: &str) -> String {
    let mut parts = text.split("<!--");
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |said, part| said + part.split_once("-->").map_or("", |(_, rest)| rest))
}

/// A heading and its level, from one to six.
fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.bytes().take_while(|byte| *byte == b'#').count();
    let text = line[level..].strip_prefix(' ').filter(|_| (1..=6).contains(&level))?;
    Some((level, text.trim().trim_end_matches('#').trim_end()))
}

/// `text` row by row; the level of a heading, or zero, comes with each.
fn rows(text: &str) -> Vec<(usize, Row)> {
    let text = without_comments(&clean(text));
    let mut rows: Vec<(usize, Row)> = Vec::new();
    let mut lines = text.lines().peekable();
    let is_rule = |line: &str, signs: &[char]| line.len() >= 3 && line.chars().all(|c| signs.contains(&c));
    let is_table = |line: &str| line.starts_with('|') && is_rule(line, &['|', '-', ':', ' ']);
    let mut goes_on = false;
    while let Some(raw) = lines.next() {
        let line = raw.trim();
        // The names of the columns say little without the lines around them.
        let is_head = line.starts_with('|') && lines.peek().is_some_and(|next| is_table(next.trim()));
        let is_drawn = ["-", "*", "_"].iter().any(|sign| is_rule(line, &[sign.chars().next().unwrap_or(' '), ' ']));
        if line.is_empty() || is_head || is_table(line) || is_drawn || line.starts_with("```") {
            goes_on = false;
            continue;
        }
        if let Some((level, text)) = heading(line) {
            rows.push((level, Row::Heading(plain(text))));
            goes_on = false;
        } else if let Some(point) = ["- ", "* ", "+ "].iter().find_map(|sign| line.strip_prefix(sign)) {
            rows.push((0, Row::Point(plain(point))));
            goes_on = true;
        } else if line.starts_with('|') {
            let cells: Vec<_> = line.split('|').map(plain).filter(|cell| !cell.is_empty()).collect();
            rows.push((0, Row::Point(cells.join(" – "))));
        } else if let (true, true, Some((_, Row::Point(point)))) = (goes_on, raw.starts_with("  "), rows.last_mut()) {
            point.push(' ');
            point.push_str(&plain(line));
        } else {
            rows.push((0, Row::Plain(plain(line.trim_start_matches("> ")))));
            goes_on = false;
        }
    }
    rows.retain(|(_, row)| !row.text().is_empty());
    rows
}

/// A line without its signs: a link is its words, a picture is nothing.
fn plain(line: &str) -> String {
    let mut said = String::new();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        // `[words](address)`, where the words may have code in them.
        let link = |text: &str| {
            let (words, rest) = text.split_once("](")?;
            let (_, rest) = rest.split_once(')')?;
            Some((words.len(), text.len() - rest.len()))
        };
        rest = match c {
            '`' => match after.split_once('`') {
                Some((code, rest)) => {
                    said.push_str(code);
                    rest
                }
                None => after,
            },
            '\\' if after.starts_with(|c: char| c.is_ascii_punctuation()) => {
                said.push_str(&after[..1]);
                &after[1..]
            }
            '*' if after.starts_with('*') => &after[1..],
            '!' if after.starts_with('[') && link(&after[1..]).is_some() => {
                let (_, end) = link(&after[1..]).unwrap_or_default();
                &after[1 + end..]
            }
            '[' if link(after).is_some() => {
                let (words, end) = link(after).unwrap_or_default();
                said.push_str(&after[..words].replace(['`', '*'], ""));
                &after[end..]
            }
            // A tag of HTML, or an address between the same signs.
            '<' if after.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') && after.contains('>') => {
                let (tag, rest) = after.split_once('>').unwrap_or_default();
                if tag.contains("://") {
                    said.push_str(tag);
                }
                rest
            }
            other => {
                said.push(other);
                after
            }
        };
    }
    said.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(tags: &[(&str, bool)]) -> Vec<Release> {
        tags.iter().filter_map(|(tag, is_test)| Release::new(tag, *is_test, "")).collect()
    }

    fn news_of(tags: &[(&str, bool)], mine: &str) -> Option<String> {
        news(&all(tags), mine).map(|one| one.name.clone())
    }

    #[test]
    fn versions_are_compared_as_versions() {
        let order = [
            "v0.9.0",
            "0.10.0-alpha",
            "v0.10.0-alpha.1",
            "v0.10.0-beta.2",
            "v0.10.0-beta.11",
            "v0.10.0-rc.1",
            "v0.10.0",
            "v0.10.1",
            "v1.0.0",
        ];
        for (at, older) in order.iter().enumerate() {
            for newer in &order[at + 1..] {
                assert!(version(older) < version(newer), "{older} and {newer}");
                let mine = older.trim_start_matches('v');
                assert_eq!(news_of(&[(newer, true), (older, true)], mine).unwrap(), newer.trim_start_matches('v'));
                assert_eq!(news_of(&[(older, true)], newer.trim_start_matches('v')), None);
            }
            assert_eq!(news_of(&[(older, true)], older.trim_start_matches('v')), None);
        }
        // The newest, not the first in the list.
        assert_eq!(news_of(&[("v0.2.1", false), ("v0.10.0", false), ("v0.9.0", false)], "0.2.0").unwrap(), "0.10.0");
    }

    #[test]
    fn what_is_no_version_is_left_out() {
        for tag in
            ["", "v", "latest", "0.2", "v0.2.0/../../x", "v0.2.0?x", "v0.2.0+build", "v0.2.0 ", "vv1.0.0", "v01.0.0"]
        {
            assert_eq!(version(tag), None, "{tag}");
        }
        assert_eq!(version(&format!("v1.0.0-{}", "a".repeat(100))), None);
    }

    #[test]
    fn who_runs_a_finished_version_hears_of_no_test() {
        let list = [("v0.4.0-beta.1", false), ("v0.3.0", true), ("v0.2.1", false), ("v0.2.0", false), ("v0.1.0", true)];
        assert_eq!(news_of(&list, "0.2.0").unwrap(), "0.2.1");
        assert_eq!(news_of(&list, "0.2.1"), None);
        assert_eq!(news_of(&list, "0.1.0").unwrap(), "0.4.0-beta.1");
        assert_eq!(news_of(&list, "0.3.0").unwrap(), "0.4.0-beta.1");
        // Those GitHub does not know.
        assert_eq!(news_of(&list, "0.1.5").unwrap(), "0.4.0-beta.1");
        assert_eq!(news_of(&[("v2.0.0", true), ("v1.5.0", false)], "1.0.0").unwrap(), "1.5.0");
        assert_eq!(news_of(&[("v2.0.0", true), ("v1.5.0", false)], "1.0.0-rc.1").unwrap(), "2.0.0");
    }

    /// What GitHub answers once 0.2.0, the first finished version, is published.
    #[test]
    fn who_runs_0_2_0_has_the_newest_until_there_is_another_finished_one() {
        let news_with = |more: &str, mine: &str| {
            let list = format!(
                r#"[{more}{{"tag_name":"v0.2.0","draft":false,"prerelease":false,"body":""}},
                {{"tag_name":"v0.1.0","draft":false,"prerelease":true,"body":""}}]"#
            );
            news(&read(list.as_bytes()).unwrap(), mine).map(|one| one.name.clone())
        };
        assert_eq!(news_with("", "0.2.0"), None);
        assert_eq!(news_with("", "0.1.0").unwrap(), "0.2.0");
        let test = r#"{"tag_name":"v0.3.0-beta.1","draft":false,"prerelease":true,"body":""},"#;
        assert_eq!(news_with(test, "0.2.0"), None);
        let finished = r#"{"tag_name":"v0.2.1","draft":false,"prerelease":false,"body":""},"#;
        assert_eq!(news_with(&format!("{finished}{test}"), "0.2.0").unwrap(), "0.2.1");
    }

    #[test]
    fn answers_that_are_none_do_no_harm() {
        let deep = "[".repeat(100_000);
        for bad in ["", "null", "{}", "{\"message\":\"Not Found\"}", "[{", "<html>", "\"x\"", &deep] {
            assert_eq!(read(bad.as_bytes()), None, "{:.20}", bad);
        }
        assert_eq!(read(&[0xff, 0xfe, b'[', b']']), None);
        let odd = r#"[1, null, [], {}, {"tag_name": 5, "draft": false}, {"tag_name": "v9.0.0"},
            {"tag_name": "v8.0.0", "draft": true, "prerelease": false}, {"tag_name": "v7.0.0", "draft": "false"},
            {"tag_name": "v0.3.0", "draft": false, "prerelease": false, "body": null},
            {"tag_name": "v0.4.0", "draft": false, "body": 7, "html_url": "https://evil.example/"}]"#;
        let found = read(odd.as_bytes()).unwrap();
        assert_eq!(
            found.iter().map(|one| (&*one.name, one.is_test)).collect::<Vec<_>>(),
            [("0.3.0", false), ("0.4.0", true)]
        );
        assert_eq!(found[1].page(), "https://github.com/Steper158X/KaniSub/releases/tag/v0.4.0");
        let many = format!("[{}]", vec![r#"{"tag_name":"v1.0.0","draft":false}"#; 5000].join(","));
        assert_eq!(read(many.as_bytes()).unwrap().len(), MOST);
        let long = Release::new("v1.0.0", false, &"ก".repeat(1_000_000)).unwrap();
        assert_eq!(long.text.chars().count(), MOST_TEXT);
    }

    fn languages() -> Vec<String> {
        ["English", "ไทย"].map(str::to_owned).to_vec()
    }

    fn read_in(language: &str, text: &str) -> Vec<Row> {
        let news = ["What is new", "มีอะไรใหม่"].map(str::to_owned);
        what_is_new(text, Reader { language, languages: &languages(), news: &news })
    }

    fn english(text: &str) -> Vec<Row> {
        read_in("English", text)
    }

    fn thai(text: &str) -> Vec<Row> {
        read_in("ไทย", text)
    }

    #[test]
    fn hostile_texts_become_plain() {
        let text = "a\u{202e}b\u{2066}c\u{7}\u{0}\u{1b}[31md\u{feff}\u{200f}\t<script>alert(1)</script>";
        assert_eq!(english(text), [Row::Plain("abc[31md alert(1)".to_owned())]);
        for odd in [
            "[",
            "![",
            "[](",
            "`",
            "\\",
            "<",
            "<a",
            "**",
            "[a](b",
            "|",
            "<!--",
            "# ",
            "-->",
            "[`](x)`",
            "\\ก",
            "[ก](ข)",
        ] {
            english(odd);
            thai(&format!("{odd}{odd}\n{odd}"));
        }
        assert!(english(&"- x\n".repeat(10_000)).len() <= MOST_ROWS);
        // Signs from two languages are no reason to lose Thai.
        assert_eq!(thai("น้ำ\u{200b}ใจ"), [Row::Plain("น้ำ\u{200b}ใจ".to_owned())]);
    }

    #[test]
    fn a_text_is_read_in_the_language_of_the_interface() {
        let text = "<!-- not\nshown -->\r\nภาษาไทยอยู่ด้านล่าง\r\n\r\nIntro.\r\n\r\n## What is new\r\n\r\n- **One** [thing](https://x)\r\n  goes on\r\n\
                    - `a_b` two\r\n\r\n### More\r\n\r\nWords.\r\n\r\n## Files\r\n\r\n| For | File |\r\n|---|---:|\r\n| Windows | `x.exe` |\r\n\r\n---\r\n\r\n\
                    ## ไทย\r\n\r\nบทนำ\r\n\r\n### มีอะไรใหม่\r\n\r\n- หนึ่ง\r\n\r\n### ไฟล์\r\n\r\nอื่น";
        let row = str::to_owned;
        assert_eq!(
            english(text),
            [
                Row::Point(row("One thing goes on")),
                Row::Point(row("a_b two")),
                Row::Heading(row("More")),
                Row::Plain(row("Words.")),
            ]
        );
        assert_eq!(thai(text), [Row::Point(row("หนึ่ง"))]);
        // Without that heading it is all of the part.
        let text = text.replace("What is new", "New").replace("มีอะไรใหม่", "ใหม่");
        assert_eq!(english(&text)[0], Row::Plain(row("Intro.")));
        assert_eq!(english(&text).last().unwrap(), &Row::Point(row("Windows – x.exe")));
        assert_eq!(thai(&text).iter().map(Row::text).collect::<Vec<_>>(), ["บทนำ", "ใหม่", "หนึ่ง", "ไฟล์", "อื่น"]);
        // Without a part of its own, a language gets what there is.
        assert_eq!(thai("Only English."), [Row::Plain(row("Only English."))]);
        assert_eq!(english("มีแต่ไทย"), [Row::Plain(row("มีแต่ไทย"))]);
        assert_eq!(english("## ไทย\nมีแต่ไทย").last(), Some(&Row::Plain(row("มีแต่ไทย"))));
        assert_eq!(english(""), []);
    }
}
