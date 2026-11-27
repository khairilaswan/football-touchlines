//! Reading a run: averages with their error, paired A/B differences,
//! sweep curves with the point where gains stop, attribute impact rankings,
//! the realism gates and CSV exports.
//!
//! Variants in a grid play the same seeds, so A/B and impact differences
//! are paired match by match. That takes most of the luck out: a difference
//! is "probably real" when it is more than twice its standard error.

use serde::Serialize;

use super::metrics::{self, CATALOGUE};
use super::run::{GroupInfo, Row};

/// The average of a sample with its spread.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Stat {
    pub n: u32,
    pub mean: f64,
    /// Standard deviation of the sample.
    pub sd: f64,
    /// Standard error of the mean.
    pub se: f64,
    pub min: f64,
    pub max: f64,
}

impl Stat {
    /// The 95% interval of the mean.
    pub fn interval(&self) -> (f64, f64) {
        (self.mean - 1.96 * self.se, self.mean + 1.96 * self.se)
    }
}

/// Mean, spread and error of a sample (non-finite values are skipped).
pub fn stat(xs: &[f64]) -> Stat {
    let xs: Vec<f64> = xs.iter().copied().filter(|x| x.is_finite()).collect();
    let n = xs.len();
    if n == 0 {
        return Stat::default();
    }
    let mean = xs.iter().sum::<f64>() / n as f64;
    let var = if n > 1 { xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1) as f64 } else { 0.0 };
    let sd = var.sqrt();
    let min = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    Stat { n: n as u32, mean, sd, se: sd / (n as f64).sqrt(), min, max }
}

fn group_rows<'a>(rows: &'a [Row], group: u32) -> impl Iterator<Item = &'a Row> + 'a {
    rows.iter().filter(move |r| r.group == group)
}

/// A metric's values over a group, for one scope.
pub fn sample(rows: &[Row], group: u32, metric: usize, scope: &str) -> Vec<f64> {
    group_rows(rows, group).map(|r| metrics::scoped_value(&r.metrics, metric, scope)).collect()
}

/// Where a value sits against its real-football band.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Low,
    In,
    High,
}

pub fn verdict(v: f64, band: (f64, f64)) -> Verdict {
    if v < band.0 {
        Verdict::Low
    } else if v > band.1 {
        Verdict::High
    } else {
        Verdict::In
    }
}

/// One metric over a group.
#[derive(Debug, Clone, Serialize)]
pub struct MetricSummary {
    pub id: &'static str,
    pub home: Stat,
    pub away: Stat,
    /// The match value (sum, mean or ratio of the two sides).
    #[serde(rename = "match")]
    pub matched: Stat,
    pub band: Option<(f64, f64)>,
    pub verdict: Option<Verdict>,
}

/// Results and every metric over one group of a run.
#[derive(Debug, Clone, Serialize)]
pub struct GroupSummary {
    pub group: u32,
    pub label: String,
    pub matches: u32,
    /// Home wins, draws, away wins (after penalties, a shoot-out win counts).
    pub results: [u32; 3],
    pub penalties: u32,
    /// The most common scores, most common first.
    pub scores: Vec<([u8; 2], u32)>,
    pub metrics: Vec<MetricSummary>,
    pub marks: u32,
    /// Average real milliseconds per match.
    pub ms: f64,
}

/// Summaries for every group that has rows.
pub fn summarize(rows: &[Row], groups: &[GroupInfo]) -> Vec<GroupSummary> {
    groups.iter().filter(|g| rows.iter().any(|r| r.group == g.id)).map(|g| summary(rows, g)).collect()
}

