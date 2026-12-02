// SOURCE: cyclops — 4_Firmware/bench/src/report.rs
// AUTHOR: engineer
// DATE: 2026-10-15
// STATUS: active

//! What a measurement holds, and the plain text the page shows of it: the progress while it runs,
//! the results once it is done, and the raw record of every pass and block.
//!
//! The results are meant to be copied as they are, from a browser or `curl`, into a report: one
//! text, fixed-width columns, no markup.

use std::fmt::Write as _;

use crate::kv::quote;
use crate::manifest::{Frame, Variant};
use crate::measure::{Pass, Verdict};
use crate::stats::{Summary, summarize};
use crate::system::Snapshot;

/// A table of the results: its title, the value it shows, how it writes it.
type Table = (&'static str, fn(&Pass) -> Option<f64>, fn(f64) -> String);

/// The firmware throttles the ARM clock at 85 °C by default; a block that comes within 5 °C of
/// it is reported.
pub const HOT_C: f64 = 80.0;

/// Whether a variant is measured and ranked.
#[derive(Debug, Clone, PartialEq)]
pub enum VariantState {
    /// Measured, ranked if every frame has measured passes.
    Ok,
    /// Its binary on the card is not the one built: not measured.
    Corrupt(String),
    /// One of its passes was wrong: measured, not ranked.
    Wrong(String),
}

/// One pass, where it sits in the measurement.
#[derive(Debug, Clone, PartialEq)]
pub struct PassRecord {
    /// 0 for the warm-up round, which is not counted.
    pub round: usize,
    pub variant: String,
    pub frame: String,
    pub pass: Pass,
}

/// One variant's passes on every frame, in one round, with the board around them.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockRecord {
    pub round: usize,
    pub variant: String,
    pub seconds: f64,
    pub before: Snapshot,
    pub after: Snapshot,
    /// The extremes sampled while the block ran.
    pub max_temp_c: Option<f64>,
    pub min_freq_khz: Option<u64>,
    pub undervoltage: bool,
}

/// One round.
#[derive(Debug, Clone, PartialEq)]
pub struct RoundRecord {
    pub round: usize,
    pub seconds: f64,
    pub order: Vec<String>,
}

/// Where the measurement is.
#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// Waiting for the boot to settle, `left_s` seconds to go.
    Settling { left_s: u64 },
    /// Running a pass.
    Pass {
        round: usize,
        index: usize,
        of: usize,
        variant: String,
        frame: String,
    },
    /// Done.
    Done,
}

/// The fixed parameters of a measurement, as the results report them.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub min_rounds: usize,
    pub max_rounds: usize,
    pub budget_s: u64,
    pub estimate_round_s: u64,
    pub settle_s: u64,
    pub pass_timeout_s: u64,
}

/// A measurement, as far as it went.
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    pub run: usize,
    /// The board and the build, written once at the start.
    pub header: String,
    pub plan: Plan,
    pub variants: Vec<Variant>,
    pub frames: Vec<Frame>,
    /// One per variant, in the order of `variants`.
    pub states: Vec<VariantState>,
    /// One per variant: what the card's `sha256sum` says of its binary.
    pub card_sha256: Vec<Option<String>>,
    pub passes: Vec<PassRecord>,
    pub blocks: Vec<BlockRecord>,
    pub rounds: Vec<RoundRecord>,
    pub warmup_s: Option<f64>,
    /// Whether the `performance` governor was in force: a frequency below the maximum is then a
    /// throttling, not the governor's choice.
    pub performance: bool,
    pub max_freq_khz: Option<u64>,
    pub phase: Phase,
    /// Seconds since the first pass.
    pub elapsed_s: f64,
}

fn ms(value: f64) -> String {
    format!("{value:.1}")
}

fn mb(kb: f64) -> String {
    format!("{:.1}", kb / 1024.0)
}

fn duration(seconds: f64) -> String {
    let seconds = seconds.max(0.0).round() as u64;
    if seconds < 60 {
        format!("{seconds} s")
    } else {
        format!("{} min {:02} s", seconds / 60, seconds % 60)
    }
}

