// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause AND ISC
//
// Ported from Aegisub libaegisub/common/karaoke_matcher.cpp,
// libaegisub/common/kana_table.cpp and src/dialog_kara_timing_copy.cpp (commit b8896988).
//
// The matcher and the table of kana:
// Copyright (c) 2013, 2022, Thomas Goyne <plorkyeran@aegisub.org>
//
// Permission to use, copy, modify, and distribute this software for any
// purpose with or without fee is hereby granted, provided that the above
// copyright notice and this permission notice appear in all copies.
//
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
// WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
// ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
// WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
// ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
// OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
//
// Going through the lines:
// Copyright (c) 2005, Dan Donovan (Dansolo)
// Copyright (c) 2009, Niels Martin Hansen
// All rights reserved.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//
//   * Redistributions of source code must retain the above copyright notice,
//     this list of conditions and the following disclaimer.
//   * Redistributions in binary form must reproduce the above copyright notice,
//     this list of conditions and the following disclaimer in the documentation
//     and/or other materials provided with the distribution.
//   * Neither the name of the Aegisub Group nor the names of its contributors
//     may be used to endorse or promote products derived from this software
//     without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
// ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
// LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
// CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
// SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
// INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
// CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
// ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
// POSSIBILITY OF SUCH DAMAGE.
//
// Aegisub Project http://www.aegisub.org/

//! Copying the times of a romaji line to the line with its kanji: groups of
//! syllables of the one are linked to characters of the other.

use std::{ops::Range, sync::Arc, sync::LazyLock};

use icu_normalizer::DecomposingNormalizer;
use icu_segmenter::GraphemeClusterSegmenter;

use crate::{
    document::{Document, Span},
    karaoke::{Syllable, parse},
};

/// Kana, each with a way to write it in Latin letters.
const KANA: &str = "\
    ぁ a あ a ぃ i い i ぅ u う u ぇ e え e ぉ o お o か ka が ga き ki きゃ kya きゅ kyu きょ kyo ぎ gi
    ぎゃ gya ぎゅ gyu ぎょ gyo く ku ぐ gu け ke げ ge こ ko ご go さ sa ざ za し shi しゃ sha しゅ shu
    しょ sho じ ji じゃ ja じゅ ju じょ jo す su ず zu せ se ぜ ze そ so ぞ zo た ta だ da ち chi ちゃ cha
    ちゅ chu ちょ cho ぢ ji ぢゃ ja ぢゅ ju ぢょ jo っ c っ k っ p っ s っ t つ tsu づ zu て te で de と to
    ど do な na に ni にゃ nya にゅ nyu にょ nyo ぬ nu ね ne の no は ha は wa ば ba ぱ pa ひ hi ひゃ hya
    ひゅ hyu ひょ hyo び bi びゃ bya びゅ byu びょ byo ぴ pi ぴゃ pya ぴゅ pyu ぴょ pyo ふ fu ぶ bu ぷ pu へ he
    へ e べ be ぺ pe ほ ho ぼ bo ぽ po ま ma み mi みゃ mya みゅ myu みょ myo む mu め me も mo や ya ゆ yu
    よ yo ら ra り ri りゃ rya りゅ ryu りょ ryo る ru れ re ろ ro わ wa ゐ wi ゑ we を wo ん m ん n ァ a ア a
    ィ i イ i イェ ye ゥ u ウ u ウィ wi ウェ we ウォ wo ェ e エ e ォ o オ o カ ka ガ ga キ ki キャ kya キュ kyu
    キョ kyo ギ gi ギャ gya ギュ gyu ギョ gyo ク ku グ gu ケ ke ゲ ge コ ko ゴ go サ sa ザ za シ shi シェ she
    シャ sha シュ shu ショ sho ジ ji ジェ je ジャ ja ジュ ju ジョ jo ス su ズ zu セ se ゼ ze ソ so ゾ zo タ ta
    ダ da チ chi チェ che チャ cha チュ chu チョ cho ヂ ji ヂャ ja ヂュ ju ヂョ jo ッ c ッ k ッ p ッ s ッ t
    ツ tsu ツァ tsa ツィ tsi ツェ tse ツォ tso ヅ zu テ te ティ ti テゥ tu テュ tyu デ de ディ di デゥ du
    デゥ dyu ト to ド do ナ na ニ ni ニャ nya ニュ nyu ニョ nyo ヌ nu ネ ne ノ no ハ ha バ ba パ pa ヒ hi
    ヒャ hya ヒュ hyu ヒョ hyo ビ bi ビャ bya ビュ byu ビョ byo ピ pi ピャ pya ピュ pyu ピョ pyo フ fu ファ fa
    フィ fi フェ fe フォ fo フュ fyu ブ bu プ pu ヘ he ベ be ペ pe ホ ho ボ bo ポ po マ ma ミ mi ミャ mya
    ミュ myu ミョ myo ム mu メ me モ mo ヤ ya ユ yu ヨ yo ラ ra リ ri リャ rya リュ ryu リョ ryo ル ru レ re
    ロ ro ワ wa ヰ wi ヱ we ヲ wo ン m ン n ヴ vu ヴァ va ヴィ vi ヴェ ve ヴォ vo ヴャ vya ヴュ vyu ヴョ vyo
    ー a ー e ー i ー o ー u";

