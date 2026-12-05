//! Command line: check, stats, generate, demo.
//! `run` writes to two strings so that the tests can read the output; main prints them.

use crate::audit::{audit_file, count_errors, count_warnings, known_rule, Report};
use crate::parse::Options;
use crate::report::{write_json, write_stats, write_text};
use crate::samples::{sample_dxf, EXTRA_SAMPLE_NAMES, SAMPLE_NAMES};

pub const USAGE: &str = "usage:
  dxfaudit check PATH... [--tol T] [--format text|json] [--disable ID,ID]
  dxfaudit stats FILE [--tol T] [--format text|json]
  dxfaudit generate NAME OUT.dxf
  dxfaudit demo [DIR]                   (default DIR: demo-out)
  dxfaudit --help | --version
  dxfaudit demo [DIR] --extended        (also writes and checks the extra samples)
  check, stats, and demo also take:
    --measure-curves                    measure ELLIPSE and SPLINE (else GEO006)
    --expand-blocks                     expand INSERT from the BLOCKS section (else GEO007)
    --layers L,L                        only these layers form contours
    --ignore-layers L,L                 leave these layers out (wins over --layers)
PATH is a .dxf file or a folder (all *.dxf, not recursive). Default --tol 0.001.
Exit codes: 0 no errors, 1 error findings, 2 usage error or bad file.
";

/// The demo folder when `demo` gets no DIR.
pub const DEFAULT_DEMO_DIR: &str = "demo-out";

fn usage_error(err: &mut String, msg: &str) -> i32 {
    err.push_str(&format!("dxfaudit: {}\n{}", msg, USAGE));
    2
}

fn ends_with_dxf(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".dxf")
}

/// Folder + file name with "/" separators, so the output is the same on each OS.
fn join(dir: &str, name: &str) -> String {
    let mut base = dir.to_string();
    if cfg!(windows) {
        base = base.replace('\\', "/");
    }
    if base.is_empty() || base.ends_with('/') {
        format!("{}{}", base, name)
    } else {
        format!("{}/{}", base, name)
    }
}

/// The *.dxf files of a folder, sorted by name. None when the path is not a folder.
fn list_dxf(dir: &str) -> Option<Vec<String>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return None,
    };
    let mut names: Vec<String> = Vec::new();
    for entry in entries {
        match entry {
            Ok(e) => {
                let name = e.file_name().to_string_lossy().to_string();
                if ends_with_dxf(&name) {
                    names.push(name);
                }
            }
            Err(_) => break,
        }
    }
    names.sort();
    Some(names.iter().map(|n| join(dir, n)).collect())
}

/// Split "A,B,,C" into names; empty names are dropped.
fn split_list(s: &str) -> Vec<String> {
    s.split(',').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect()
}

/// A bad file named on the command line gives exit 2. A bad file found in a folder is a
/// DXF001 error finding (exit 1), so the other files in the folder still get checked.
fn check(paths: &[String], opt: &Options, json: bool, out: &mut String) -> i32 {
    let mut inputs: Vec<(String, bool)> = Vec::new();
    for p in paths {
        match list_dxf(p) {
            Some(files) => {
                for f in files {
                    inputs.push((f, true));
                }
            }
            None => inputs.push((p.clone(), false)),
        }
    }
    let mut reps: Vec<Report> = Vec::new();
    let mut bad = false;
    let mut errors = 0;
    let mut warnings = 0;
    for (path, from_folder) in &inputs {
        let r = audit_file(path, opt);
        if !r.ok && !*from_folder {
            bad = true;
        }
        errors += count_errors(&r);
        warnings += count_warnings(&r);
        if !json {
            write_text(out, &r);
        }
        reps.push(r);
    }
    if json {
        write_json(out, &reps, true);
    } else {
        out.push_str(&format!(
            "{} file(s), {} error(s), {} warning(s)\n",
            reps.len(),
            errors,
            warnings
        ));
    }
    if bad {
        2
    } else if errors > 0 {
        1
    } else {
        0
    }
}