fn opt<T: std::fmt::Display>(value: Option<T>, unit: &str) -> String {
    value.map_or_else(|| "unknown".to_owned(), |v| format!("{v}{unit}"))
}

fn temp(value: Option<f64>) -> String {
    value.map_or_else(|| "unknown".to_owned(), |t| format!("{t:.1} °C"))
}

fn summary_text(summary: Option<Summary>, format: fn(f64) -> String) -> String {
    summary.map_or_else(
        || "-".to_owned(),
        |s| {
            format!(
                "{} [{}..{}]",
                format(s.median),
                format(s.min),
                format(s.max)
            )
        },
    )
}

impl Measurement {
    fn measured<'a>(&'a self, variant: &'a str, frame: &'a str) -> impl Iterator<Item = &'a Pass> {
        self.passes
            .iter()
            .filter(move |p| p.round > 0 && p.variant == variant && p.frame == frame)
            .map(|p| &p.pass)
    }

    fn series(&self, variant: &str, frame: &str, value: fn(&Pass) -> Option<f64>) -> Vec<f64> {
        self.measured(variant, frame).filter_map(value).collect()
    }

    /// The summary of one value over the measured passes of a variant on a frame.
    pub fn summary(
        &self,
        variant: &str,
        frame: &str,
        value: fn(&Pass) -> Option<f64>,
    ) -> Option<Summary> {
        summarize(&self.series(variant, frame, value))
    }

    /// Why a block counts as throttled; empty when it does not.
    pub fn throttling(&self, block: &BlockRecord) -> Vec<String> {
        let mut reasons = Vec::new();
        if let (true, Some(min), Some(max)) =
            (self.performance, block.min_freq_khz, self.max_freq_khz)
            && min < max
        {
            reasons.push(format!("frequency down to {min} kHz (max {max})"));
        }
        if block.undervoltage {
            reasons.push("under-voltage".to_owned());
        }
        if let Some(t) = block.max_temp_c
            && t >= HOT_C
        {
            reasons.push(format!("{t:.1} °C (the firmware throttles at 85 °C)"));
        }
        reasons
    }

    /// The variants ranked, fastest first: each with the sum over the frames of its median
    /// `total_ms`, and the largest of its median peak memories. Only variants in the `Ok` state
    /// with measured passes on every frame.
    pub fn ranking(&self) -> Vec<(usize, f64, Option<f64>)> {
        let mut ranked = Vec::new();
        for (index, variant) in self.variants.iter().enumerate() {
            if self.states[index] != VariantState::Ok {
                continue;
            }
            let mut sum = 0.0;
            let mut peak: Option<f64> = None;
            let mut complete = true;
            for frame in &self.frames {
                match self.summary(&variant.name, &frame.name, |p| p.total_ms) {
                    Some(s) => sum += s.median,
                    None => complete = false,
                }
                if let Some(s) =
                    self.summary(&variant.name, &frame.name, |p| p.rss_kb.map(|kb| kb as f64))
                {
                    peak = Some(peak.map_or(s.median, |p| p.max(s.median)));
                }
            }
            if complete {
                ranked.push((index, sum, peak));
            }
        }
        ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
        ranked
    }

    /// The measured rounds.
    pub fn rounds_done(&self) -> usize {
        self.rounds.len()
    }

    fn passes_per_round(&self) -> usize {
        self.frames.len()
            * self
                .states
                .iter()
                .filter(|s| !matches!(s, VariantState::Corrupt(_)))
                .count()
    }

    fn mean_round_s(&self) -> Option<f64> {
        if self.rounds.is_empty() {
            None
        } else {
            Some(self.rounds.iter().map(|r| r.seconds).sum::<f64>() / self.rounds.len() as f64)
        }
    }

    fn variant_lines(&self, out: &mut String) {
        let _ = writeln!(out, "== variants");
        for (index, v) in self.variants.iter().enumerate() {
            let state = match &self.states[index] {
                VariantState::Ok => String::new(),
                VariantState::Corrupt(why) => format!("  NOT MEASURED: {why}"),
                VariantState::Wrong(why) => format!("  WRONG, not ranked: {why}"),
            };
            let card = match &self.card_sha256[index] {
                Some(sha) if *sha == v.sha256 => "same on the card".to_owned(),
                Some(sha) => format!("the card's is {sha}"),
                None => "not read on the card".to_owned(),
            };
            let _ = writeln!(
                out,
                "{}  {}, {}, {} — {}{state}",
                v.name, v.target, v.linkage, v.libc, v.about
            );
            let _ = writeln!(
                out,
                "   cargo env: {}; RUSTFLAGS: {}; linker: {}",
                if v.cargo_env.is_empty() {
                    "(none)"
                } else {
                    &v.cargo_env
                },
                if v.rustflags.is_empty() {
                    "(none)"
                } else {
                    &v.rustflags
                },
                v.linker
            );
            let _ = writeln!(
                out,
                "   binary: {} bytes, sha256 {} ({card}); checked before the image: {}",
                v.size, v.sha256, v.checked
            );
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "== frames");
        for f in &self.frames {
            let _ = writeln!(
                out,
                "{}  {} {} {}, database {}, field {}°, pointing {}",
                f.name,
                f.sensor,
                f.size,
                f.format,
                f.database
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                f.fov_deg,
                f.expected
            );
        }
        let _ = writeln!(out);
    }

    /// The page while the measurement runs.
    pub fn progress(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "Cyclops measurement image — cyclops-solve's compilation variants on the Raspberry Pi Zero 2 W"
        );
        let _ = writeln!(
            out,
            "run {}: MEASURING — this page refreshes itself; the results replace it at the end.",
            self.run
        );
        let _ = writeln!(out);
        let per_round = self.passes_per_round();
        match &self.phase {
            Phase::Settling { left_s } => {
                let _ = writeln!(
                    out,
                    "phase: waiting for the boot to settle, {left_s} s to go"
                );
            }
            Phase::Pass {
                round,
                index,
                of,
                variant,
                frame,
            } => {
                let name = if *round == 0 {
                    "warm-up round (not counted)".to_owned()
                } else {
                    format!(
                        "round {round} (at least {}, at most {})",
                        self.plan.min_rounds, self.plan.max_rounds
                    )
                };
                let _ = writeln!(
                    out,
                    "phase: {name}, pass {index} of {of}: variant {variant}, frame {frame}"
                );
            }
            Phase::Done => {
                let _ = writeln!(out, "phase: writing the results");
            }
        }
        let _ = writeln!(
            out,
            "elapsed: {} since the first pass{}",
            duration(self.elapsed_s),
            self.warmup_s
                .map(|w| format!(" (warm-up round: {})", duration(w)))
                .unwrap_or_default()
        );
        let estimate = self.plan.estimate_round_s as f64;
        let _ = writeln!(
            out,
            "estimate, before any measurement on a Pi: {} a round of {per_round} passes; {} to {} rounds within {} of measured rounds",
            duration(estimate),
            self.plan.min_rounds,
            self.plan.max_rounds,
            duration(self.plan.budget_s as f64)
        );
        let pace = self
            .mean_round_s()
            .or(self.warmup_s)
            .or_else(|| match &self.phase {
                Phase::Pass {
                    round: 0, index, ..
                } if *index > 1 => Some(self.elapsed_s / (*index - 1) as f64 * per_round as f64),
                _ => None,
            });
        if !self.rounds.is_empty() {
            let list: Vec<String> = self.rounds.iter().map(|r| duration(r.seconds)).collect();
            let _ = writeln!(out, "measured rounds so far: {}", list.join(", "));
        }
        if let Some(pace) = pace {
            let done = self.rounds_done();
            let fit = ((self.plan.budget_s as f64 / pace).floor() as usize)
                .clamp(self.plan.min_rounds, self.plan.max_rounds);
            let left = fit.saturating_sub(done);
            let _ = writeln!(
                out,
                "pace: {} a round; expected: {fit} rounds, the end in about {}",
                duration(pace),
                duration(left as f64 * pace)
            );
            if estimate > 0.0 && pace > 2.0 * estimate {
                let _ = writeln!(
                    out,
                    "SLOWER THAN ESTIMATED: {:.1} × the estimate; the measurement keeps its minimum of {} rounds, so it ends in about {}",
                    pace / estimate,
                    self.plan.min_rounds,
                    duration(fit.saturating_sub(done) as f64 * pace)
                );
            }
        }
        let wrong: Vec<String> = self
            .variants
            .iter()
            .zip(&self.states)
            .filter_map(|(v, s)| match s {
                VariantState::Wrong(why) => Some(format!("{} ({why})", v.name)),
                VariantState::Corrupt(why) => Some(format!("{} not measured ({why})", v.name)),
                VariantState::Ok => None,
            })
            .collect();
        let _ = writeln!(
            out,
            "wrong so far: {}",
            if wrong.is_empty() {
                "none".to_owned()
            } else {
                wrong.join("; ")
            }
        );
        if let Some(last) = self.blocks.last() {
            let throttled = self
                .blocks
                .iter()
                .filter(|b| !self.throttling(b).is_empty())
                .count();
            let _ = writeln!(
                out,
                "board after the last block: {}, {} kHz; blocks throttled so far: {throttled}",
                temp(last.after.temp_c),
                opt(last.after.freq_khz, "")
            );
        }
        let _ = writeln!(out);
        let _ = writeln!(out, "last passes (all of them: /passes):");
        let skip = self.passes.len().saturating_sub(8);
        for record in &self.passes[skip..] {
            let _ = writeln!(out, "  {}", pass_line(record));
        }
        let _ = writeln!(out);
        out.push_str(&self.header);
        let _ = writeln!(out);
        self.variant_lines(&mut out);
        out
    }

    /// The results, once the measurement is done.
    pub fn results(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "Cyclops measurement image — cyclops-solve's compilation variants on the Raspberry Pi Zero 2 W"
        );
        let _ = writeln!(
            out,
            "run {}: COMPLETE — {} measured rounds of {} passes after a warm-up round, {} since the first pass",
            self.run,
            self.rounds_done(),
            self.passes_per_round(),
            duration(self.elapsed_s)
        );
        let _ = writeln!(
            out,
            "Copy this page as it is. Every pass is at /passes; times in ms, memory in MB (peak resident, per process)."
        );
        let _ = writeln!(out);
        out.push_str(&self.header);
        let _ = writeln!(out);
        self.variant_lines(&mut out);

        let _ = writeln!(
            out,
            "== ranking: sum over the {} frames of the median total_ms (extraction + solve), fastest first",
            self.frames.len()
        );
        let ranking = self.ranking();
        let reference = ranking
            .iter()
            .find(|(i, _, _)| self.variants[*i].name == "R")
            .map(|(_, sum, _)| *sum);
        let _ = writeln!(
            out,
            "{:<5}{:<9}{:>14}{:>10}{:>22}",
            "rank", "variant", "sum_total_ms", "vs R", "peak_rss_MB (median)"
        );
        for (rank, (index, sum, peak)) in ranking.iter().enumerate() {
            let versus = reference.map_or_else(
                || "-".to_owned(),
                |r| format!("{:+.1}%", (sum / r - 1.0) * 100.0),
            );
            let _ = writeln!(
                out,
                "{:<5}{:<9}{:>14}{:>10}{:>22}",
                rank + 1,
                self.variants[*index].name,
                ms(*sum),
                versus,
                peak.map_or_else(|| "-".to_owned(), mb)
            );
        }
        for (v, state) in self.variants.iter().zip(&self.states) {
            match state {
                VariantState::Ok
                    if !ranking
                        .iter()
                        .any(|(i, _, _)| self.variants[*i].name == v.name) =>
                {
                    let _ = writeln!(out, "not ranked: {}, a frame has no measured pass", v.name);
                }
                VariantState::Ok => {}
                VariantState::Wrong(why) => {
                    let _ = writeln!(out, "not ranked: {} is WRONG — {why}", v.name);
                }
                VariantState::Corrupt(why) => {
                    let _ = writeln!(out, "not ranked: {} was not measured — {why}", v.name);
                }
            }
        }
        let _ = writeln!(out);

        let tables: [Table; 2] = [
            ("total_ms (extraction + solve), median", |p| p.total_ms, ms),
            (
                "peak resident memory, MB, median",
                |p| p.rss_kb.map(|kb| kb as f64),
                mb,
            ),
        ];
        for (title, value, format) in tables {
            let _ = writeln!(out, "== {title}, per frame");
            let mut line = format!("{:<9}", "variant");
            for f in &self.frames {
                let _ = write!(line, "{:>19}", f.name);
            }
            let _ = writeln!(out, "{}", line.trim_end());
            for v in &self.variants {
                let mut line = format!("{:<9}", v.name);
                for f in &self.frames {
                    let cell = self
                        .summary(&v.name, &f.name, value)
                        .map_or_else(|| "-".to_owned(), |s| format(s.median));
                    let _ = write!(line, "{cell:>19}");
                }
                let _ = writeln!(out, "{}", line.trim_end());
            }
            let _ = writeln!(out);
        }

        let _ = writeln!(
            out,
            "== per variant and frame: median [min..max] over the measured passes"
        );
        for v in &self.variants {
            for f in &self.frames {
                let count = self.measured(&v.name, &f.name).count();
                if count == 0 {
                    let _ = writeln!(out, "{} {}: no measured pass", v.name, f.name);
                    continue;
                }
                let s = |value: fn(&Pass) -> Option<f64>| self.summary(&v.name, &f.name, value);
                let _ = writeln!(
                    out,
                    "{} {} ({count} passes): load {} | extraction {} | solve {} | total {} | wall {} | rss {}",
                    v.name,
                    f.name,
                    summary_text(s(|p| p.load_ms), ms),
                    summary_text(s(|p| p.extraction_ms), ms),
                    summary_text(s(|p| p.solve_ms), ms),
                    summary_text(s(|p| p.total_ms), ms),
                    summary_text(s(|p| Some(p.wall_ms)), ms),
                    summary_text(s(|p| p.rss_kb.map(|kb| kb as f64)), mb),
                );
                let _ = writeln!(out, "   {}", self.outcome(&v.name, &f.name));
            }
        }
        let _ = writeln!(out);
        self.thermal(&mut out);
        out
    }

    /// The results of a variant on a frame, over all its passes (warm-up included): right, or
    /// what went wrong.
    fn outcome(&self, variant: &str, frame: &str) -> String {
        let passes: Vec<&Pass> = self
            .passes
            .iter()
            .filter(|p| p.variant == variant && p.frame == frame)
            .map(|p| &p.pass)
            .collect();
        let wrong: Vec<&Pass> = passes
            .iter()
            .copied()
            .filter(|p| !p.verdict.is_right())
            .collect();
        let worst = passes
            .iter()
            .filter_map(|p| p.deviation)
            .fold((0.0f64, 0.0f64, 0.0f64), |m, d| {
                (m.0.max(d.ra_deg), m.1.max(d.dec_deg), m.2.max(d.roll_deg))
            });
        let mut text = format!(
            "{} of {} passes right (warm-up included); largest deviation Δra {:.5}° Δdec {:.5}° Δroll {:.3}°",
            passes.len() - wrong.len(),
            passes.len(),
            worst.0,
            worst.1,
            worst.2
        );
        if let Some(first) = wrong.first()
            && let Verdict::Wrong(why) = &first.verdict
        {
            let _ = write!(text, "; WRONG: {why}");
        }
        text
    }

    fn thermal(&self, out: &mut String) {
        let _ = writeln!(out, "== temperature, frequency, throttling");
        let throttled: Vec<String> = self
            .blocks
            .iter()
            .filter_map(|b| {
                let reasons = self.throttling(b);
                (!reasons.is_empty()).then(|| {
                    format!(
                        "round {} variant {}: {}",
                        b.round,
                        b.variant,
                        reasons.join(", ")
                    )
                })
            })
            .collect();
        if !self.performance {
            let _ = writeln!(
                out,
                "the performance governor was not in force: a frequency below the maximum may be the governor's, and is not reported as throttling"
            );
        }
        if throttled.is_empty() {
            let _ = writeln!(
                out,
                "throttling: none detected (no block below the maximum frequency, no under-voltage, none at {HOT_C} °C or more)"
            );
        } else {
            let _ = writeln!(
                out,
                "THROTTLING DETECTED in {} blocks of {}:",
                throttled.len(),
                self.blocks.len()
            );
            for line in &throttled {
                let _ = writeln!(out, "  {line}");
            }
        }
        let _ = writeln!(out, "per variant, over its blocks (warm-up included):");
        for v in &self.variants {
            let blocks: Vec<&BlockRecord> =
                self.blocks.iter().filter(|b| b.variant == v.name).collect();
            if blocks.is_empty() {
                continue;
            }
            let temps: Vec<f64> = blocks
                .iter()
                .flat_map(|b| [b.before.temp_c, b.after.temp_c, b.max_temp_c])
                .flatten()
                .collect();
            let freq_min = blocks.iter().filter_map(|b| b.min_freq_khz).min();
            let before = summarize(
                &blocks
                    .iter()
                    .filter_map(|b| b.before.temp_c)
                    .collect::<Vec<_>>(),
            );
            let _ = writeln!(
                out,
                "  {}: {} °C at the start of its blocks (median), {}..{} °C overall; lowest frequency {} kHz",
                v.name,
                before.map_or_else(|| "?".to_owned(), |s| format!("{:.1}", s.median)),
                summarize(&temps).map_or_else(|| "?".to_owned(), |s| format!("{:.1}", s.min)),
                summarize(&temps).map_or_else(|| "?".to_owned(), |s| format!("{:.1}", s.max)),
                opt(freq_min, "")
            );
        }
        let _ = writeln!(out, "per round (the order is rotated each round):");
        for r in &self.rounds {
            let first = self
                .blocks
                .iter()
                .find(|b| b.round == r.round)
                .and_then(|b| b.before.temp_c);
            let last = self
                .blocks
                .iter()
                .rev()
                .find(|b| b.round == r.round)
                .and_then(|b| b.after.temp_c);
            let _ = writeln!(
                out,
                "  round {}: {}, order {}, {} → {}",
                r.round,
                duration(r.seconds),
                r.order.join(" "),
                temp(first),
                temp(last)
            );
        }
    }
}

