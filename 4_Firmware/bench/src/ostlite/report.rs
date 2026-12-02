//! What a run says: `report.txt`, the page's text, and `results.json`, the same in a form a program
//! reads. The numbers are written as they were read: a value that could not be read is `-` in the
//! text and `null` in the JSON.

use std::fmt::Write as _;

use super::reading::{Process, System, WindowProcess};
use super::solveloop::Summary;
use super::states::{Report, StateResult};
use crate::phd2::json::Value;

fn or_dash<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| v.to_string())
}

fn mb(kb: Option<u64>) -> String {
    kb.map_or_else(|| "-".to_owned(), |v| format!("{:.1}", v as f64 / 1024.0))
}

fn ms(value: Option<f64>) -> String {
    value.map_or_else(|| "-".to_owned(), |v| format!("{v:.0}"))
}

fn number(value: Option<f64>) -> Value {
    value.map_or(Value::Null, Value::Number)
}

fn kb_value(value: Option<u64>) -> Value {
    number(value.map(|v| v as f64))
}

fn summary_line(label: &str, s: &Summary) -> String {
    format!(
        "  {label}: {} frames ({}): median {} ms, mean {} ms, max {} ms; {} solved right, {} wrong, {} not solved, {} skipped\n",
        s.fed,
        s.source,
        ms(s.median_ms),
        ms(s.mean_ms),
        ms(s.max_ms),
        s.solved,
        s.wrong,
        s.unsolved,
        s.skipped
    )
}

fn system_line(system: &System) -> String {
    format!(
        "MemTotal {} kB, MemAvailable {} kB, CmaFree {} kB of {} kB, load {} {} {}, {} s since boot",
        or_dash(system.mem_total_kb),
        or_dash(system.mem_available_kb),
        or_dash(system.cma_free_kb),
        or_dash(system.cma_total_kb),
        or_dash(system.load[0]),
        or_dash(system.load[1]),
        or_dash(system.load[2]),
        or_dash(system.uptime_s),
    )
}

fn process_row(out: &mut String, row: &WindowProcess) {
    let p = &row.process;
    let _ = writeln!(
        out,
        "  {:>7} {:<28} {:>8} {:>8} {:>8} {:>7} {:>7}",
        p.pid,
        p.name,
        mb(p.pss_kb),
        mb(p.anon_kb),
        mb(p.rss_kb),
        or_dash(p.threads),
        row.cpu_pct
            .map_or_else(|| "-".to_owned(), |c| format!("{c:.1}")),
    );
}

/// The state's text, each process on a line.
pub fn state_text(state: &StateResult, cold_du_ms: Option<f64>) -> String {
    let protocol = if state.name == "a" {
        String::new()
    } else {
        format!(
            ", the protocol answers a DU {} ms after a cold launch",
            ms(cold_du_ms)
        )
    };
    let mut out = format!(
        "({}) {}\n  {}, window {} s{}{}\n",
        state.name,
        state.title,
        system_line(&state.system),
        state.window_s,
        protocol,
        state
            .du_ms
            .map_or_else(String::new, |v| format!(", a DU answered in {v:.0} ms")),
    );
    if let Some(solve) = &state.solve {
        out.push_str(&summary_line("solver", solve));
    }
    if let Some(poses) = state.poses {
        let _ = writeln!(out, "  exposures counted by focus: {poses:.0}");
    }
    let _ = writeln!(
        out,
        "  {:>7} {:<28} {:>8} {:>8} {:>8} {:>7} {:>7}",
        "pid", "process", "PSS MB", "anon MB", "RSS MB", "threads", "CPU %"
    );
    for row in &state.processes {
        process_row(&mut out, row);
    }
    out
}

