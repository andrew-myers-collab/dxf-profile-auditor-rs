//! Output: text lines, the stats block, and the JSON report. JSON is written by hand.

use crate::audit::{count_errors, count_warnings, Report};

/// Numbers print with 4 decimals; tiny negatives print as 0.0000.
pub fn fmt(v: f64) -> String {
    let v = if v.abs() < 0.00005 { 0.0 } else { v };
    format!("{:.4}", v)
}

fn quote(s: &str) -> String {
    let mut q = String::from("\"");
    for ch in s.chars() {
        if ch == '"' || ch == '\\' {
            q.push('\\');
            q.push(ch);
        } else if (ch as u32) < 0x20 {
            q.push_str(&format!("\\u{:04x}", ch as u32));
        } else {
            q.push(ch);
        }
    }
    q.push('"');
    q
}

fn or_dash(s: &str) -> &str {
    if s.is_empty() {
        "-"
    } else {
        s
    }
}

/// Handle of the entity of a finding, or "" for a file-level finding.
fn handle_of(r: &Report, entity: usize) -> String {
    if entity > 0 && entity <= r.dwg.entities.len() {
        r.dwg.entities[entity - 1].handle.clone()
    } else {
        String::new()
    }
}

/// One line per finding, then one stats line ("OK" when there are no findings).
pub fn write_text(o: &mut String, r: &Report) {
    for f in &r.findings {
        let severity = if f.error { "error" } else { "warning" };
        o.push_str(&format!("{}: {} {}: {}", r.file, f.rule, severity, f.message));
        if f.entity > 0 && f.entity <= r.dwg.entities.len() {
            let e = &r.dwg.entities[f.entity - 1];
            o.push_str(&format!(
                " (entity #{}, handle {}, layer {})",
                f.entity,
                or_dash(&e.handle),
                or_dash(&e.layer)
            ));
        }
        o.push('\n');
    }
    if !r.ok {
        return;
    }
    let ok = if r.findings.is_empty() { "OK  " } else { "" };
    o.push_str(&format!(
        "{}: {}bbox {} x {} {}  cut {} {}  pierces {}\n",
        r.file,
        ok,
        fmt(r.bbox.width()),
        fmt(r.bbox.height()),
        r.units,
        fmt(r.cut_length),
        r.units,
        r.contours
    ));
}

/// The `stats` block for one file.
pub fn write_stats(o: &mut String, r: &Report) {
    o.push_str(&format!("{}\n", r.file));
    o.push_str(&format!("  units       {}\n", r.units));
    o.push_str(&format!(
        "  bbox        {}, {} to {}, {} ({} x {})\n",
        fmt(r.bbox.xmin),
        fmt(r.bbox.ymin),
        fmt(r.bbox.xmax),
        fmt(r.bbox.ymax),
        fmt(r.bbox.width()),
        fmt(r.bbox.height())
    ));
    o.push_str(&format!("  cut_length  {}\n", fmt(r.cut_length)));
    o.push_str(&format!(
        "  contours    {} (closed {}, open {})\n",
        r.contours, r.closed, r.open
    ));
    o.push_str(&format!("  pierces     {}\n", r.contours));
    o.push_str(&format!("  outer_area  {}\n", fmt(r.outer_area)));
}

/// The JSON report. Without findings (the `stats` command) the lists stay empty and the counts 0.
pub fn write_json(o: &mut String, reps: &[Report], with_findings: bool) {
    let mut errors = 0;
    let mut warnings = 0;
    o.push_str("{\"files\":[");
    for (i, r) in reps.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        o.push_str(&format!(
            "{{\"file\":{},\"units\":{},\"bbox\":[{},{},{},{}],\"cut_length\":{},\"contours\":{},\"closed\":{},\"open\":{},\"outer_area\":{},\"findings\":[",
            quote(&r.file),
            quote(&r.units),
            fmt(r.bbox.xmin),
            fmt(r.bbox.ymin),
            fmt(r.bbox.xmax),
            fmt(r.bbox.ymax),
            fmt(r.cut_length),
            r.contours,
            r.closed,
            r.open,
            fmt(r.outer_area)
        ));
        if with_findings {
            errors += count_errors(r);
            warnings += count_warnings(r);
            for (k, f) in r.findings.iter().enumerate() {
                if k > 0 {
                    o.push(',');
                }
                let severity = if f.error { "error" } else { "warning" };
                o.push_str(&format!(
                    "{{\"rule\":{},\"severity\":{},\"entity\":{},\"handle\":{},\"message\":{},\"x\":{},\"y\":{}}}",
                    quote(&f.rule),
                    quote(severity),
                    f.entity,
                    quote(&handle_of(r, f.entity)),
                    quote(&f.message),
                    fmt(f.x),
                    fmt(f.y)
                ));
            }
        }
        o.push_str("]}");
    }
    o.push_str(&format!(
        "],\"summary\":{{\"files\":{},\"errors\":{},\"warnings\":{}}}}}\n",
        reps.len(),
        errors,
        warnings
    ));
}
