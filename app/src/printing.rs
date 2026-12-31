//! Talking to the computer's own print queue.
//!
//! On Linux and macOS the document is sent as a PDF with CUPS' `lp` (or
//! `lpr` if that is all that is installed), which every desktop distribution
//! provides.  On Windows the PDF is handed to the default PDF program's Print
//! verb through PowerShell, so it uses the printer driver already installed.
//!
//! Nothing here keeps a printer driver of its own: the operating system owns
//! the printer list, the paper sizes and the queue.  That is what lets the
//! same program print on any computer the person owns.

use std::path::Path;

/// One choice offered by a printer for duplex or paper source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrinterOptionChoice {
    pub value: String,
    pub label: String,
}

/// Optional duplex and paper-source capabilities reported by the print system.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrinterCapabilities {
    pub duplex_key: Option<String>,
    pub duplex_choices: Vec<PrinterOptionChoice>,
    pub source_key: Option<String>,
    pub source_choices: Vec<PrinterOptionChoice>,
}

/// Selected per-job printer options passed to `lp`/`lpr`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrintJobOptions {
    pub duplex: Option<(String, String)>,
    pub source: Option<(String, String)>,
}

/// One destination offered by the operating system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Printer {
    pub name: String,
    pub status: String,
    pub is_default: bool,
    pub capabilities: PrinterCapabilities,
}

#[allow(dead_code)]
fn friendly_duplex_label(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "none" | "one-sided" | "onesided" | "simplex" | "off" | "false" => "One-sided".to_string(),
        "duplexnotumble" | "two-sided-long-edge" | "longedge" | "long-edge" | "twosided" => {
            "Two-sided (long edge)".to_string()
        }
        "duplextumble" | "two-sided-short-edge" | "shortedge" | "short-edge" => {
            "Two-sided (short edge)".to_string()
        }
        other => other.replace(['_', '-'], " "),
    }
}

#[allow(dead_code)]
fn friendly_source_label(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    if lower == "auto" {
        return "Auto Select".to_string();
    }
    if lower == "manual" || lower == "manualfeed" || lower == "manual-feed" {
        return "Manual Feed".to_string();
    }
    if let Some(rest) = lower.strip_prefix("tray") {
        let num = rest.trim_start_matches(['-', '_', ' ']);
        if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
            return format!("Tray {num}");
        }
    }
    raw.trim().replace(['_', '-'], " ")
}

/// Parse `lpoptions -l` output into duplex and paper-source choices.
#[allow(dead_code)]
pub fn parse_lpoptions(text: &str) -> PrinterCapabilities {
    const DUPLEX_KEYS: &[&str] = &[
        "Duplex",
        "sides",
        "EFDuplex",
        "KMDuplex",
        "BRDuplex",
        "JCLDuplex",
        "CNDuplex",
    ];
    const SOURCE_KEYS: &[&str] = &["InputSlot", "MediaSource", "PaperSource", "EFInputSlot"];

    let mut caps = PrinterCapabilities::default();
    for line in text.lines() {
        let line = line.trim();
        let Some((lhs, rhs)) = line.split_once(':') else {
            continue;
        };
        let key = lhs.split('/').next().unwrap_or("").trim();
        let vals: Vec<String> = rhs
            .split_whitespace()
            .map(|v| v.trim_start_matches('*').to_string())
            .filter(|v| !v.is_empty())
            .collect();
        if vals.is_empty() {
            continue;
        }
        if caps.duplex_key.is_none()
            && DUPLEX_KEYS.iter().any(|k| k.eq_ignore_ascii_case(key))
            && vals.len() >= 2
        {
            caps.duplex_key = Some(key.to_string());
            caps.duplex_choices = vals
                .into_iter()
                .map(|v| {
                    let label = friendly_duplex_label(&v);
                    PrinterOptionChoice { value: v, label }
                })
                .collect();
        } else if caps.source_key.is_none()
            && SOURCE_KEYS.iter().any(|k| k.eq_ignore_ascii_case(key))
        {
            caps.source_key = Some(key.to_string());
            caps.source_choices = vals
                .into_iter()
                .map(|v| {
                    let label = friendly_source_label(&v);
                    PrinterOptionChoice { value: v, label }
                })
                .collect();
        }
    }
    caps
}

