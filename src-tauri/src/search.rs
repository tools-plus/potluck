//! Word search over titles, tags, notes and transcripts. The app's search
//! box and the assistants' `search_recordings` tool both use it.
//!
//! Every word of the query has to appear somewhere in a recording. Case is
//! ignored, a word also finds its other endings ("decide" finds "decided"
//! and "deciding"), and words in double quotes are looked for exactly as
//! typed, together.

use crate::store::{self, Meta};
use serde::Serialize;
use std::path::Path;

/// The endings a typed word is tried without, longest first.
const ENDINGS: [&str; 7] = ["ies", "ing", "es", "ed", "e", "s", "y"];
/// A word is never cut shorter than this.
const STEM: usize = 4;

/// The lowercase pieces of text a query looks for.
pub fn terms(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |t: String| {
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    };
    let mut rest = query;
    while let Some(open) = rest.find('"') {
        for w in rest[..open].split_whitespace() {
            add(stem(w));
        }
        let after = &rest[open + 1..];
        let close = after.find('"').unwrap_or(after.len());
        add(after[..close].split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase());
        rest = after.get(close + 1..).unwrap_or("");
    }
    for w in rest.split_whitespace() {
        add(stem(w));
    }
    out
}

fn stem(word: &str) -> String {
    let w = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    if !w.is_ascii() {
        return w;
    }
    for end in ENDINGS {
        if w.len() >= STEM + end.len() && w.ends_with(end) {
            return w[..w.len() - end.len()].to_string();
        }
    }
    w
}

/// A text in small letters, with where each of its bytes came from.
struct Folded {
    text: String,
    from: Vec<usize>,
}

fn fold(src: &str) -> Folded {
    let mut text = String::with_capacity(src.len());
    let mut from = Vec::with_capacity(src.len() + 1);
    for (at, c) in src.char_indices() {
        // Line ends and tabs count as spaces, so a phrase is found across them.
        let c = if c.is_whitespace() { ' ' } else { c };
        for l in c.to_lowercase() {
            let before = text.len();
            text.push(l);
            from.resize(from.len() + text.len() - before, at);
        }
    }
    from.push(src.len());
    Folded { text, from }
}