/// Run one command. Returns the exit code: 0 no errors, 1 error findings, 2 usage error or bad file.
pub fn run(args: &[String], out: &mut String, err: &mut String) -> i32 {
    if args.is_empty() {
        return usage_error(err, "missing sub-command");
    }
    let cmd = args[0].as_str();
    if cmd == "--help" || cmd == "-h" {
        out.push_str(USAGE);
        return 0;
    }
    if cmd == "--version" {
        out.push_str(&format!("dxfaudit {}\n", crate::VERSION));
        return 0;
    }

    let mut opt = Options::default();
    let mut json = false;
    let mut extended = false;
    let mut pos: Vec<String> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        let has_value = i + 1 < args.len();
        if a == "--help" || a == "-h" {
            out.push_str(USAGE);
            return 0;
        } else if a == "--tol" {
            if !has_value {
                return usage_error(err, "--tol needs a value");
            }
            i += 1;
            match args[i].parse::<f64>() {
                Ok(t) if t > 0.0 => opt.tol = t,
                _ => return usage_error(err, "--tol needs a positive number"),
            }
        } else if a == "--format" {
            if !has_value {
                return usage_error(err, "--format needs a value");
            }
            i += 1;
            let v = args[i].as_str();
            if v != "text" && v != "json" {
                return usage_error(err, "--format must be text or json");
            }
            json = v == "json";
        } else if a == "--disable" {
            if !has_value {
                return usage_error(err, "--disable needs a value");
            }
            i += 1;
            for id in split_list(&args[i]) {
                if !known_rule(&id) {
                    return usage_error(err, &format!("unknown rule ID {}", id));
                }
                opt.disabled.push(id);
            }
        } else if a == "--measure-curves" {
            opt.measure_curves = true;
        } else if a == "--expand-blocks" {
            opt.expand_blocks = true;
        } else if a == "--extended" {
            extended = true;
        } else if a == "--layers" || a == "--ignore-layers" {
            if !has_value {
                return usage_error(err, &format!("{} needs a value", a));
            }
            i += 1;
            let names = split_list(&args[i]);
            if names.is_empty() {
                return usage_error(err, &format!("{} needs at least one layer name", a));
            }
            if a == "--layers" {
                opt.layers = names;
            } else {
                opt.ignore_layers = names;
            }
        } else if a == "-o" {
            // Kept from the original (its svg command); no ported command uses it.
            if !has_value {
                return usage_error(err, "-o needs a value");
            }
            i += 1;
        } else if a.len() > 1 && a.starts_with('-') {
            return usage_error(err, &format!("unknown option {}", a));
        } else {
            pos.push(a.to_string());
        }
        i += 1;
    }

    if extended && cmd != "demo" {
        return usage_error(err, "--extended is for demo only");
    }
    match cmd {
        "check" => {
            if pos.is_empty() {
                return usage_error(err, "check needs at least one PATH");
            }
            check(&pos, &opt, json, out)
        }
        "stats" => {
            if pos.len() != 1 {
                return usage_error(err, "stats needs exactly one FILE");
            }
            let r = audit_file(&pos[0], &opt);
            if !r.ok {
                write_text(err, &r);
                return 2;
            }
            if json {
                write_json(out, &[r], false);
            } else {
                write_stats(out, &r);
            }
            0
        }
        "generate" => {
            if pos.len() != 2 {
                return usage_error(err, "generate needs NAME and OUT.dxf");
            }
            let text = match sample_dxf(&pos[0]) {
                Some(t) => t,
                None => {
                    let mut names = String::new();
                    for n in SAMPLE_NAMES.iter().chain(EXTRA_SAMPLE_NAMES.iter()) {
                        names.push(' ');
                        names.push_str(n);
                    }
                    return usage_error(err, &format!("unknown sample {}; names:{}", pos[0], names));
                }
            };
            if std::fs::write(&pos[1], text).is_err() {
                err.push_str(&format!("dxfaudit: cannot write {}\n", pos[1]));
                return 2;
            }
            out.push_str(&format!("wrote {}\n", pos[1]));
            0
        }
        "demo" => {
            if pos.len() > 1 {
                return usage_error(err, "demo needs DIR");
            }
            let dir = if pos.is_empty() {
                DEFAULT_DEMO_DIR.to_string()
            } else {
                pos[0].clone()
            };
            if let Err(e) = std::fs::create_dir(&dir) {
                if e.kind() != std::io::ErrorKind::AlreadyExists {
                    err.push_str(&format!("dxfaudit: cannot create {}\n", dir));
                    return 2;
                }
            }
            let mut names: Vec<&str> = SAMPLE_NAMES.to_vec();
            if extended {
                names.extend_from_slice(&EXTRA_SAMPLE_NAMES);
            }
            for n in names {
                let path = join(&dir, &format!("{}.dxf", n));
                let text = sample_dxf(n).unwrap_or_default();
                if std::fs::write(&path, text).is_err() {
                    err.push_str(&format!("dxfaudit: cannot write {}\n", path));
                    return 2;
                }
            }
            check(&[dir], &opt, false, out);
            0 // the samples have findings on purpose
        }
        _ => usage_error(err, &format!("unknown sub-command {}", cmd)),
    }
}
