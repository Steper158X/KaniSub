// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! What series a file belongs to, by its name: `[Group] Frieren - 03v2 [1080p]`
//! and `Frieren - 04` are both of `Frieren`. The glossary is named after it,
//! and by it the next episode finds the same one.

use super::{file, find};

/// The series in the name of a file or folder; empty when there is nothing but
/// numbers in it.
pub fn series(name: &str) -> String {
    let name = without_ending(name);
    let bare = without_brackets(name);
    let spaced = if bare.contains(' ') { bare } else { bare.replace(['.', '_'], " ") };
    let spaced = spaced.replace('_', " ");
    let words: Vec<&str> = spaced.split_whitespace().collect();
    // The name ends where the episode is told. Its number is no part of it,
    // and neither is what follows: the title of the episode, the quality.
    let end = (0..words.len()).find(|at| is_episode(&words, *at)).unwrap_or(words.len());
    let is_sign = |word: &&str| !word.chars().any(char::is_alphanumeric);
    let kept: Vec<&str> = words[..end].to_vec();
    let last = kept.iter().rposition(|word| !is_sign(word)).map_or(0, |at| at + 1);
    let first = kept.iter().position(|word| !is_sign(word)).unwrap_or(0);
    let series = kept.get(first..last).map(|kept| kept.join(" ")).unwrap_or_default();
    let series = series.trim_end_matches(['-', ',', '~']).trim().to_owned();
    if series.chars().any(char::is_alphabetic) { series } else { String::new() }
}

/// Without `.ass`, `.th.ass`, and the endings of our own files.
fn without_ending(name: &str) -> &str {
    let name = name.strip_suffix(file::ENDING).unwrap_or(name);
    let endings = [".ass", ".ssa", ".srt", ".txt", ".vtt", ".mkv", ".mp4"];
    let lower = name.to_ascii_lowercase();
    let Some(ending) = endings.iter().find(|ending| lower.ends_with(**ending)) else { return name };
    let name = &name[..name.len() - ending.len()];
    // The language, as players want it.
    match name.rsplit_once('.') {
        Some((rest, last)) if matches!(last.len(), 2 | 3) && last.bytes().all(|b| b.is_ascii_lowercase()) => rest,
        _ => name,
    }
}

/// Where in the name of a file the part begins that tells it from its
/// neighbours: at the number of the episode, or else at the last word. 0 when
/// the name is all one.
pub fn telling(name: &str) -> usize {
    let stem = without_ending(name);
    let is_spaced = stem.contains(' ');
    let is_bracket = |c: char| matches!(c, '[' | ']' | '(' | ')' | '【' | '】' | '（' | '）' | '「' | '」');
    let is_between = |c: char| is_bracket(c) || c == '_' || if is_spaced { c == ' ' } else { c == '.' };
    let word_at = |word: &&str| word.as_ptr() as usize - stem.as_ptr() as usize;
    let words: Vec<&str> = stem.split(is_between).filter(|word| !word.is_empty()).collect();
    let is_opening = |c: char| matches!(c, '[' | '(' | '【' | '（' | '「');
    let is_inside = |at: usize| {
        let before = &stem[..at];
        before.rfind(is_bracket).is_some_and(|last| before[last..].starts_with(is_opening))
    };
    let (inside, free): (Vec<&str>, Vec<&str>) = words.iter().copied().partition(|word| is_inside(word_at(word)));
    if let Some(at) = (0..free.len()).find(|at| is_episode(&free, *at)) {
        return word_at(&free[at]);
    }
    // `Name-03`, `[Name][03]`: one that is not the size of the picture or a year.
    let number_in = |word: &&str| {
        let part = word
            .rsplit(|c: char| !c.is_alphanumeric())
            .find(|part| part.len() <= 3 && !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))?;
        Some(word_at(&part))
    };
    let number = free.iter().rev().chain(inside.iter().rev()).find_map(number_in).filter(|at| *at > 0);
    number.or_else(|| free.last().or(words.last()).map(word_at)).unwrap_or(0)
}

