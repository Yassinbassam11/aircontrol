//! Word decoding: match a swipe path, or a few taps, against a word list.
use crate::layout::{fold, Lang, Layer, Layout};
use ac_core::P2;

const N: usize = 40;

struct Word {
    text: String,
    ln_freq: f32,
    /// Key centres, without consecutive repeats: what a finger actually traces.
    path: Vec<P2>,
    /// Key centres including repeats, for tapping.
    taps: Vec<P2>,
    shape: [P2; N],
    len: f32,
}

pub struct Lexicon {
    words: Vec<Word>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub word: String,
    pub cost: f32,
}

pub fn path_len(p: &[P2]) -> f32 {
    p.windows(2).map(|w| w[0].dist(w[1])).sum()
}

/// N points evenly spaced along the path.
fn resample(p: &[P2]) -> [P2; N] {
    let mut out = [p[0]; N];
    let total = path_len(p);
    if total < 1e-4 {
        return out;
    }
    let (mut seg, mut done) = (0, 0.0);
    for (i, o) in out.iter_mut().enumerate() {
        let want = total * i as f32 / (N - 1) as f32;
        while seg + 2 < p.len() && done + p[seg].dist(p[seg + 1]) < want {
            done += p[seg].dist(p[seg + 1]);
            seg += 1;
        }
        let l = p[seg].dist(p[seg + 1]).max(1e-6);
        *o = p[seg].lerp(p[seg + 1], ((want - done) / l).clamp(0.0, 1.0));
    }
    out
}

/// Dynamic time warping with a narrow band; squared distance per step.
/// Forgives uneven speed and cut corners better than point-by-point matching.
#[allow(clippy::needless_range_loop)] // i also sets the band
fn dtw(a: &[P2; N], b: &[P2; N], limit: f32) -> f32 {
    const BAND: usize = 7;
    let mut prev = [f32::MAX; N];
    let mut cur = [f32::MAX; N];
    for i in 0..N {
        let (lo, hi) = (i.saturating_sub(BAND), (i + BAND).min(N - 1));
        let mut best = f32::MAX;
        cur.fill(f32::MAX);
        for j in lo..=hi {
            let d = a[i] - b[j];
            let c = d.x * d.x + d.y * d.y;
            let from = if i == 0 && j == 0 {
                0.0
            } else {
                let up = prev[j] + 0.02;
                let left = if j > 0 { cur[j - 1] + 0.02 } else { f32::MAX };
                let diag = if j > 0 { prev[j - 1] } else { f32::MAX };
                up.min(left).min(diag)
            };
            cur[j] = from + c;
            best = best.min(cur[j]);
        }
        if best > limit {
            return f32::MAX;
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[N - 1]
}

/// Mean squared distance from each letter to the traced path, visiting the
/// path in order. Catches words that fit roughly but skip a corner the user made.
fn key_miss(keys: &[P2], path: &[P2; N]) -> f32 {
    // best[i]: cheapest way to place the letters so far with the last one at or before i.
    let mut best = [0.0f32; N];
    for k in keys {
        let mut run = f32::MAX;
        for (i, b) in best.iter_mut().enumerate() {
            let d = path[i] - *k;
            run = run.min(*b + d.x * d.x + d.y * d.y);
            *b = run;
        }
    }
    best[N - 1] / keys.len() as f32
}

impl Lexicon {
    /// `data` has one "word count" pair per line.
    pub fn parse(data: &str, lang: Lang) -> Self {
        let layout = Layout::new(lang, Layer::Letters);
        let mut words = Vec::new();
        for line in data.lines() {
            let Some((w, n)) = line.split_once(' ') else { continue };
            let Ok(n) = n.trim().parse::<f32>() else { continue };
            let taps: Option<Vec<P2>> = w.chars().filter_map(fold).map(|c| layout.char_pos(c)).collect();
            let Some(taps) = taps else { continue };
            if taps.is_empty() {
                continue;
            }
            let mut path = taps.clone();
            path.dedup();
            words.push(Word { text: w.into(), ln_freq: n.max(1.0).ln(), shape: resample(&path), len: path_len(&path), path, taps });
        }
        Self { words }
    }
    pub fn len(&self) -> usize {
        self.words.len()
    }
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = (&str, f32)> {
        self.words.iter().map(|w| (w.text.as_str(), w.ln_freq))
    }
    pub fn key_path(&self, word: &str) -> Option<&[P2]> {
        self.words.iter().find(|w| w.text == word).map(|w| w.path.as_slice())
    }

    /// Best words for a swipe path in key units, best first.
    pub fn swipe(&self, path: &[P2], n: usize) -> Vec<Match> {
        if path.len() < 2 {
            return vec![];
        }
        let (a, b, len) = (path[0], path[path.len() - 1], path_len(path));
        let s = resample(path);
        let want = n;
        let n = n * 2; // room to drop spellings that share one path
        let mut found: Vec<(f32, usize)> = Vec::new();
        let mut worst = f32::MAX;
        for (i, w) in self.words.iter().enumerate() {
            if w.path.len() < 2 || w.path[0].dist(a) > 1.7 || w.path[w.path.len() - 1].dist(b) > 1.7 {
                continue;
            }
            // Cut corners shorten a path, hand tremor lengthens it.
            if len < w.len * 0.55 - 0.8 || len > w.len * 1.6 + 1.6 {
                continue;
            }
            let prior = -0.55 * w.ln_freq;
            // Everything below is a cost, so the prior alone can rule a word out.
            let limit = if worst == f32::MAX { 90.0 } else { ((worst - prior) / SHAPE).max(0.0) };
            let d = dtw(&s, &w.shape, limit);
            if d == f32::MAX {
                continue;
            }
            let cost = SHAPE * d + 5.0 * key_miss(&w.path, &s) + 1.2 * (len - w.len).abs() / (w.len + 1.0) + prior;
            if found.len() < n || cost < worst {
                found.push((cost, i));
                found.sort_by(|x, y| x.0.total_cmp(&y.0));
                found.truncate(n);
                if found.len() == n {
                    worst = found[n - 1].0;
                }
            }
        }
        let mut out: Vec<(f32, usize)> = Vec::new();
        for (cost, i) in found {
            let same = out.iter().filter(|o| self.words[o.1].path == self.words[i].path).count();
            if same < 2 && out.len() < want {
                out.push((cost, i));
            }
        }
        out.into_iter().map(|(cost, i)| Match { word: self.words[i].text.clone(), cost }).collect()
    }

    /// Completions and corrections for taps at `taps`, best first.
    pub fn complete(&self, taps: &[P2], n: usize) -> Vec<Match> {
        if taps.is_empty() {
            return vec![];
        }
        let mut found: Vec<(f32, usize)> = Vec::new();
        for (i, w) in self.words.iter().enumerate() {
            if w.taps.len() < taps.len() {
                continue;
            }
            let miss: f32 = taps.iter().zip(&w.taps).map(|(a, b)| (a.dist(*b) - 0.5).max(0.0).powi(2)).sum();
            if miss > 1.2 {
                continue;
            }
            let more = (w.taps.len() - taps.len()) as f32;
            found.push((7.0 * miss - w.ln_freq + 0.25 * more, i));
        }
        found.sort_by(|x, y| x.0.total_cmp(&y.0));
        found.truncate(n);
        found.into_iter().map(|(cost, i)| Match { word: self.words[i].text.clone(), cost }).collect()
    }
}

const SHAPE: f32 = 0.45;