pub fn summary(rows: &[Row], g: &GroupInfo) -> GroupSummary {
    let rs: Vec<&Row> = group_rows(rows, g.id).collect();
    let mut results = [0u32; 3];
    let mut penalties = 0;
    let mut scores: Vec<([u8; 2], u32)> = Vec::new();
    for r in &rs {
        let [h, a] = r.score;
        let k = match (h.cmp(&a), r.penalties) {
            (std::cmp::Ordering::Greater, _) => 0,
            (std::cmp::Ordering::Less, _) => 2,
            (std::cmp::Ordering::Equal, Some((ph, pa))) if ph > pa => 0,
            (std::cmp::Ordering::Equal, Some((ph, pa))) if pa > ph => 2,
            _ => 1,
        };
        results[k] += 1;
        if r.penalties.is_some() {
            penalties += 1;
        }
        match scores.iter_mut().find(|(s, _)| *s == r.score) {
            Some((_, n)) => *n += 1,
            None => scores.push((r.score, 1)),
        }
    }
    scores.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    scores.truncate(12);
    let metrics = CATALOGUE
        .iter()
        .enumerate()
        .map(|(i, d)| {
            let col = |scope: &str| stat(&rs.iter().map(|r| metrics::scoped_value(&r.metrics, i, scope)).collect::<Vec<_>>());
            let matched = col("match");
            MetricSummary {
                id: d.id,
                home: col("home"),
                away: col("away"),
                matched,
                band: d.band,
                verdict: d.band.filter(|_| matched.n > 0).map(|b| verdict(matched.mean, b)),
            }
        })
        .collect();
    let ms = if rs.is_empty() { 0.0 } else { rs.iter().map(|r| f64::from(r.ms)).sum::<f64>() / rs.len() as f64 };
    GroupSummary {
        group: g.id,
        label: g.label.clone(),
        matches: rs.len() as u32,
        results,
        penalties,
        scores,
        metrics,
        marks: rs.iter().map(|r| r.marks).sum(),
        ms,
    }
}

/// The paired difference b minus a for one metric.
#[derive(Debug, Clone, Serialize)]
pub struct Difference {
    pub id: &'static str,
    pub scope: String,
    pub a: Stat,
    pub b: Stat,
    /// Match by match differences (b - a) on the same seeds.
    pub diff: Stat,
    /// The difference is more than twice its standard error.
    pub real: bool,
    /// Matches that pair up (same seed index in both groups).
    pub pairs: u32,
}

/// Pairs rows of two groups by seed index.
fn pairs<'a>(rows: &'a [Row], a: u32, b: u32) -> Vec<(&'a Row, &'a Row)> {
    let mut left: Vec<&Row> = group_rows(rows, a).collect();
    left.sort_by_key(|r| r.index);
    let mut right: Vec<&Row> = group_rows(rows, b).collect();
    right.sort_by_key(|r| r.index);
    let mut out = Vec::new();
    let mut j = 0;
    for l in left {
        while j < right.len() && right[j].index < l.index {
            j += 1;
        }
        if j < right.len() && right[j].index == l.index {
            out.push((l, right[j]));
        }
    }
    out
}

/// A/B: the paired difference for one metric. Without pairs (a series
/// with a mid-run change) it falls back to independent samples.
pub fn difference(rows: &[Row], a: u32, b: u32, metric: usize, scope: &str) -> Difference {
    let ps = pairs(rows, a, b);
    let sa = stat(&sample(rows, a, metric, scope));
    let sb = stat(&sample(rows, b, metric, scope));
    let diff = if ps.len() >= 2 {
        stat(&ps.iter().map(|(x, y)| metrics::scoped_value(&y.metrics, metric, scope) - metrics::scoped_value(&x.metrics, metric, scope)).collect::<Vec<_>>())
    } else {
        let se = (sa.se.powi(2) + sb.se.powi(2)).sqrt();
        Stat { n: sa.n.min(sb.n), mean: sb.mean - sa.mean, sd: 0.0, se, min: 0.0, max: 0.0 }
    };
    let real = diff.n >= 2 && diff.mean.abs() > 2.0 * diff.se && diff.se.is_finite();
    Difference { id: CATALOGUE[metric].id, scope: scope.to_string(), a: sa, b: sb, diff, real, pairs: ps.len() as u32 }
}

/// A/B on every metric, biggest real differences first.
pub fn compare_all(rows: &[Row], a: u32, b: u32, scope: &str) -> Vec<Difference> {
    let mut out: Vec<Difference> = (0..CATALOGUE.len()).map(|i| difference(rows, a, b, i, scope)).collect();
    out.sort_by(|x, y| {
        let zx = if x.diff.se > 0.0 { x.diff.mean.abs() / x.diff.se } else { 0.0 };
        let zy = if y.diff.se > 0.0 { y.diff.mean.abs() / y.diff.se } else { 0.0 };
        y.real.cmp(&x.real).then(zy.partial_cmp(&zx).unwrap_or(std::cmp::Ordering::Equal))
    });
    out
}