/// `report.txt`.
pub fn text(report: &Report) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "frames of the solver: {} ({})",
        report.source.name(),
        report.camera_note
    );
    let _ = writeln!(
        out,
        "OST's cold start: port listening {} ms, a DU with both modules answered {} ms after the launch (cold page cache)",
        ms(report.listen_ms),
        ms(report.cold_du_ms)
    );
    out.push_str("the solver, without OST and with it:\n");
    out.push_str(&summary_line("without OST", &report.reference_solve));
    out.push_str(&summary_line("state (d)", &report.with_ost_solve));
    out.push('\n');
    for state in &report.states {
        out.push_str(&state_text(state, report.cold_du_ms));
        out.push('\n');
    }
    out.push_str("peak memory of every process, read after the state (e) (VmHWM, MB):\n");
    for process in &report.peak {
        let _ = writeln!(
            out,
            "  {:>7} {:<28} {:>8}",
            process.pid,
            process.name,
            mb(process.hwm_kb)
        );
    }
    out
}

fn state_value(state: &StateResult, cold_du_ms: Option<f64>) -> Value {
    let processes = state
        .processes
        .iter()
        .map(|row| {
            let p = &row.process;
            Value::object([
                ("pid", Value::Number(f64::from(p.pid))),
                ("name", Value::String(p.name.clone())),
                ("pss_kb", kb_value(p.pss_kb)),
                ("anon_kb", kb_value(p.anon_kb)),
                ("rss_kb", kb_value(p.rss_kb)),
                ("threads", kb_value(p.threads)),
                ("cpu_pct", number(row.cpu_pct)),
            ])
        })
        .collect();
    Value::object([
        ("name", Value::String(state.name.clone())),
        ("title", Value::String(state.title.clone())),
        ("mem_total_kb", kb_value(state.system.mem_total_kb)),
        ("mem_available_kb", kb_value(state.system.mem_available_kb)),
        ("cma_free_kb", kb_value(state.system.cma_free_kb)),
        ("cma_total_kb", kb_value(state.system.cma_total_kb)),
        ("load1", number(state.system.load[0])),
        ("load5", number(state.system.load[1])),
        ("load15", number(state.system.load[2])),
        ("uptime_s", number(state.system.uptime_s)),
        ("window_s", Value::Number(state.window_s)),
        (
            "cold_du_ms",
            number(cold_du_ms.filter(|_| state.name != "a")),
        ),
        ("du_ms", number(state.du_ms)),
        (
            "solve",
            state.solve.as_ref().map_or(Value::Null, summary_value),
        ),
        ("poses", number(state.poses)),
        ("processes", Value::Array(processes)),
    ])
}

fn summary_value(summary: &Summary) -> Value {
    Value::object([
        ("source", Value::String(summary.source.clone())),
        ("fed", Value::Number(summary.fed as f64)),
        ("skipped", Value::Number(summary.skipped as f64)),
        ("solved", Value::Number(summary.solved as f64)),
        ("wrong", Value::Number(summary.wrong as f64)),
        ("unsolved", Value::Number(summary.unsolved as f64)),
        ("answered", Value::Number(summary.answered as f64)),
        ("median_ms", number(summary.median_ms)),
        ("mean_ms", number(summary.mean_ms)),
        ("max_ms", number(summary.max_ms)),
    ])
}

fn peak_value(process: &Process) -> Value {
    Value::object([
        ("pid", Value::Number(f64::from(process.pid))),
        ("name", Value::String(process.name.clone())),
        ("vmhwm_kb", kb_value(process.hwm_kb)),
    ])
}

/// `results.json`.
pub fn json(report: &Report, build: &str) -> String {
    Value::object([
        ("build", Value::String(build.to_owned())),
        ("source", Value::String(report.source.name().to_owned())),
        ("camera_note", Value::String(report.camera_note.clone())),
        ("listen_ms", number(report.listen_ms)),
        ("cold_du_ms", number(report.cold_du_ms)),
        ("solve_without_ost", summary_value(&report.reference_solve)),
        ("solve_with_ost", summary_value(&report.with_ost_solve)),
        (
            "states",
            Value::Array(
                report
                    .states
                    .iter()
                    .map(|state| state_value(state, report.cold_du_ms))
                    .collect(),
            ),
        ),
        (
            "peak",
            Value::Array(report.peak.iter().map(peak_value).collect()),
        ),
    ])
    .to_string()
}