static PAIRS: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| {
    let words: Vec<&str> = KANA.split_whitespace().collect();
    words.as_chunks::<2>().0.iter().map(|pair| (pair[0], pair[1])).collect()
});

/// The kana that `romaji` may start with, by its longest syllable.
fn kana_of(romaji: &str) -> Vec<(&'static str, &'static str)> {
    let of = |length| {
        let start = romaji.get(..length)?;
        // へ is said e, but e is not written へ.
        let found: Vec<_> = PAIRS.iter().filter(|(k, r)| *r == start && (*k, *r) != ("へ", "e")).copied().collect();
        (!found.is_empty()).then_some(found)
    };
    (1..=3).rev().find_map(of).unwrap_or_default()
}

/// Where the characters of a text start, and its end.
fn characters(text: &str) -> Vec<usize> {
    let mut places: Vec<usize> = GraphemeClusterSegmenter::new().segment_str(text).collect();
    if text.is_empty() {
        places = vec![0];
    }
    places
}

fn is_blank(text: &str) -> bool {
    text.chars().all(char::is_whitespace)
}

/// The letters alone: no accents, no case, no width, one kind of kana.
fn bare(text: &str) -> String {
    let is_accent = |c: &char| matches!(c, '\u{300}'..='\u{36F}' | '\u{E47}'..='\u{E4E}' | '\u{3099}' | '\u{309A}');
    let plain = |c: char| match c {
        'ァ'..='ヶ' => char::from_u32(u32::from(c) - 0x60).unwrap_or(c),
        _ => c,
    };
    let large = |c: char| match c {
        'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'っ' | 'ゃ' | 'ゅ' | 'ょ' | 'ゎ' => {
            char::from_u32(u32::from(c) + 1).unwrap_or(c)
        }
        'ゕ' => 'か',
        'ゖ' => 'け',
        _ => c,
    };
    let parts = DecomposingNormalizer::new_nfkd().normalize_iter(text.chars());
    parts.filter(|c| !is_accent(c)).map(plain).map(large).flat_map(char::to_lowercase).collect()
}

/// The characters of a text, one after another.
struct Walk<'a> {
    text: &'a str,
    places: Vec<usize>,
    at: usize,
}

impl<'a> Walk<'a> {
    fn new(text: &'a str) -> Self {
        Walk { text, places: characters(text), at: 0 }
    }

    fn is_done(&self) -> bool {
        self.at + 1 >= self.places.len()
    }

    fn is_last(&self) -> bool {
        self.at + 2 == self.places.len()
    }