/// One point of a sweep curve.
#[derive(Debug, Clone, Serialize)]
pub struct Point {
    pub group: u32,
    pub label: String,
    pub x: f64,
    pub stat: Stat,
}

/// A sweep: the metric against the swept value.
#[derive(Debug, Clone, Serialize)]
pub struct Curve {
    pub id: &'static str,
    pub scope: String,
    pub points: Vec<Point>,
    /// Where raising the value stops paying: the first point after which
    /// the metric moves less than its error over the rest of the sweep.
    pub ceiling: Option<f64>,
    /// The swept value that gave the best mean (highest).
    pub best: Option<f64>,
    /// The curve is rising, falling or flat overall.
    pub trend: &'static str,
}

pub fn curve(rows: &[Row], groups: &[GroupInfo], metric: usize, scope: &str) -> Curve {
    let mut points: Vec<Point> = groups
        .iter()
        .filter_map(|g| {
            let x = g.x?;
            let s = stat(&sample(rows, g.id, metric, scope));
            (s.n > 0).then(|| Point { group: g.id, label: g.label.clone(), x, stat: s })
        })
        .collect();
    points.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
    let best = points.iter().max_by(|a, b| a.stat.mean.partial_cmp(&b.stat.mean).unwrap_or(std::cmp::Ordering::Equal)).map(|p| p.x);
    let trend = match (points.first(), points.last()) {
        (Some(f), Some(l)) if points.len() >= 2 => {
            let se = (f.stat.se.powi(2) + l.stat.se.powi(2)).sqrt();
            let d = l.stat.mean - f.stat.mean;
            if d.abs() <= 2.0 * se {
                "flat"
            } else if d > 0.0 {
                "rising"
            } else {
                "falling"
            }
        }
        _ => "flat",
    };
    Curve { id: CATALOGUE[metric].id, scope: scope.to_string(), ceiling: ceiling(&points), best, trend, points }
}

/// The first x after which the metric no longer moves by more than twice
/// the error (and at most a tenth of the curve's total movement).
pub fn ceiling(points: &[Point]) -> Option<f64> {
    if points.len() < 3 {
        return None;
    }
    let lo = points.iter().map(|p| p.stat.mean).fold(f64::INFINITY, f64::min);
    let hi = points.iter().map(|p| p.stat.mean).fold(f64::NEG_INFINITY, f64::max);
    let range = hi - lo;
    if range <= 0.0 {
        return None;
    }
    for i in 0..points.len() - 1 {
        let here = &points[i];
        let rest = &points[i + 1..];
        let moved = rest.iter().map(|p| (p.stat.mean - here.stat.mean).abs()).fold(0.0, f64::max);
        let err = rest.iter().map(|p| (p.stat.se.powi(2) + here.stat.se.powi(2)).sqrt()).fold(0.0, f64::max);
        if moved <= (2.0 * err).max(0.1 * range) {
            // Only a ceiling if the curve had climbed to get here.
            return (i > 0 && (here.stat.mean - points[0].stat.mean).abs() > 0.1 * range).then_some(here.x);
        }
    }
    None
}

/// One row of an attribute impact report.
#[derive(Debug, Clone, Serialize)]
pub struct Impact {
    pub group: u32,
    pub label: String,
    pub diff: Stat,
    pub real: bool,
    /// The difference as a share of the baseline mean.
    pub relative: f64,
}