/// Ask the system which printers exist.  An empty list is normal on a
/// computer with no printer set up; the dialog then offers Save as PDF file.
pub fn list_printers() -> Vec<Printer> {
    #[cfg(unix)]
    {
        unix::list()
    }
    #[cfg(windows)]
    {
        windows::list()
    }
    #[cfg(not(any(unix, windows)))]
    {
        Vec::new()
    }
}

/// Send an already-formatted PDF to a named printer.
///
/// `pages` has already been applied to the PDF, so the spooler only receives
/// the pages the person asked for.  `copies` is clamped to 1..=99.
#[allow(dead_code)]
pub fn print_pdf(
    pdf: &Path,
    printer: &str,
    copies: u16,
    title: &str,
) -> Result<String, String> {
    print_pdf_with_options(pdf, printer, copies, title, &PrintJobOptions::default())
}

/// Send an already-formatted PDF to a named printer with optional duplex and
/// paper-source `-o` options.
pub fn print_pdf_with_options(
    pdf: &Path,
    printer: &str,
    copies: u16,
    title: &str,
    opts: &PrintJobOptions,
) -> Result<String, String> {
    if printer.trim().is_empty() {
        return Err("Choose a printer first".to_string());
    }
    let copies = copies.clamp(1, 99);

    #[cfg(unix)]
    {
        unix::print(pdf, printer, copies, title, opts)
    }
    #[cfg(windows)]
    {
        let _ = opts;
        windows::print(pdf, printer, copies, title)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (pdf, copies, title, opts);
        Err("Printing is not supported on this computer".to_string())
    }
}

/// Turn the page box ("1-3, 5" or "All") into a sorted list of 1-based page
/// numbers, or `None` when every page should print.
pub fn page_numbers(input: &str, total: usize) -> Result<Option<Vec<usize>>, String> {
    let compact: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() || compact.eq_ignore_ascii_case("all") {
        return Ok(None);
    }

    let total = total.max(1);
    let help = || format!("Use a page number or range from 1 to {total}, or All");
    let mut pages: Vec<usize> = Vec::new();

    for part in compact.split(',') {
        if part.is_empty() || part.matches('-').count() > 1 {
            return Err(help());
        }
        if let Some((a, b)) = part.split_once('-') {
            let start: usize = if a.is_empty() { 1 } else { a.parse().map_err(|_| help())? };
            let end: usize = if b.is_empty() {
                total
            } else {
                b.parse().map_err(|_| help())?
            };
            if start == 0 || end < start || end > total {
                return Err(help());
            }
            pages.extend(start..=end);
        } else {
            let page: usize = part.parse().map_err(|_| help())?;
            if page == 0 || page > total {
                return Err(help());
            }
            pages.push(page);
        }
    }

    pages.sort_unstable();
    pages.dedup();
    if pages.is_empty() {
        return Err(help());
    }
    Ok(Some(pages))
}

/// The command used for `lp`; `DOCPERFECT_LP` lets a test or an unusual
/// system point at a different spooler without changing the program.
#[cfg(unix)]
fn lp_program() -> std::ffi::OsString {
    std::env::var_os("DOCPERFECT_LP").unwrap_or_else(|| "lp".into())
}

#[cfg(unix)]
fn lpoptions_program() -> std::ffi::OsString {
    std::env::var_os("DOCPERFECT_LPOPTIONS").unwrap_or_else(|| "lpoptions".into())
}

#[cfg(unix)]
mod unix {
    use super::{lp_program, lpoptions_program, parse_lpoptions, PrintJobOptions, Printer, PrinterCapabilities};
    use std::path::Path;
    use std::process::Command;