    fn rest(&self) -> &'a str {
        &self.text[self.places[self.at.min(self.places.len() - 1)]..]
    }

    fn now(&self) -> &'a str {
        if self.is_done() { "" } else { &self.text[self.places[self.at]..self.places[self.at + 1]] }
    }

    fn step(&mut self) {
        self.at += usize::from(!self.is_done());
    }

    fn skip_blanks(&mut self) -> usize {
        let from = self.at;
        while !self.is_done() && is_blank(self.now()) {
            self.step();
        }
        self.at - from
    }
}

/// How many syllables of `source` and characters of `text` seem to be the
/// same, from the start of both.
pub fn guess(source: &[&str], text: &str) -> (usize, usize) {
    /// The longest kanji are said in five kana.
    const KANA_IN_ONE: usize = 5;
    /// Characters looked at after one that is not known.
    const AHEAD: usize = 3;

    let Some(first) = source.first() else { return (0, 0) };
    let first = first.to_ascii_lowercase();
    let mut from = Walk::new(&first);
    let mut to = Walk::new(text);
    let mut length = 0;
    // Past the blanks of both; what there is to say when either is over.
    let blanks = |from: &mut Walk, to: &mut Walk, length: &mut usize| {
        from.skip_blanks();
        *length += to.skip_blanks();
        if to.is_done() { Some((source.len(), *length)) } else { from.is_done().then_some((1, *length)) }
    };
    if let Some(over) = blanks(&mut from, &mut to, &mut length) {
        return over;
    }
    loop {
        while bare(from.now()) == bare(to.now()) {
            from.step();
            to.step();
            length += 1;
            if let Some(over) = blanks(&mut from, &mut to, &mut length) {
                return over;
            }
        }
        let known = kana_of(from.rest()).into_iter().find(|(kana, _)| to.rest().starts_with(kana));
        let Some((kana, romaji)) = known else { break };
        (0..romaji.len()).for_each(|_| from.step());
        let count = kana.chars().count();
        (0..count).for_each(|_| to.step());
        length += count;
        if let Some(over) = blanks(&mut from, &mut to, &mut length) {
            return over;
        }
    }
    // The last character is for all that is left.
    if to.is_last() {
        return (source.len(), length + 1);
    }
    // A kanji, most likely. If one of the next characters is known, all
    // before it belong to the syllables before that one.
    for ahead in 1..=AHEAD {
        to.step();
        let now = to.now();
        if now.is_empty() {
            break;
        }
        if !matches!(now.as_bytes(), [0xE3, _, _]) {
            continue;
        }
        let two = to.rest().get(..6);
        let said: Vec<&str> =
            PAIRS.iter().filter(|(kana, _)| *kana == now || Some(*kana) == two).map(|p| p.1).collect();
        let syllables = source.iter().filter(|syllable| !is_blank(syllable)).enumerate();
        for (before, syllable) in syllables.take(ahead * KANA_IN_ONE).skip(1) {
            let lower = syllable.to_ascii_lowercase();
            if !syllable.starts_with(now) && !said.iter().any(|said| lower.starts_with(said)) {
                continue;
            }
            return match before {
                1 => (1, length + ahead),
                // Shared out evenly.
                _ => ((before as f64 / ahead as f64 + 0.5) as usize, length + 1),
            };
        }
    }
    (1, length.max(1))
}

/// A group: syllables of the source, and bytes of the destination's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub source: Range<usize>,
    pub text: Range<usize>,
}

/// Two lines, and what of them is linked.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Matcher {
    syllables: Vec<Syllable>,
    /// How many hundredths of a second each lasts.
    times: Vec<i32>,
    text: String,
    /// The tags of the destination but those of karaoke, by place.
    tags: Vec<(usize, String)>,
    /// How long the destination shows, in hundredths of a second.
    length: i32,
    places: Vec<usize>,
    groups: Vec<Group>,
    /// How far both are linked, and how much is chosen after that.
    source: Range<usize>,
    chosen: Range<usize>,
}

