//! A small pattern matcher shared by grep, sed and awk. The two rolling
//! rows find the longest match at each UTF-8 boundary without backtracking.
use super::*;
use core::iter::Peekable;
use core::str::Chars;

pub(super) const WORK: usize = 8 * 1024 * 1024;

enum Test {
    Any,
    Literal(char),
    Class(bool, Vec<(char, char)>),
}
impl Test {
    fn matches(&self, c: char) -> bool {
        match self {
            Self::Any => true,
            Self::Literal(x) => *x == c,
            Self::Class(invert, ranges) => {
                *invert != ranges.iter().any(|&(lo, hi)| lo <= c && c <= hi)
            }
        }
    }
}
#[derive(Clone, Copy)]
enum Count {
    Once,
    Maybe,
    Some,
    Many,
}
#[derive(Default)]
struct Branch {
    at_start: bool,
    at_end: bool,
    items: Vec<(Test, Count)>,
}
pub(super) struct Pattern {
    branches: Vec<Branch>,
    ignore_case: bool,
    cost: usize,
}

fn class(it: &mut Peekable<Chars<'_>>) -> Result<Test> {
    let invert = it.peek() == Some(&'^');
    if invert {
        it.next();
    }
    let mut ranges = vec![];
    while let Some(c) = it.next() {
        if c == ']' && !ranges.is_empty() {
            return Ok(Test::Class(invert, ranges));
        }
        if it.peek() == Some(&'-') {
            it.next();
            let end = it.next().ok_or("unfinished range")?;
            if end == ']' {
                ranges.push((c, c));
                ranges.push(('-', '-'));
                return Ok(Test::Class(invert, ranges));
            }
            if end < c {
                return Err("reversed range".into());
            }
            ranges.push((c, end));
        } else {
            ranges.push((c, c));
        }
    }
    Err("unclosed character class".into())
}

impl Pattern {
    pub fn new(pattern: &str, fixed: bool, ignore_case: bool, extended: bool) -> Result<Self> {
        if pattern.len() > 1024 {
            return Err("pattern exceeds 1024 bytes".into());
        }
        let mut branches = vec![];
        let mut b = Branch::default();
        let pattern = if ignore_case {
            pattern.to_ascii_lowercase()
        } else {
            pattern.to_string()
        };
        let mut chars = pattern.chars().peekable();
        while let Some(c) = chars.next() {
            if fixed {
                b.items.push((Test::Literal(c), Count::Once));
                continue;
            }
            let test = match c {
                '^' if b.items.is_empty() => {
                    b.at_start = true;
                    continue;
                }
                '$' if chars.peek().is_none() || extended && chars.peek() == Some(&'|') => {
                    b.at_end = true;
                    continue;
                }
                '|' if extended => {
                    branches.push(b);
                    b = Branch::default();
                    continue;
                }
                '(' | ')' | '{' | '}' if extended => {
                    return Err("pattern groups and counted repetition are unsupported".into())
                }
                '*' => return Err("unexpected repetition".into()),
                '[' => class(&mut chars)?,
                '.' => Test::Any,
                '\\' => Test::Literal(match chars.next().ok_or("trailing backslash")? {
                    't' => '\t',
                    'n' => '\n',
                    'r' => '\r',
                    c => c,
                }),
                _ => Test::Literal(c),
            };
            let count = match chars.peek() {
                Some('*') => Count::Many,
                Some('+') if extended => Count::Some,
                Some('?') if extended => Count::Maybe,
                _ => Count::Once,
            };
            if !matches!(count, Count::Once) {
                chars.next();
            }
            b.items.push((test, count));
        }
        branches.push(b);
        Ok(Self {
            branches,
            ignore_case,
            cost: pattern.len() + 1,
        })
    }

    // An endpoint is stored as one plus its byte offset. Zero means no match.
    pub fn matches(
        &self,
        line: &str,
        word: bool,
        whole: bool,
        all: bool,
        budget: &mut usize,
    ) -> Result<Vec<(usize, usize)>> {
        *budget = budget
            .checked_sub((line.len() + 1) * self.cost)
            .ok_or("pattern work limit reached")?;
        let n = line.len();
        let mut best = vec![0usize; n + 1];
        let mut next = vec![0usize; n + 1];
        let mut row = vec![0usize; n + 1];
        let is_word = |c: char| c == '_' || c.is_alphanumeric();
        for b in &self.branches {
            next.fill(0);
            next[n] = n + 1;
            if !(b.at_end || whole) {
                for (i, c) in line.char_indices() {
                    if !word || !is_word(c) {
                        next[i] = i + 1;
                    }
                }
            }
            for (test, count) in b.items.iter().rev() {
                row[n] = if matches!(count, Count::Maybe | Count::Many) {
                    next[n]
                } else {
                    0
                };
                for (i, c) in line.char_indices().rev() {
                    let j = i + c.len_utf8();
                    let hit = test.matches(if self.ignore_case {
                        c.to_ascii_lowercase()
                    } else {
                        c
                    });
                    let once = if hit { next[j] } else { 0 };
                    let more = if hit { row[j] } else { 0 };
                    row[i] = match count {
                        Count::Once => once,
                        Count::Maybe => once.max(next[i]),
                        Count::Many => more.max(next[i]),
                        Count::Some => more.max(once),
                    };
                }
                core::mem::swap(&mut next, &mut row);
            }
            for i in 0..=if b.at_start || whole { 0 } else { n } {
                best[i] = best[i].max(next[i]);
            }
        }
        let mut hits = Vec::new();
        let mut start = 0;
        let mut prior_word = false;
        for (i, c) in line.char_indices().chain(core::iter::once((n, '\0'))) {
            if i >= start && best[i] > 0 && !(word && prior_word) {
                let j = best[i] - 1;
                // Avoid matching another empty string directly at a nonempty
                // match's end, as in sed's s/.*/.../g.
                if i != j || hits.last().is_none_or(|&(_, end)| end != i) {
                    hits.push((i, j));
                    if !all {
                        break;
                    }
                    start = j;
                }
            }
            prior_word = is_word(c);
        }
        Ok(hits)
    }
    pub fn accepts(&self, line: &str, budget: &mut usize) -> Result<bool> {
        Ok(!self.matches(line, false, false, false, budget)?.is_empty())
    }
}