fn without_brackets(name: &str) -> String {
    let mut kept = String::new();
    let mut depth = 0_usize;
    for c in name.chars() {
        match c {
            '[' | '(' | '【' | '（' | '「' => {
                depth += 1;
                kept.push(' ');
            }
            ']' | ')' | '】' | '）' | '」' => depth = depth.saturating_sub(1),
            _ if depth == 0 => kept.push(c),
            _ => {}
        }
    }
    // One that never ends, or nothing beside them.
    if depth > 0 || kept.trim().is_empty() { name.replace(['[', ']', '(', ')'], " ") } else { kept }
}

/// Whether what begins at a word tells which episode it is.
fn is_episode(words: &[&str], at: usize) -> bool {
    let word = words[at].to_lowercase();
    let after = words.get(at + 1).map(|word| word.to_lowercase()).unwrap_or_default();
    let number = |text: &str| {
        // `03v2`, `12.5`, `01-02`, `03END`
        let text = text.trim_end_matches("end").trim_matches(|c: char| matches!(c, '-' | '~' | '#'));
        let (text, version) = text.split_once('v').unwrap_or((text, "1"));
        !text.is_empty()
            && text.len() <= 9
            && text.chars().next().is_some_and(|c| c.is_ascii_digit())
            && text.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '~'))
            && version.chars().all(|c| c.is_ascii_digit())
    };
    let is_last = at + 1 == words.len();
    for sign in ["episode", "ep.", "ep", "e", "ตอนที่", "ตอน", "#", "第"] {
        let Some(rest) = word.strip_prefix(sign) else { continue };
        let rest = rest.trim_end_matches(['話', '话', '集', '回']);
        if number(rest) || rest.is_empty() && sign != "e" && number(&after) {
            return true;
        }
    }
    // `S01E03`, `S2`, `1x03`
    if let Some(rest) = word.strip_prefix('s') {
        let (season, episode) = rest.split_once('e').unwrap_or((rest, "1"));
        if number(season) && number(episode) {
            return true;
        }
    }
    if word.split_once('x').is_some_and(|(season, episode)| season.len() <= 2 && number(season) && number(episode)) {
        return true;
    }
    // `- 03`, or a number at the end. `86` and `Mob Psycho 100 - 03` are names
    // with numbers of their own.
    at > 0 && number(&word) && (matches!(words[at - 1], "-" | "–" | "—" | "~") || is_last)
}

/// How much of a file's name the name of a glossary accounts for: none when it
/// is of another series.
pub fn fits(glossary: &str, name: &str) -> Option<usize> {
    let known = letters(&series_or_name(glossary));
    let own = letters(&series_or_name(name));
    let is_same = !known.is_empty() && (own == known || own.starts_with(&known) && known.chars().count() >= 3);
    is_same.then(|| known.chars().count())
}

fn series_or_name(name: &str) -> String {
    let series = series(name);
    if series.is_empty() { without_ending(name).to_owned() } else { series }
}

/// Only what is said: signs and spaces are put in many ways. A space stays as
/// one, so that `Re` is not the beginning of `Record`.
fn letters(name: &str) -> String {
    let folded: String = find::folded(name).into_iter().collect();
    let words: Vec<String> = folded
        .split(|c: char| !c.is_alphanumeric() && c != '\'' && !crate::glossary::find::is_mark(c))
        .filter(|word| !word.is_empty())
        .map(|word| word.replace('\'', ""))
        .collect();
    if words.is_empty() { String::new() } else { words.join(" ") + " " }
}

/// A name for the file of a glossary that every system takes.
pub fn file_name(series: &str) -> String {
    let is_bad = |c: char| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*');
    let kept: String = series.chars().map(|c| if is_bad(c) { ' ' } else { c }).collect();
    let kept = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    let kept: String = kept.chars().take(80).collect();
    let kept = kept.trim().trim_end_matches('.').trim_start_matches('.').trim();
    let own = if kept.is_empty() { "Series" } else { kept };
    format!("{own}{}", file::ENDING)
}