impl Matcher {
    pub fn new(source: (Span, &str), destination: (Span, &str)) -> Self {
        let hundredths = |span: Span| (span.end / 10 - span.start / 10).max(0);
        let syllables = parse(source.0, source.1);
        let whole = hundredths(source.0);
        let start = |at: usize| syllables.get(at).map_or(whole, |s| (s.start - source.0.start + 5) / 10).min(whole);
        let times = (0..syllables.len()).map(|at| start(at + 1) - start(at)).collect();
        let mut matcher = Matcher { times, length: hundredths(destination.0), ..Matcher::default() };
        for syllable in parse(destination.0, destination.1) {
            let at = matcher.text.len();
            matcher.tags.extend(syllable.tags.into_iter().map(|(place, tag)| (at + place, tag)));
            matcher.text += &syllable.text;
        }
        matcher.syllables = syllables;
        matcher.places = characters(&matcher.text);
        matcher.source = 0..matcher.syllables.len().min(1);
        matcher.chosen = 0..(matcher.places.len() - 1).min(1);
        matcher
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    pub fn syllables(&self) -> &[Syllable] {
        &self.syllables
    }

    /// The text of the destination without its tags.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// What is chosen to be linked next.
    pub fn current(&self) -> Group {
        let place = |at: usize| self.places.get(at).copied().unwrap_or(0);
        Group { source: self.source.clone(), text: place(self.chosen.start)..place(self.chosen.end) }
    }

    /// Chooses a syllable more or fewer of the source.
    pub fn resize_source(&mut self, is_more: bool) -> bool {
        let end = if is_more { self.source.end + 1 } else { self.source.end.wrapping_sub(1) };
        let may = end >= self.source.start && end <= self.syllables.len();
        if may {
            self.source.end = end;
        }
        may
    }

    /// Chooses a character more or fewer of the destination.
    pub fn resize_text(&mut self, is_more: bool) -> bool {
        let end = if is_more { self.chosen.end + 1 } else { self.chosen.end.wrapping_sub(1) };
        let may = end >= self.chosen.start && end < self.places.len();
        if may {
            self.chosen.end = end;
        }
        may
    }

    /// Chooses what seems to be the same.
    pub fn guess(&mut self) {
        if self.is_empty() {
            return;
        }
        let source: Vec<&str> = self.syllables[self.source.start..].iter().map(|s| &*s.text).collect();
        let (syllables, characters) = guess(&source, &self.text[self.places[self.chosen.start]..]);
        self.source.end = (self.source.start + syllables).min(self.syllables.len());
        self.chosen.end = (self.chosen.start + characters).min(self.places.len() - 1);
    }

    /// Links what is chosen, and chooses one more of each.
    pub fn link(&mut self) -> bool {
        if self.source.is_empty() && self.chosen.is_empty() {
            return false;
        }
        self.groups.push(self.current());
        self.source = self.source.end..(self.source.end + 1).min(self.syllables.len());
        self.chosen = self.chosen.end..(self.chosen.end + 1).min(self.places.len() - 1);
        true
    }

    /// Takes the last link apart, and chooses what it had.
    pub fn unlink(&mut self) -> bool {
        let Some(group) = self.groups.pop() else { return false };
        let place = |byte: usize| self.places.partition_point(|place| *place < byte);
        self.chosen = place(group.text.start)..place(group.text.end);
        self.source = group.source;
        true
    }

    /// Whether the source is linked to its end, and the destination too.
    pub fn is_linked(&self) -> (bool, bool) {
        let text = self.is_empty() || self.chosen.start + 1 == self.places.len();
        (self.source.start == self.syllables.len(), text)
    }

    /// The destination with the times of what is linked to it. What of it is
    /// not goes with the last group, and the times are as long as the line.
    pub fn output(&self) -> String {
        let mut out = String::new();
        let mut tags = self.tags.iter().peekable();
        let (mut done, mut at) = (0, 0);
        for (n, group) in self.groups.iter().enumerate() {
            let is_last = n + 1 == self.groups.len() && self.is_linked().0;
            let time: i32 = self.times[group.source.clone()].iter().sum();
            let end = if is_last { self.length } else { (done + time).min(self.length) };
            out += &format!("{{\\k{}}}", end - done);
            done = end;
            let until = if is_last { self.text.len() } else { group.text.end };
            while let Some((place, tag)) = tags.next_if(|(place, _)| *place < until || is_last) {
                out += &self.text[at..*place];
                out += tag;
                at = *place;
            }
            out += &self.text[at..until];
            at = until;
        }
        out
    }
}

/// A step to go back from: the rows before it, and what it accepted.
#[derive(Debug, Clone, PartialEq)]
struct Step {
    rows: (Option<usize>, Option<usize>),
    accepted: Option<(usize, Arc<str>)>,
}

/// Going through a script, from each line of one style to one of another.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Session {
    source_style: Arc<str>,
    text_style: Arc<str>,
    /// Whether to choose what seems to be the same.
    pub guesses: bool,
    source: Option<usize>,
    destination: Option<usize>,
    pub matcher: Matcher,
    steps: Vec<Step>,
}

