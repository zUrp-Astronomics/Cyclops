// SOURCE: cyclops — 4_Firmware/bench/src/phd2/summary.rs
// AUTHOR: engineer
// DATE: 2026-10-18 (#195)
// STATUS: active

//! The summary of a scenario, computed from what it recorded — `samples.txt`, `events.txt`,
//! `solve.txt` — so that a script can compute it again from the same files, and that the tests
//! compute it from files written by hand.
//!
//! **The measured part** of a scenario is its `looping` or `guiding` phase (`phase=` of every
//! sample): the peaks, means and the slope are taken on it; the `calm` phase before PHD2 starts
//! is the baseline, given apart. The slope of MemAvailable is a least-squares fit over the
//! measured part, its first [`WARM_UP_S`] seconds left out when it lasts at least twice as long
//! (PHD2 fills its buffers and caches first); its window is written beside it.
//!
//! **The cadence** is read on PHD2's own clock, the `Timestamp` of its events: `GuideStep` while
//! guiding, `LoopingExposures` while looping. The interval between two consecutive steps, its mean,
//! standard deviation, minimum and maximum; the overhead of a step, its interval minus the
//! exposure; and the drift, the median overhead of the last third minus that of the first third —
//! the rule of the workshop's protocol (`reports/mesure-memoire-cm0.md`, § 6.3), reported here,
//! not judged.

use std::fmt::Write as _;

use super::json;
use crate::kv::Fields;
use crate::stats;

/// Seconds of the measured part left out of the slope.
pub const WARM_UP_S: f64 = 120.0;

/// The processes a sample names, in the order of its fields.
pub const PROCESSES: [&str; 4] = ["phd2", "xvfb", "solve", "bench"];

/// The phases that are measured.
pub const MEASURED: [&str; 2] = ["looping", "guiding"];

fn number(fields: &Fields, key: &str) -> Option<f64> {
    fields.number(key)
}

fn fmt(value: Option<f64>, decimals: usize) -> String {
    match value {
        Some(v) if v.is_finite() => format!("{v:.decimals$}"),
        _ => "none".into(),
    }
}

fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

fn max(values: &[f64]) -> Option<f64> {
    values
        .iter()
        .copied()
        .fold(None, |m, v| Some(m.map_or(v, |m: f64| m.max(v))))
}

fn min(values: &[f64]) -> Option<f64> {
    values
        .iter()
        .copied()
        .fold(None, |m, v| Some(m.map_or(v, |m: f64| m.min(v))))
}

/// The least-squares slope of `points` (x, y), per unit of x; `None` below two distinct x.
pub fn slope(points: &[(f64, f64)]) -> Option<f64> {
    if points.len() < 2 {
        return None;
    }
    let n = points.len() as f64;
    let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    (sxx > 0.0).then(|| sxy / sxx)
}

fn sd(values: &[f64]) -> Option<f64> {
    let m = mean(values)?;
    (values.len() >= 2).then(|| {
        (values.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (values.len() - 1) as f64).sqrt()
    })
}

fn median(values: &[f64]) -> Option<f64> {
    stats::summarize(values).map(|s| s.median)
}

/// The cadence of a series of event times (seconds), for an exposure of `exposure_s`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cadence {
    pub steps: usize,
    pub interval_mean_s: Option<f64>,
    pub interval_sd_s: Option<f64>,
    pub interval_min_s: Option<f64>,
    pub interval_max_s: Option<f64>,
    pub overhead_median_ms: Option<f64>,
    pub drift_ms: Option<f64>,
}

pub fn cadence(times: &[f64], exposure_s: f64) -> Cadence {
    let intervals: Vec<f64> = times.windows(2).map(|w| w[1] - w[0]).collect();
    let overheads: Vec<f64> = intervals
        .iter()
        .map(|i| (i - exposure_s) * 1000.0)
        .collect();
    let third = overheads.len() / 3;
    let drift = (third >= 1).then(|| {
        median(&overheads[overheads.len() - third..]).unwrap_or(0.0)
            - median(&overheads[..third]).unwrap_or(0.0)
    });
    Cadence {
        steps: times.len(),
        interval_mean_s: mean(&intervals),
        interval_sd_s: sd(&intervals),
        interval_min_s: min(&intervals),
        interval_max_s: max(&intervals),
        overhead_median_ms: median(&overheads),
        drift_ms: drift,
    }
}