/// The record of one pass, as `/passes` lists it.
pub fn pass_line(record: &PassRecord) -> String {
    let p = &record.pass;
    let num = |v: Option<f64>| v.map_or_else(|| "none".to_owned(), |v| format!("{v:.3}"));
    let mut line = format!(
        "pass round={} variant={} frame={} load_ms={} extraction_ms={} solve_ms={} total_ms={} wall_ms={:.3} rss_kb={} result={}",
        record.round,
        record.variant,
        record.frame,
        num(p.load_ms),
        num(p.extraction_ms),
        num(p.solve_ms),
        num(p.total_ms),
        p.wall_ms,
        p.rss_kb
            .map_or_else(|| "none".to_owned(), |kb| kb.to_string()),
        quote(&p.result)
    );
    if let Some(d) = p.deviation {
        let _ = write!(
            line,
            " dra_deg={:.5} ddec_deg={:.5} droll_deg={:.3}",
            d.ra_deg, d.dec_deg, d.roll_deg
        );
    }
    match &p.verdict {
        Verdict::Right => line.push_str(" verdict=right"),
        Verdict::Wrong(why) => {
            let _ = write!(line, " verdict=wrong why={}", quote(why));
        }
    }
    let _ = write!(line, " exit={}", quote(&p.exit));
    line
}

/// The record of one block, as `/passes` lists it.
pub fn block_line(block: &BlockRecord, throttling: &[String]) -> String {
    let t = |v: Option<f64>| v.map_or_else(|| "unknown".to_owned(), |v| format!("{v:.1}"));
    let f = |v: Option<u64>| v.map_or_else(|| "unknown".to_owned(), |v| v.to_string());
    format!(
        "block round={} variant={} seconds={:.3} temp_before_c={} temp_after_c={} temp_max_c={} freq_before_khz={} freq_after_khz={} freq_min_khz={} undervoltage={} throttled={}",
        block.round,
        block.variant,
        block.seconds,
        t(block.before.temp_c),
        t(block.after.temp_c),
        t(block.max_temp_c),
        f(block.before.freq_khz),
        f(block.after.freq_khz),
        f(block.min_freq_khz),
        if block.undervoltage { "yes" } else { "no" },
        if throttling.is_empty() {
            "no".to_owned()
        } else {
            quote(&throttling.join(", "))
        }
    )
}
