//! Standalone, printable workshop view of one diagnostic report.

use std::fmt::{self, Write};

use crate::report::DiagnosticReport;

const HEADER: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>Workshop report</title>
<style>
body { max-width: 56rem; margin: 2rem auto; padding: 0 1rem; color: #17212b; font: 1rem/1.5 system-ui, sans-serif; }
h1, h2 { line-height: 1.2; }
.workshop { overflow-wrap: anywhere; font-weight: 600; }
pre { white-space: pre-wrap; overflow-wrap: anywhere; font: .9rem/1.5 ui-monospace, monospace; }
.controller { border-top: 1px solid #aeb8bf; padding: .5rem 0; break-inside: avoid; }
@page { margin: 15mm; }
@media print {
    body { max-width: none; margin: 0; padding: 0; color: #000; }
    h1, h2 { break-after: avoid; }
    pre { font-size: 9pt; }
}
</style>
</head>
<body>
<main>
<h1>Workshop report</h1>
"#;

/// Render a standalone HTML document using the report's visible diagnostic detail.
pub fn render<'a>(
    report: &'a DiagnosticReport,
    workshop_name: Option<&'a str>,
) -> impl fmt::Display + 'a {
    WorkshopReport {
        report,
        workshop_name,
    }
}

struct WorkshopReport<'a> {
    report: &'a DiagnosticReport,
    workshop_name: Option<&'a str>,
}

impl fmt::Display for WorkshopReport<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let report = self.report;
        out.write_str(HEADER)?;
        if let Some(name) = self.workshop_name {
            writeln!(out, "<p class=\"workshop\">{}</p>", Escaped(name))?;
        }
        writeln!(out, "<pre>{}</pre>", Escaped(Overview(report)))?;
        out.write_str("<h2>Observed controllers</h2>\n")?;
        if report.controllers.is_empty() {
            out.write_str("<p>No controller observations in this report.</p>\n")?;
        }
        for controller in &report.controllers {
            writeln!(
                out,
                "<div class=\"controller\"><pre>{}</pre></div>",
                Escaped(controller)
            )?;
        }
        out.write_str("</main>\n</body>\n</html>\n")
    }
}

struct Overview<'a>(&'a DiagnosticReport);

impl fmt::Display for Overview<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let report = self.0;
        report.write_status(out)?;
        report.write_identifiers(out)?;
        if !report.planned_addresses.is_empty() {
            writeln!(out, "Scan list: {}", report.planned_addresses.join(" "))?;
        }
        report.write_warnings(out)
    }
}

struct Escaped<T>(T);

impl<T: fmt::Display> fmt::Display for Escaped<T> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(HtmlText(out), "{}", self.0)
    }
}

struct HtmlText<'a, 'b>(&'a mut fmt::Formatter<'b>);

impl Write for HtmlText<'_, '_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let mut start = 0;
        for (index, ch) in text.char_indices() {
            let entity = match ch {
                '&' => "&amp;",
                '<' => "&lt;",
                '>' => "&gt;",
                '"' => "&quot;",
                '\'' => "&#39;",
                _ => continue,
            };
            self.0.write_str(&text[start..index])?;
            self.0.write_str(entity)?;
            start = index + ch.len_utf8();
        }
        self.0.write_str(&text[start..])
    }
}