/// The parsed lines of `samples.txt`.
pub fn samples(text: &str) -> Vec<Fields> {
    text.lines()
        .filter(|l| l.starts_with("t_s="))
        .map(Fields::parse)
        .collect()
}

/// The events of `events.txt` (`t_s=… in {json}`) whose name is `name`, as parsed values.
pub fn events(text: &str, name: &str) -> Vec<json::Value> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, ' ');
            let (_, direction, body) = (parts.next()?, parts.next()?, parts.next()?);
            (direction == "in").then_some(body)
        })
        .filter_map(|body| json::parse(body).ok())
        .filter(|v| v.get("Event").and_then(json::Value::as_str) == Some(name))
        .collect()
}

/// Everything a scenario's summary is computed from.
pub struct Recorded<'a> {
    pub scenario: &'a str,
    /// `ok`, or `failed: why`.
    pub outcome: &'a str,
    pub samples: &'a str,
    pub events: &'a str,
    pub solve: &'a str,
    pub exposure_s: f64,
    /// `key=value` lines the runner measured itself (when PHD2 answered, calibrated …).
    pub facts: &'a [String],
}

/// The summary: `key=value` lines, one subject per line.
pub fn summarize(r: &Recorded<'_>) -> String {
    let all = samples(r.samples);
    let measured: Vec<&Fields> = all
        .iter()
        .filter(|f| f.get("phase").is_some_and(|p| MEASURED.contains(&p)))
        .collect();
    let calm: Vec<&Fields> = all
        .iter()
        .filter(|f| f.get("phase") == Some("calm"))
        .collect();
    let series = |rows: &[&Fields], key: &str| -> Vec<f64> {
        rows.iter().filter_map(|f| number(f, key)).collect()
    };
    let mut out = String::new();
    let t: Vec<f64> = series(&measured, "t_s");
    let _ = writeln!(
        out,
        "scenario={} outcome={} samples={} measured_samples={} measured_s={}",
        r.scenario,
        crate::kv::quote(r.outcome),
        all.len(),
        measured.len(),
        fmt(
            match (t.first(), t.last()) {
                (Some(a), Some(b)) => Some(b - a),
                _ => None,
            },
            0
        )
    );
    for fact in r.facts {
        let _ = writeln!(out, "{fact}");
    }

    // Memory: the measured part, its slope, the calm baseline.
    let available = series(&measured, "mem_available_kb");
    let points: Vec<(f64, f64)> = measured
        .iter()
        .filter_map(|f| Some((number(f, "t_s")?, number(f, "mem_available_kb")?)))
        .collect();
    let span = match (points.first(), points.last()) {
        (Some(a), Some(b)) => b.0 - a.0,
        _ => 0.0,
    };
    let window: Vec<(f64, f64)> = if span >= 2.0 * WARM_UP_S {
        let start = points[0].0 + WARM_UP_S;
        points.iter().copied().filter(|p| p.0 >= start).collect()
    } else {
        points.clone()
    };
    let _ = writeln!(
        out,
        "memory mem_available_kb_min={} mem_available_kb_mean={} mem_available_kb_first={} mem_available_kb_last={} mem_available_slope_kb_per_min={} slope_from_s={} slope_to_s={} calm_mem_available_kb_mean={} mem_free_kb_min={}",
        fmt(min(&available), 0),
        fmt(mean(&available), 0),
        fmt(available.first().copied(), 0),
        fmt(available.last().copied(), 0),
        fmt(slope(&window).map(|s| s * 60.0), 1),
        fmt(window.first().map(|p| p.0), 0),
        fmt(window.last().map(|p| p.0), 0),
        fmt(mean(&series(&calm, "mem_available_kb")), 0),
        fmt(min(&series(&measured, "mem_free_kb")), 0),
    );
    let cpu = series(&measured, "cpu_pct");
    let _ = writeln!(
        out,
        "cpu cpu_pct_mean={} cpu_pct_max={} calm_cpu_pct_mean={}",
        fmt(mean(&cpu), 1),
        fmt(max(&cpu), 1),
        fmt(mean(&series(&calm, "cpu_pct")), 1),
    );

    // The board, over the whole scenario.
    let all_refs: Vec<&Fields> = all.iter().collect();
    let undervoltage: Vec<f64> = series(&all_refs, "undervoltage");
    let throttled: Vec<u64> = all
        .iter()
        .filter_map(|f| f.get("throttled"))
        .filter_map(|v| u64::from_str_radix(v.trim_start_matches("0x"), 16).ok())
        .collect();
    let _ = writeln!(
        out,
        "board temp_c_max={} temp_c_mean={} freq_khz_min={} freq_khz_max={} undervoltage={} throttled_or=0x{:x} throttled_readings={}",
        fmt(max(&series(&all_refs, "temp_c")), 1),
        fmt(mean(&series(&all_refs, "temp_c")), 1),
        fmt(min(&series(&all_refs, "freq_khz")), 0),
        fmt(max(&series(&all_refs, "freq_khz")), 0),
        if undervoltage.is_empty() {
            "unknown"
        } else if undervoltage.iter().any(|&u| u != 0.0) {
            "seen"
        } else {
            "no"
        },
        throttled.iter().fold(0, |a, b| a | b),
        throttled.len(),
    );

    // Each process: CPU, PSS, peak.
    for process in PROCESSES {
        let key = |what: &str| format!("{process}_{what}");
        let pss = series(&measured, &key("pss_kb"));
        let all_hwm = series(&all_refs, &key("hwm_kb"));
        if pss.is_empty() && all_hwm.is_empty() {
            let _ = writeln!(out, "process={process} present=no");
            continue;
        }
        let cpu = series(&measured, &key("cpu_pct"));
        let _ = writeln!(
            out,
            "process={process} present=yes cpu_pct_mean={} cpu_pct_max={} pss_kb_mean={} pss_kb_max={} pss_kb_last={} rss_kb_max={} hwm_kb_max={}",
            fmt(mean(&cpu), 1),
            fmt(max(&cpu), 1),
            fmt(mean(&pss), 0),
            fmt(max(&pss), 0),
            fmt(pss.last().copied(), 0),
            fmt(max(&series(&measured, &key("rss_kb"))), 0),
            fmt(max(&all_hwm), 0),
        );
    }

    // The cadence, on PHD2's clock.
    for name in ["GuideStep", "LoopingExposures"] {
        let times: Vec<f64> = events(r.events, name)
            .iter()
            .filter_map(|v| v.get("Timestamp").and_then(json::Value::as_f64))
            .collect();
        if times.is_empty() {
            continue;
        }
        let c = cadence(&times, r.exposure_s);
        let _ = writeln!(
            out,
            "cadence event={name} exposure_s={} steps={} interval_s_mean={} interval_s_sd={} interval_s_min={} interval_s_max={} overhead_ms_median={} drift_ms={}",
            fmt(Some(r.exposure_s), 3),
            c.steps,
            fmt(c.interval_mean_s, 3),
            fmt(c.interval_sd_s, 3),
            fmt(c.interval_min_s, 3),
            fmt(c.interval_max_s, 3),
            fmt(c.overhead_median_ms, 0),
            fmt(c.drift_ms, 0),
        );
    }
    let star_lost = events(r.events, "StarLost").len();
    let guide_steps = events(r.events, "GuideStep");
    if !guide_steps.is_empty() || star_lost > 0 {
        let dist: Vec<f64> = guide_steps
            .iter()
            .filter_map(|v| {
                let dx = v.get("dx").and_then(json::Value::as_f64)?;
                let dy = v.get("dy").and_then(json::Value::as_f64)?;
                Some((dx * dx + dy * dy).sqrt())
            })
            .collect();
        let _ = writeln!(
            out,
            "guiding guide_steps={} star_lost={} error_px_mean={} error_px_max={}",
            guide_steps.len(),
            star_lost,
            fmt(mean(&dist), 3),
            fmt(max(&dist), 3),
        );
    }

    // The solver beside PHD2.
    let fed = r.solve.lines().filter(|l| l.contains(" feed=")).count();
    let skipped = r.solve.lines().filter(|l| l.contains(" skipped=")).count();
    let results: Vec<Fields> = r
        .solve
        .lines()
        .filter(|l| l.contains(" verdict="))
        .map(Fields::parse)
        .collect();
    if fed > 0 || !results.is_empty() {
        let total: Vec<f64> = results
            .iter()
            .filter_map(|f| f.number("total_ms"))
            .collect();
        let _ = writeln!(
            out,
            "solve fed={fed} skipped_seconds={skipped} answered={} right={} total_ms_mean={} total_ms_max={}",
            results.len(),
            results
                .iter()
                .filter(|f| f.get("verdict") == Some("right"))
                .count(),
            fmt(mean(&total), 1),
            fmt(max(&total), 1),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slope_is_fitted() {
        let line: Vec<(f64, f64)> = (0..10)
            .map(|i| (i as f64, 100.0 - 2.0 * i as f64))
            .collect();
        assert!((slope(&line).unwrap() + 2.0).abs() < 1e-12);
        assert_eq!(slope(&[(1.0, 1.0)]), None);
        assert_eq!(slope(&[(1.0, 1.0), (1.0, 2.0)]), None);
    }

    #[test]
    fn cadence_and_drift() {
        // 1 s exposures: 50 ms of overhead for the first third, 250 ms for the last.
        let mut times = vec![0.0];
        for i in 0..9 {
            let overhead = [0.05, 0.05, 0.05, 0.1, 0.1, 0.1, 0.25, 0.25, 0.25][i];
            times.push(times.last().unwrap() + 1.0 + overhead);
        }
        let c = cadence(&times, 1.0);
        assert_eq!(c.steps, 10);
        assert!((c.interval_min_s.unwrap() - 1.05).abs() < 1e-9);
        assert!((c.interval_max_s.unwrap() - 1.25).abs() < 1e-9);
        assert!((c.overhead_median_ms.unwrap() - 100.0).abs() < 1e-6);
        assert!((c.drift_ms.unwrap() - 200.0).abs() < 1e-6);
        assert!(c.interval_sd_s.unwrap() > 0.0);
        let one = cadence(&[5.0], 1.0);
        assert_eq!(
            (one.steps, one.interval_mean_s, one.drift_ms),
            (1, None, None)
        );
    }

    fn sample(t: f64, phase: &str, available: u64, phd2_pss: Option<u64>) -> String {
        let phd2 = match phd2_pss {
            Some(p) => format!(
                "phd2_cpu_pct=30.0 phd2_pss_kb={p} phd2_rss_kb={} phd2_hwm_kb={}",
                p + 20000,
                p + 30000
            ),
            None => "phd2_cpu_pct=none phd2_pss_kb=none phd2_rss_kb=none phd2_hwm_kb=none".into(),
        };
        format!(
            "t_s={t:.3} phase={phase} mem_available_kb={available} mem_free_kb=50000 cpu_pct={} temp_c=50.0 freq_khz=1000000 undervoltage=0 throttled=0x{} {phd2} xvfb_cpu_pct=none xvfb_pss_kb=none xvfb_rss_kb=none xvfb_hwm_kb=none bench_cpu_pct=0.5 bench_pss_kb=900 bench_rss_kb=2000 bench_hwm_kb=2100\n",
            if phase == "calm" { 2.0 } else { 40.0 },
            if t > 300.0 { "20000" } else { "0" },
        )
    }

    #[test]
    fn a_guiding_scenario_is_summarized() {
        let mut samples = String::new();
        for i in 0..10 {
            samples.push_str(&sample(i as f64, "calm", 320000, None));
        }
        samples.push_str(&sample(10.0, "start", 300000, Some(50000)));
        // 400 s of guiding; MemAvailable loses 60 kB a minute after the warm-up.
        for i in 0..=400 {
            let t = 20.0 + i as f64;
            let lost = if i < 120 { 0 } else { (i - 120) as u64 };
            samples.push_str(&sample(
                t,
                "guiding",
                280000 - lost,
                Some(80000 + (i % 3) as u64),
            ));
        }
        samples.push_str(&sample(421.0, "stop", 290000, Some(70000)));
        let mut events = String::from("t_s=1.0 out {\"method\":\"guide\",\"id\":5}\n");
        for i in 0..20 {
            let _ = writeln!(
                events,
                "t_s={} in {{\"Event\":\"GuideStep\",\"Timestamp\":{},\"dx\":0.3,\"dy\":0.4}}",
                20 + i,
                1000.0 + 1.1 * i as f64
            );
        }
        events.push_str("t_s=40 in {\"Event\":\"StarLost\",\"Timestamp\":1030.0}\n");
        events.push_str("t_s=41 in not json\n");
        let solve = "t_s=21.000 feed=imx296-orion seq=1\nt_s=21.700 seq=1 image=imx296-orion verdict=right frame=/x result=solved total_ms=650.5\nt_s=22.000 feed=imx296-crux seq=2\nt_s=23.000 skipped=1\nt_s=23.900 seq=2 image=imx296-crux verdict=wrong reason=\"no-match: x\" frame=/x result=no-match total_ms=900.0\n";
        let facts = vec!["phd2 ready_s=12.5 frame=752x580".to_owned()];
        let text = summarize(&Recorded {
            scenario: "guide-solve",
            outcome: "ok",
            samples: &samples,
            events: &events,
            solve,
            exposure_s: 1.0,
            facts: &facts,
        });
        let line = |prefix: &str| {
            Fields::parse(
                text.lines()
                    .find(|l| l.starts_with(prefix))
                    .unwrap_or_else(|| panic!("no {prefix} in\n{text}")),
            )
        };
        let head = line("scenario=");
        assert_eq!(head.get("measured_samples"), Some("401"));
        assert_eq!(head.get("measured_s"), Some("400"));
        assert_eq!(head.get("outcome"), Some("ok"));
        assert!(text.contains("phd2 ready_s=12.5 frame=752x580\n"));
        let memory = line("memory ");
        assert_eq!(
            memory.number("mem_available_kb_min"),
            Some(280000.0 - 280.0)
        );
        assert!((memory.number("mem_available_slope_kb_per_min").unwrap() + 60.0).abs() < 0.2);
        assert_eq!(memory.number("slope_from_s"), Some(140.0));
        assert_eq!(memory.number("calm_mem_available_kb_mean"), Some(320000.0));
        assert_eq!(line("cpu ").number("cpu_pct_mean"), Some(40.0));
        let board = line("board ");
        assert_eq!(board.get("undervoltage"), Some("no"));
        assert_eq!(board.get("throttled_or"), Some("0x20000"));
        let phd2 = line("process=phd2 ");
        assert_eq!(phd2.number("pss_kb_max"), Some(80002.0));
        assert_eq!(phd2.number("hwm_kb_max"), Some(110002.0));
        assert_eq!(line("process=xvfb ").get("present"), Some("no"));
        let cadence = line("cadence event=GuideStep");
        assert_eq!(cadence.number("steps"), Some(20.0));
        assert_eq!(cadence.number("interval_s_mean"), Some(1.1));
        assert_eq!(cadence.number("overhead_ms_median"), Some(100.0));
        let guiding = line("guiding ");
        assert_eq!(guiding.number("star_lost"), Some(1.0));
        assert_eq!(guiding.number("error_px_mean"), Some(0.5));
        let solve = line("solve ");
        assert_eq!(solve.number("fed"), Some(2.0));
        assert_eq!(solve.number("skipped_seconds"), Some(1.0));
        assert_eq!(solve.number("answered"), Some(2.0));
        assert_eq!(solve.number("right"), Some(1.0));
        assert_eq!(solve.number("total_ms_max"), Some(900.0));
        assert!(!text.contains("cadence event=LoopingExposures"));
    }
}
