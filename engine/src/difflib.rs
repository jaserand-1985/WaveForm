//! How alike two sequences are, as Python's `difflib.SequenceMatcher` tells it (without a junk filter).

use std::collections::HashMap;
use std::hash::Hash;
use std::ops::Range;

/// What turns one stretch of `a` into one of `b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Equal,
    Replace,
    Delete,
    Insert,
}

/// The stretches both have, as (start in `a`, start in `b`, length), in order; neighbours are joined. `popular`:
/// leave out elements that make up over 1 % of a `b` of 200 or more (`autojunk`, on by default in Python).
fn blocks<T: Eq + Hash>(a: &[T], b: &[T], popular: bool) -> Vec<(usize, usize, usize)> {
    let mut places: HashMap<&T, Vec<usize>> = HashMap::new();
    for (j, x) in b.iter().enumerate() {
        places.entry(x).or_default().push(j);
    }
    if popular && b.len() >= 200 {
        places.retain(|_, at| at.len() <= b.len() / 100 + 1);
    }
    let mut found = Vec::new();
    let mut open = vec![(0..a.len(), 0..b.len())];
    while let Some((ra, rb)) = open.pop() {
        let (i, j, n) = longest(a, b, &places, ra.clone(), rb.clone());
        if n > 0 {
            found.push((i, j, n));
            open.push((ra.start..i, rb.start..j));
            open.push((i + n..ra.end, j + n..rb.end));
        }
    }
    found.sort_unstable();
    let mut out: Vec<(usize, usize, usize)> = Vec::new();
    for (i, j, n) in found {
        match out.last_mut() {
            Some((i0, j0, n0)) if *i0 + *n0 == i && *j0 + *n0 == j => *n0 += n,
            _ => out.push((i, j, n)),
        }
    }
    out
}

/// The longest stretch both have in these ranges: the first in `a`, then in `b`, of several as long.
fn longest<T: Eq + Hash>(a: &[T], b: &[T], places: &HashMap<&T, Vec<usize>>, ra: Range<usize>, rb: Range<usize>) -> (usize, usize, usize) {
    let (mut i0, mut j0, mut n) = (ra.start, rb.start, 0);
    let mut lengths: HashMap<usize, usize> = HashMap::new();
    for i in ra.clone() {
        let mut next = HashMap::new();
        for &j in places.get(&a[i]).into_iter().flatten().filter(|j| rb.contains(j)) {
            let k = j.checked_sub(1).and_then(|j| lengths.get(&j)).copied().unwrap_or(0) + 1;
            next.insert(j, k);
            if k > n {
                (i0, j0, n) = (i + 1 - k, j + 1 - k, k);
            }
        }
        lengths = next;
    }
    // Popular elements do not start a match, but they extend one.
    while i0 > ra.start && j0 > rb.start && a[i0 - 1] == b[j0 - 1] {
        (i0, j0, n) = (i0 - 1, j0 - 1, n + 1);
    }
    while i0 + n < ra.end && j0 + n < rb.end && a[i0 + n] == b[j0 + n] {
        n += 1;
    }
    (i0, j0, n)
}

/// 0 (nothing in common) to 1 (the same).
pub fn ratio(a: &str, b: &str) -> f64 {
    let [a, b]: [Vec<char>; 2] = [a, b].map(|s| s.chars().collect());
    let same: usize = blocks(&a, &b, true).iter().map(|(_, _, n)| n).sum();
    if a.is_empty() && b.is_empty() { 1. } else { 2. * same as f64 / (a.len() + b.len()) as f64 }
}

/// The changes that turn `a` into `b`, in order, with the stretches they are about.
pub fn changes<T: Eq + Hash>(a: &[T], b: &[T]) -> Vec<(Change, Range<usize>, Range<usize>)> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (ai, bj, n) in blocks(a, b, false).into_iter().chain([(a.len(), b.len(), 0)]) {
        let change = match (i < ai, j < bj) {
            (true, true) => Some(Change::Replace),
            (true, false) => Some(Change::Delete),
            (false, true) => Some(Change::Insert),
            (false, false) => None,
        };
        out.extend(change.map(|c| (c, i..ai, j..bj)));
        (i, j) = (ai + n, bj + n);
        if n > 0 {
            out.push((Change::Equal, ai..i, bj..j));
        }
    }
    out
}