    fn capabilities(printer: &str) -> PrinterCapabilities {
        let prog = lpoptions_program();
        let Ok(out) = Command::new(&prog).args(["-p", printer, "-l"]).output() else {
            return PrinterCapabilities::default();
        };
        if !out.status.success() {
            return PrinterCapabilities::default();
        }
        parse_lpoptions(&String::from_utf8_lossy(&out.stdout))
    }

    fn output(program: &str, args: &[&str]) -> Option<String> {
        let out = Command::new(program).args(args).output().ok()?;
        let mut text = String::from_utf8_lossy(&out.stdout).to_string();
        if text.trim().is_empty() {
            text = String::from_utf8_lossy(&out.stderr).to_string();
        }
        Some(text)
    }

    fn default_name() -> Option<String> {
        if let Some(text) = output("lpstat", &["-d"]) {
            if let Some((_, name)) = text.trim().split_once(':') {
                let name = name.trim();
                if !name.is_empty() {
                    return Some(name.to_string());
                }
            }
        }
        std::env::var("LPDEST")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                std::env::var("PRINTER")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
            })
    }

    pub fn list() -> Vec<Printer> {
        let default = default_name();
        let mut printers: Vec<Printer> = Vec::new();

        if let Some(text) = output("lpstat", &["-p"]) {
            for line in text.lines() {
                let Some(rest) = line.trim().strip_prefix("printer ") else {
                    continue;
                };
                let mut parts = rest.splitn(2, char::is_whitespace);
                let name = parts.next().unwrap_or("").trim();
                if name.is_empty() {
                    continue;
                }
                let raw = parts.next().unwrap_or("").trim();
                let mut status = raw.trim_start_matches("is ").to_string();
                if let Some(dot) = status.find('.') {
                    status.truncate(dot);
                }
                if status.is_empty() {
                    status = "ready".to_string();
                }
                printers.push(Printer {
                    name: name.to_string(),
                    status,
                    is_default: default.as_deref() == Some(name),
                    capabilities: capabilities(name),
                });
            }
        }

        // `lpstat -p` normally lists every configured printer, including a
        // paused one.  Only ask the shorter destination list when it found
        // nothing at all, because discovery can be slow on a network.
        if printers.is_empty() {
            if let Some(text) = output("lpstat", &["-e"]) {
                for name in text.lines().map(str::trim).filter(|s| !s.is_empty()) {
                    if !printers.iter().any(|p| p.name == name) {
                        printers.push(Printer {
                            name: name.to_string(),
                            status: "available".to_string(),
                            is_default: default.as_deref() == Some(name),
                            capabilities: capabilities(name),
                        });
                    }
                }
            }
        }

        printers.sort_by(|a, b| {
            b.is_default
                .cmp(&a.is_default)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        printers
    }

    fn clean_error(stdout: &str, stderr: &str) -> String {
        let text = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        let text = text
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("the print system refused the job")
            .trim()
            .trim_start_matches("lp: ")
            .to_string();
        format!("Could not print: {text}")
    }

    pub fn print(
        pdf: &Path,
        printer: &str,
        copies: u16,
        title: &str,
        opts: &PrintJobOptions,
    ) -> Result<String, String> {
        let lp = lp_program();
        let mut cmd = Command::new(&lp);
        cmd.arg("-d").arg(printer);
        if copies > 1 {
            cmd.arg("-n").arg(copies.to_string());
        }
        if !title.trim().is_empty() {
            cmd.arg("-t").arg(title.trim());
        }
        if let Some((k, v)) = &opts.duplex {
            cmd.arg("-o").arg(format!("{k}={v}"));
        }
        if let Some((k, v)) = &opts.source {
            cmd.arg("-o").arg(format!("{k}={v}"));
        }
        cmd.arg(pdf);

        match cmd.output() {
            Ok(out) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                let job = stdout
                    .lines()
                    .find(|line| line.contains("request id"))
                    .unwrap_or(stdout.trim())
                    .trim()
                    .to_string();
                Ok(job)
            }
            Ok(out) => Err(clean_error(
                &String::from_utf8_lossy(&out.stdout),
                &String::from_utf8_lossy(&out.stderr),
            )),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                // Some small systems install only the BSD-style command.
                let mut lpr = Command::new("lpr");
                lpr.arg("-P").arg(printer);
                if copies > 1 {
                    lpr.arg("-#").arg(copies.to_string());
                }
                if !title.trim().is_empty() {
                    lpr.arg("-T").arg(title.trim());
                }
                if let Some((k, v)) = &opts.duplex {
                    lpr.arg("-o").arg(format!("{k}={v}"));
                }
                if let Some((k, v)) = &opts.source {
                    lpr.arg("-o").arg(format!("{k}={v}"));
                }
                lpr.arg(pdf);
                match lpr.output() {
                    Ok(out) if out.status.success() => Ok(format!("Sent to {printer}")),
                    Ok(out) => Err(clean_error(
                        &String::from_utf8_lossy(&out.stdout),
                        &String::from_utf8_lossy(&out.stderr),
                    )),
                    Err(_) => Err(
                        "No print spooler was found. Install CUPS or use Save as PDF file."
                            .to_string(),
                    ),
                }
            }
            Err(err) => Err(format!("Could not start the print system: {err}")),
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::{Printer, PrinterCapabilities};
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn powershell(script: &str) -> Option<String> {
        let out = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let mut text = String::from_utf8_lossy(&out.stdout).to_string();
        if text.trim().is_empty() {
            text = String::from_utf8_lossy(&out.stderr).to_string();
        }
        Some(text)
    }

    fn quote(text: &str) -> String {
        format!("'{}'", text.replace('\'', "''"))
    }

    pub fn list() -> Vec<Printer> {
        let script = "Get-CimInstance Win32_Printer | ForEach-Object { \
                      [string]$_.Name + [char]31 + [string]$_.PrinterStatus + \
                      [char]31 + [string]$_.Default }";
        let Some(text) = powershell(script) else {
            return Vec::new();
        };
        let mut printers = Vec::new();
        for line in text.lines() {
            let mut fields = line.split('\u{1f}');
            let name = fields.next().unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            let status = match fields.next().unwrap_or("").trim() {
                "3" => "idle",
                "4" => "printing",
                "5" => "warming up",
                "6" => "stopped",
                "7" => "offline",
                _ => "ready",
            };
            let is_default = matches!(
                fields.next().unwrap_or("").trim(),
                "True" | "true" | "1"
            );
            printers.push(Printer {
                name: name.to_string(),
                status: status.to_string(),
                is_default,
                capabilities: PrinterCapabilities::default(),
            });
        }
        printers.sort_by(|a, b| {
            b.is_default
                .cmp(&a.is_default)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        printers
    }

    pub fn print(
        pdf: &Path,
        printer: &str,
        copies: u16,
        _title: &str,
    ) -> Result<String, String> {
        let pdf = pdf.to_string_lossy().replace('\\', "/");
        let start = format!(
            "Start-Process -FilePath {} -Verb PrintTo -ArgumentList ('\"' + {} + '\"') -ErrorAction Stop",
            quote(&pdf),
            quote(printer)
        );
        let script = format!(
            "$ErrorActionPreference='Stop'; for ($i = 0; $i -lt {copies}; $i++) {{ {start} }}"
        );
        match powershell(&script) {
            Some(text) if text.trim().is_empty() => Ok(format!("Sent to {printer}")),
            Some(text) => {
                let first = text
                    .lines()
                    .find(|line| !line.trim().is_empty())
                    .unwrap_or("the print system refused the job")
                    .trim()
                    .to_string();
                Err(format!(
                    "Could not print: {first} (a PDF program with a Print command is needed)"
                ))
            }
            None => Err("Could not start the Windows print system".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_range_all_forms() {
        assert_eq!(page_numbers("", 4).unwrap(), None);
        assert_eq!(page_numbers("  ", 4).unwrap(), None);
        assert_eq!(page_numbers("all", 4).unwrap(), None);
        assert_eq!(page_numbers("1", 4).unwrap(), Some(vec![1]));
        assert_eq!(page_numbers("3,1-2", 4).unwrap(), Some(vec![1, 2, 3]));
        assert_eq!(page_numbers("2-2", 4).unwrap(), Some(vec![2]));
        assert_eq!(page_numbers("2-", 4).unwrap(), Some(vec![2, 3, 4]));
        assert_eq!(page_numbers("-2", 4).unwrap(), Some(vec![1, 2]));
    }

    #[test]
    fn page_range_rejects_bad_input() {
        assert!(page_numbers("0", 4).is_err());
        assert!(page_numbers("5", 4).is_err());
        assert!(page_numbers("3-1", 4).is_err());
        assert!(page_numbers("one", 4).is_err());
        assert!(page_numbers("1,,2", 4).is_err());
        assert!(page_numbers("1-2-3", 4).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn sends_the_pdf_to_the_chosen_printer() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!(
            "docperfect-print-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let log = dir.join("args.txt");
        let script = dir.join("fake-lp");
        fs::write(
            &script,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\necho 'request id is TEST-1 (1 file(s))'\n",
                log.display()
            ),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();

        let pdf = dir.join("job.pdf");
        fs::write(&pdf, b"%PDF-1.4\n").unwrap();
        std::env::set_var("DOCPERFECT_LP", &script);
        let result = print_pdf(&pdf, "Office Printer", 3, "My Document");
        std::env::remove_var("DOCPERFECT_LP");

        assert!(result.is_ok(), "print failed: {result:?}");
        let args = fs::read_to_string(&log).unwrap();
        assert!(args.contains("-d\nOffice Printer\n"), "{args}");
        assert!(args.contains("-n\n3\n"), "{args}");
        assert!(args.contains("-t\nMy Document\n"), "{args}");
        assert!(args.trim_end().ends_with(&pdf.to_string_lossy().to_string()));

        // With duplex and paper-source options.
        let opts = PrintJobOptions {
            duplex: Some(("Duplex".into(), "DuplexNoTumble".into())),
            source: Some(("InputSlot".into(), "tray1".into())),
        };
        std::env::set_var("DOCPERFECT_LP", &script);
        let result2 = print_pdf_with_options(&pdf, "Office Printer", 1, "My Document", &opts);
        std::env::remove_var("DOCPERFECT_LP");
        assert!(result2.is_ok(), "print with options failed: {result2:?}");
        let args2 = fs::read_to_string(&log).unwrap();
        assert!(args2.contains("-o\nDuplex=DuplexNoTumble\n"), "{args2}");
        assert!(args2.contains("-o\nInputSlot=tray1\n"), "{args2}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_lpoptions_handles_simplex_and_duplex() {
        let hp = "PageSize/Media Size: *Letter A4 Legal\nInputSlot/Media Source: Manual *tray1\n";
        let caps_hp = parse_lpoptions(hp);
        assert!(caps_hp.duplex_key.is_none());
        assert_eq!(caps_hp.source_key.as_deref(), Some("InputSlot"));
        assert_eq!(caps_hp.source_choices.len(), 2);
        assert_eq!(caps_hp.source_choices[0].label, "Manual Feed");
        assert_eq!(caps_hp.source_choices[1].label, "Tray 1");

        let duplex = "Duplex/Double-Sided Printing: *None DuplexNoTumble DuplexTumble\nMediaSource/Tray: Auto tray1 tray2\n";
        let caps_dup = parse_lpoptions(duplex);
        assert_eq!(caps_dup.duplex_key.as_deref(), Some("Duplex"));
        assert_eq!(caps_dup.duplex_choices.len(), 3);
        assert_eq!(caps_dup.duplex_choices[0].label, "One-sided");
        assert_eq!(caps_dup.duplex_choices[1].label, "Two-sided (long edge)");
        assert_eq!(caps_dup.duplex_choices[2].label, "Two-sided (short edge)");
        assert_eq!(caps_dup.source_key.as_deref(), Some("MediaSource"));
        assert_eq!(caps_dup.source_choices[0].label, "Auto Select");
    }
}