/// Where the terms occur in a text, in order and without overlaps. Each
/// place runs on to the end of the word it is in.
fn places(src: &str, folded: &Folded, terms: &[String]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for term in terms {
        for (i, _) in folded.text.match_indices(term.as_str()) {
            let start = folded.from[i];
            let mut end = folded.from[i + term.len()];
            end += src[end..].chars().take_while(|c| c.is_alphanumeric()).map(char::len_utf8).sum::<usize>();
            found.push((start, end));
        }
    }
    found.sort();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in found {
        match merged.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// A run of text, and whether it is what was searched for.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Piece {
    pub text: String,
    pub hit: bool,
}

fn pieces(src: &str, from: usize, to: usize, places: &[(usize, usize)]) -> Vec<Piece> {
    // Runs of spaces and line ends become one space; a space at the edge of
    // a run is kept, since it parts that run from its neighbour.
    fn tidy(text: &str, hit: bool) -> String {
        let mut out = String::new();
        // Markdown's own marks are noise in a line of plain text.
        for c in text.chars().filter(|c| hit || !matches!(c, '*' | '`' | '#' | '|')) {
            if !c.is_whitespace() {
                out.push(c);
            } else if !out.ends_with(' ') {
                out.push(' ');
            }
        }
        out
    }
    let mut out: Vec<Piece> = Vec::new();
    let mut push = |text: &str, hit: bool| {
        let text = tidy(text, hit);
        if !text.is_empty() {
            out.push(Piece { text, hit });
        }
    };
    let mut at = from;
    for &(start, end) in places.iter().filter(|p| p.0 >= from && p.1 <= to) {
        push(&src[at..start], false);
        push(&src[start..end], true);
        at = end;
    }
    push(&src[at..to], false);
    if let Some(first) = out.first_mut() {
        first.text = first.text.trim_start().to_string();
    }
    if let Some(last) = out.last_mut() {
        last.text = last.text.trim_end().to_string();
    }
    out.retain(|p| !p.text.is_empty());
    out
}

/// A few words around something found.
#[derive(Serialize, Clone, Debug)]
pub struct Excerpt {
    /// "notes" or "transcript".
    pub place: &'static str,
    /// Which of the things found in that text this starts at, from 0.
    pub n: usize,
    /// How many were found in that text.
    pub total: usize,
    /// The time beside the line, for a transcript.
    pub at: Option<String>,
    pub parts: Vec<Piece>,
}

impl Excerpt {
    pub fn text(&self) -> String {
        self.parts.iter().map(|p| p.text.as_str()).collect()
    }
}

/// One recording or note that holds every word searched for.
#[derive(Serialize, Clone)]
pub struct Hit {
    pub meta: Meta,
    pub title: Vec<Piece>,
    pub excerpts: Vec<Excerpt>,
    /// How many places were found in the notes and the transcript together.
    pub count: usize,
}

const BEFORE: usize = 60;
const AFTER: usize = 110;

fn excerpts(place: &'static str, src: &str, found: &[(usize, usize)], most: usize) -> Vec<Excerpt> {
    let mut out: Vec<Excerpt> = Vec::new();
    let mut covered = 0;
    for (n, &(start, end)) in found.iter().enumerate() {
        if start < covered || out.len() == most {
            continue;
        }
        let line = src[..start].rfind('\n').map_or(0, |i| i + 1);
        let line_end = src[end..].find('\n').map_or(src.len(), |i| end + i);
        let mut from = start.saturating_sub(BEFORE).max(line);
        while !src.is_char_boundary(from) {
            from += 1;
        }
        // Start at a whole word when the line is cut.
        if from > line {
            from += src[from..start].find(char::is_whitespace).map_or(0, |i| i + 1);
        }
        let mut to = (end + AFTER).min(line_end);
        while !src.is_char_boundary(to) {
            to -= 1;
        }
        if to < line_end {
            to = src[end..to].rfind(char::is_whitespace).map_or(to, |i| end + i);
        }
        // A transcript line opens with its time, which is shown apart.
        let mut at = None;
        let mut base = line;
        if place == "transcript" {
            if let Some(close) = src[line..line_end].find("] ").filter(|_| src[line..].starts_with("**[")) {
                at = Some(src[line + 3..line + close].to_string());
                base = (line + close + 2).min(start);
                from = from.max(base);
            }
        }
        let mut parts = pieces(src, from, to, found);
        // A list item or a quoted line is shown without its mark.
        if from == line {
            if let Some(first) = parts.first_mut().filter(|p| !p.hit) {
                let text = first.text.trim_start_matches(|c: char| matches!(c, '-' | '+' | '>' | ' '));
                let text = ["[ ] ", "[x] ", "[X] "].iter().find_map(|box_| text.strip_prefix(box_)).unwrap_or(text);
                first.text = text.to_string();
            }
            parts.retain(|p| !p.text.is_empty());
        }
        if from > base {
            parts.insert(0, Piece { text: "… ".into(), hit: false });
        }
        if to < line_end {
            parts.push(Piece { text: " …".into(), hit: false });
        }
        covered = to;
        out.push(Excerpt { place, n, total: found.len(), at, parts });
    }
    out
}

/// What a search found, newest first. `most` limits the recordings, and
/// `each` the excerpts shown from one text.
pub fn find(root: &Path, query: &str, most: usize, each: usize) -> (Vec<String>, Vec<Hit>) {
    let terms = terms(query);
    let mut hits = Vec::new();
    if terms.is_empty() {
        return (terms, hits);
    }
    for meta in store::list(root) {
        let texts = [format!("{}\n{}", meta.title, meta.tags.join("\n")), store::read_text(root, &meta.id, "notes.md"), store::read_text(root, &meta.id, "transcript.md")];
        let folded: Vec<Folded> = texts.iter().map(|t| fold(t)).collect();
        if !terms.iter().all(|t| folded.iter().any(|f| f.text.contains(t.as_str()))) {
            continue;
        }
        let found: Vec<Vec<(usize, usize)>> = texts.iter().zip(&folded).map(|(t, f)| places(t, f, &terms)).collect();
        let name = meta.title.len();
        let in_title: Vec<(usize, usize)> = found[0].iter().filter(|p| p.1 <= name).copied().collect();
        let mut shown = excerpts("notes", &texts[1], &found[1], each);
        shown.extend(excerpts("transcript", &texts[2], &found[2], each));
        hits.push(Hit { title: pieces(&meta.title, 0, name, &in_title), excerpts: shown, count: found[1].len() + found[2].len(), meta });
        if hits.len() == most {
            break;
        }
    }
    (terms, hits)
}