impl Session {
    /// Goes to the first line of each style. What was accepted stays.
    pub fn start(&mut self, document: &Document, source: &str, destination: &str) {
        self.source_style = source.into();
        self.text_style = destination.into();
        self.go(document, (next(document, source, 0), next(document, destination, 0)), None);
    }

    fn go(&mut self, document: &Document, rows: (Option<usize>, Option<usize>), accepted: Option<(usize, Arc<str>)>) {
        self.steps.push(Step { rows: (self.source, self.destination), accepted });
        self.show(document, rows);
    }

    fn show(&mut self, document: &Document, rows: (Option<usize>, Option<usize>)) {
        let of = |row: usize| Some((document.span(row)?, &*document.line(row)?.text));
        (self.source, self.destination) = if let (Some(_), Some(_)) = rows { rows } else { (None, None) };
        let lines = self.source.and_then(of).zip(self.destination.and_then(of));
        self.matcher = lines.map(|(source, text)| Matcher::new(source, text)).unwrap_or_default();
        self.guess();
    }

    pub fn guess(&mut self) {
        if self.guesses {
            self.matcher.guess();
        }
    }

    /// The rows of the two lines, unless there are no more.
    pub fn rows(&self) -> Option<(usize, usize)> {
        self.source.zip(self.destination)
    }

    pub fn link(&mut self) -> bool {
        let is_linked = self.matcher.link();
        if is_linked {
            self.guess();
        }
        is_linked
    }

    pub fn skip_source(&mut self, document: &Document) {
        if let Some((source, destination)) = self.rows() {
            self.go(document, (next(document, &self.source_style, source + 1), Some(destination)), None);
        }
    }

    pub fn skip_text(&mut self, document: &Document) {
        if let Some((source, destination)) = self.rows() {
            self.go(document, (Some(source), next(document, &self.text_style, destination + 1)), None);
        }
    }

    /// Takes back the last step: a line accepted or skipped.
    pub fn back(&mut self, document: &Document) -> bool {
        // The first one only started it.
        if self.steps.len() < 2 {
            return false;
        }
        let step = self.steps.pop();
        self.show(document, step.map(|step| step.rows).unwrap_or_default());
        true
    }

    pub fn can_go_back(&self) -> bool {
        self.steps.len() > 1
    }

    /// Keeps the destination as it is linked and goes on to the next two
    /// lines; `false` while some of the source is not linked.
    pub fn accept(&mut self, document: &Document) -> bool {
        let Some((source, destination)) = self.rows().filter(|_| self.matcher.is_linked().0) else { return false };
        let rows = (next(document, &self.source_style, source + 1), next(document, &self.text_style, destination + 1));
        self.go(document, rows, Some((destination, self.matcher.output().into())));
        true
    }

    /// The lines that were accepted, with their new texts.
    pub fn accepted(&self) -> Vec<(usize, Arc<str>)> {
        self.steps.iter().filter_map(|step| step.accepted.clone()).collect()
    }
}