/// Ranks each group's paired effect on a metric against the baseline group,
/// biggest effect first.
pub fn impact(rows: &[Row], baseline: u32, groups: &[GroupInfo], metric: usize, scope: &str) -> Vec<Impact> {
    let base = stat(&sample(rows, baseline, metric, scope));
    let mut out: Vec<Impact> = groups
        .iter()
        .filter(|g| g.id != baseline)
        .map(|g| {
            let d = difference(rows, baseline, g.id, metric, scope);
            let relative = if base.mean.abs() > 1e-9 { d.diff.mean / base.mean } else { 0.0 };
            Impact { group: g.id, label: g.label.clone(), diff: d.diff, real: d.real, relative }
        })
        .collect();
    out.sort_by(|a, b| b.diff.mean.abs().partial_cmp(&a.diff.mean.abs()).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// One realism gate: a banded metric against real football.
#[derive(Debug, Clone, Serialize)]
pub struct Gate {
    pub id: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub band: (f64, f64),
    pub stat: Stat,
    pub verdict: Verdict,
    /// The band is out of reach of the interval too (not just luck).
    pub clear_miss: bool,
}

/// Every banded metric of a group against its band.
pub fn gates(rows: &[Row], group: u32) -> Vec<Gate> {
    CATALOGUE
        .iter()
        .enumerate()
        .filter_map(|(i, d)| {
            let band = d.band?;
            let s = stat(&sample(rows, group, i, "match"));
            if s.n == 0 {
                return None;
            }
            let v = verdict(s.mean, band);
            let (lo, hi) = s.interval();
            let clear_miss = hi < band.0 || lo > band.1;
            Some(Gate { id: d.id, label: d.label, unit: d.unit, band, stat: s, verdict: v, clear_miss })
        })
        .collect()
}

/// How many gates a group passes, of how many.
pub fn gate_score(gates: &[Gate]) -> (usize, usize) {
    (gates.iter().filter(|g| g.verdict == Verdict::In).count(), gates.len())
}

/// A distribution of one metric: counts in equal bins.
#[derive(Debug, Clone, Serialize)]
pub struct Histogram {
    pub lo: f64,
    pub width: f64,
    pub counts: Vec<u32>,
}

pub fn histogram(xs: &[f64], bins: usize) -> Histogram {
    let xs: Vec<f64> = xs.iter().copied().filter(|x| x.is_finite()).collect();
    let bins = bins.clamp(1, 200);
    if xs.is_empty() {
        return Histogram { lo: 0.0, width: 1.0, counts: vec![0; bins] };
    }
    let lo = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let width = if hi > lo { (hi - lo) / bins as f64 } else { 1.0 };
    let mut counts = vec![0u32; bins];
    for x in xs {
        let k = (((x - lo) / width) as usize).min(bins - 1);
        counts[k] += 1;
    }
    Histogram { lo, width, counts }
}

fn csv_cell(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Every row as CSV: one line per match. `sides` adds home and away
/// columns next to each match value.
pub fn csv(rows: &[Row], groups: &[GroupInfo], metrics: Option<&[usize]>, sides: bool) -> String {
    let all: Vec<usize> = (0..CATALOGUE.len()).collect();
    let cols = metrics.unwrap_or(&all);
    let mut out = String::from("n,group,variant,index,seed,home_goals,away_goals,penalties,marks,ms");
    for &i in cols {
        let id = CATALOGUE[i].id;
        out.push(',');
        out.push_str(id);
        if sides {
            out.push_str(&format!(",{id}_home,{id}_away"));
        }
    }
    out.push('\n');
    for r in rows {
        let label = groups.iter().find(|g| g.id == r.group).map(|g| g.label.as_str()).unwrap_or("");
        let pens = r.penalties.map(|(h, a)| format!("{h}-{a}")).unwrap_or_default();
        out.push_str(&format!("{},{},{},{},{},{},{},{},{},{}", r.n, r.group, csv_cell(label), r.index, r.seed, r.score[0], r.score[1], pens, r.marks, r.ms));
        for &i in cols {
            let dp = usize::from(CATALOGUE[i].dp) + 1;
            out.push_str(&format!(",{:.*}", dp, metrics::match_value(&r.metrics, i)));
            if sides {
                let v = r.metrics.get(i).copied().unwrap_or_default();
                out.push_str(&format!(",{:.*},{:.*}", dp, v[0], dp, v[1]));
            }
        }
        out.push('\n');
    }
    out
}

/// A run's summary as CSV: one line per group and metric.
pub fn summary_csv(summaries: &[GroupSummary]) -> String {
    let mut out = String::from("group,variant,metric,matches,match_mean,match_se,home_mean,away_mean,band_lo,band_hi,verdict\n");
    for s in summaries {
        for m in &s.metrics {
            let (lo, hi) = m.band.map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
            let v = match m.verdict {
                Some(Verdict::Low) => "low",
                Some(Verdict::In) => "in",
                Some(Verdict::High) => "high",
                None => "",
            };
            out.push_str(&format!(
                "{},{},{},{},{:.4},{:.4},{:.4},{:.4},{},{},{}\n",
                s.group,
                csv_cell(&s.label),
                m.id,
                s.matches,
                m.matched.mean,
                m.matched.se,
                m.home.mean,
                m.away.mean,
                lo,
                hi,
                v
            ));
        }
    }
    out
}