/// The first line of a style from a row on that has a text.
fn next(document: &Document, style: &str, from: usize) -> Option<usize> {
    let is_it = |row: &usize| document.line(*row).is_some_and(|line| &*line.style == style && !line.text.is_empty());
    (from..document.len()).find(is_it)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Line;

    /// The cases of Aegisub's own tests of its matcher, tests/tests/karaoke_matcher.cpp.
    #[test]
    fn guesses_are_those_of_aegisub() {
        assert_eq!(guess(&[], "").0, 0);
        assert_eq!(guess(&[], "a").0, 0);
        assert_eq!(guess(&[], "").1, 0);
        assert_eq!(guess(&["a", "b"], "").0, 2);
        let cases: &[(&[&str], &str, (usize, usize))] = &[
            (&["", "b"], "cc", (1, 0)),
            (&["a", "b"], "cc", (1, 1)),
            (&["abc", "de"], "abcde", (1, 3)),
            (&["abc", "de"], "ABCDE", (1, 3)),
            (&["ABC", "DE"], "abcde", (1, 3)),
            (&[" abc", "de"], "abcde", (1, 3)),
            (&["abc ", "de"], "abcde", (1, 3)),
            (&["abc ", "de"], " abcde", (1, 4)),
            (&["abc ", "de"], "abc de", (1, 4)),
            (&["abc ", "de"], "ab c de", (1, 5)),
            (&["∫∫", "de"], "∫∫a", (1, 2)),
            (&["rode"], "ろ", (1, 1)),
            (&["rode"], "ロ", (1, 1)),
            (&["romajide"], "ろまじ", (1, 3)),
            (&["kya", "e"], "きゃe", (1, 2)),
            (&["kya"], "きゃ", (1, 2)),
            (&["ro ma jide"], "ろまじ", (1, 3)),
            (&["r om aj ide"], "ろまじ", (1, 1)),
            (&["a", "b", "c"], "ろ", (3, 1)),
            (&["ab", "cd"], "ａｂc", (1, 2)),
            (&["ab", "ro"], "eeろ", (1, 2)),
            (&["ab", "", "ro"], "eeろ", (1, 2)),
            (&["ab", "", "", "", "", "", "ro"], "eeろ", (1, 2)),
            (&["abc", "", "ro"], "eeeろ", (1, 3)),
            (&["abcd", "", "ro"], "eeeeろ", (1, 1)),
            (&["a", "b", "ro"], "eeろ", (1, 1)),
            (&["a", "b", "c", "ro"], "eeろ", (2, 1)),
            (&["a", "b", "c", "d", "ro"], "eeろ", (2, 1)),
            (&["a", "b", "c", "d", "f", "ro"], "eeろ", (3, 1)),
            (&["a", "b", "c", "d", "f", "ro"], " eeろ", (3, 2)),
            (&["aa", "kya"], "eeきゃ", (1, 2)),
            (&["aa", "kyan"], "eeきゃ", (1, 2)),
            (&["Bo", "ku", "wa"], "僕は", (2, 1)),
            (&["Bo", "ku", "e"], "僕へ", (2, 1)),
            (&["shi", "tta", ""], "知った", (1, 1)),
            (&["tta", ""], "った", (2, 2)),
            (&["Oh... ", "Nan", "ka ", "ta", "ri", "nai"], "Oh…なんか足りない", (1, 3)),
        ];
        for (source, text, want) in cases {
            assert_eq!(guess(source, text), *want, "{source:?} {text}");
        }
    }

    fn span(start: i32, end: i32) -> Span {
        Span { start, end }
    }

    fn matcher(source: &str, text: &str) -> Matcher {
        Matcher::new((span(100, 1100), source), (span(100, 1100), text))
    }

    /// The same: the class lagi_karaoke_matcher.
    #[test]
    fn choosing_and_linking_go_as_in_aegisub() {
        let mut empty = Matcher::default();
        assert_eq!(empty.output(), "");
        assert!(!empty.resize_source(true) && !empty.resize_source(false));
        assert!(!empty.resize_text(true) && !empty.resize_text(false));
        assert!(!empty.link() && !empty.unlink());

        let source = "{\\k10}1{\\k20}2{\\k30}3{\\k40}4";
        let mut one = matcher(source, "abcd");
        let state = |one: &Matcher| (one.current().source, one.current().text);
        assert_eq!(state(&one), (0..1, 0..1));
        assert!(one.resize_source(false) && !one.resize_source(false));
        assert_eq!(state(&one), (0..0, 0..1));
        assert!((0..4).all(|_| one.resize_source(true)) && !one.resize_source(true));
        assert_eq!(state(&one), (0..4, 0..1));

        let mut one = matcher(source, "abcd");
        assert!(one.resize_text(false) && !one.resize_text(false));
        assert_eq!(state(&one), (0..1, 0..0));
        assert!((0..4).all(|_| one.resize_text(true)) && !one.resize_text(true));
        assert_eq!(state(&one), (0..1, 0..4));

        let mut one = matcher(source, "abcd");
        let steps =
            ["", "{\\k10}a", "{\\k10}a{\\k20}b", "{\\k10}a{\\k20}b{\\k30}c", "{\\k10}a{\\k20}b{\\k30}c{\\k40}d"];
        for step in &steps[1..] {
            assert!(one.link());
            assert_eq!(one.output(), *step);
        }
        assert!(!one.link());
        assert_eq!(one.is_linked(), (true, true));
        for step in steps[..4].iter().rev() {
            assert!(one.unlink());
            assert_eq!(one.output(), *step);
        }
        assert!(!one.unlink());
    }

    #[test]
    fn nothing_of_the_destination_is_lost() {
        let mut one = matcher("{\\k10}bo{\\k20}ku{\\k70}wa", "{\\fad(1,2)}{\\k5}僕{\\i1}は{note}!");
        one.guess();
        assert!(one.link());
        assert_eq!(one.output(), "{\\k30}{\\fad(1,2)}僕");
        assert!(one.link());
        assert_eq!(one.output(), "{\\k30}{\\fad(1,2)}僕{\\k70}{\\i1}は{note}!");
        // Other times than the source's.
        let mut short = Matcher::new((span(0, 1000), "{\\k50}a{\\k50}b"), (span(0, 700), "xy"));
        assert!(short.link() && short.link());
        assert_eq!(short.output(), "{\\k50}x{\\k20}y");
    }

    #[test]
    fn a_session_goes_through_two_styles() {
        let line = |style: &str, text: &str| Line { style: style.into(), text: text.into(), ..Line::default() };
        let document: Document = [
            line("Kanji", "僕は"),
            line("Romaji", "{\\k30}bo{\\k30}ku{\\k40}wa"),
            line("Romaji", ""),
            line("Kanji", "走る"),
            line("Romaji", "{\\k30}ha{\\k30}shi{\\k40}ru"),
        ]
        .into_iter()
        .map(|line| (span(0, 1000), line))
        .collect();
        let mut session = Session { guesses: true, ..Session::default() };
        session.start(&document, "Romaji", "Kanji");
        assert_eq!(session.rows(), Some((1, 0)));
        assert!(!session.accept(&document) && !session.back(&document));
        assert!(session.link() && session.link() && session.accept(&document));
        assert_eq!(session.rows(), Some((4, 3)));
        session.skip_text(&document);
        assert_eq!(session.rows(), None);
        assert!(!session.accept(&document));
        assert!(session.back(&document));
        while session.matcher.is_linked() != (true, true) {
            assert!(session.link());
        }
        assert!(session.accept(&document));
        let texts = |session: &Session| {
            session.accepted().iter().map(|(row, text)| format!("{row} {text}")).collect::<Vec<_>>()
        };
        assert_eq!(texts(&session), ["0 {\\k60}僕{\\k40}は", "3 {\\k60}走{\\k40}る"]);
        assert!(session.back(&document));
        assert_eq!((session.rows(), session.accepted().len()), (Some((4, 3)), 1));
    }
}
