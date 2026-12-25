use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    /// Index into the project's source-file list. Single-file parses use 0.
    pub file: u32,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Span {
            start,
            end,
            file: 0,
        }
    }

    pub fn join(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
            file: self.file,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SourceFile {
    pub path: String,
    pub source: String,
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub code: &'static str,
    pub message: String,
    pub span: Span,
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn new(code: &'static str, message: impl Into<String>, span: Span) -> Self {
        Diagnostic {
            code,
            message: message.into(),
            span,
            help: None,
        }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }
}

/// Returns (line, column), both 1-based. `column` counts Unicode scalar values.
pub fn line_col(source: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(source.len());
    let before = &source[..offset];
    let line = before.bytes().filter(|b| *b == b'\n').count() + 1;
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let col = source[line_start..offset].chars().count() + 1;
    (line, col)
}

pub fn line_of(source: &str, offset: usize) -> usize {
    line_col(source, offset).0
}

fn line_bounds(source: &str, line_no: usize) -> (usize, usize) {
    let mut start = 0usize;
    let mut current = 1usize;
    for (i, b) in source.bytes().enumerate() {
        if current == line_no {
            if b == b'\n' {
                return (start, i);
            }
            continue;
        }
        if b == b'\n' {
            current += 1;
            start = i + 1;
        }
    }
    (start, source.len())
}

pub fn render_pretty(file: &str, source: &str, diag: &Diagnostic) -> String {
    let (line, col) = line_col(source, diag.span.start);
    let (_, end_col_raw) = line_col(source, diag.span.end.max(diag.span.start));
    let (line_start, line_end) = line_bounds(source, line);
    let line_text = source[line_start..line_end].trim_end_matches('\r');
    let end_col = if diag.span.end <= line_start + (line_end - line_start) {
        end_col_raw.max(col + 1)
    } else {
        line_text.chars().count() + 1
    };
    let width = end_col.saturating_sub(col).max(1);
    let line_no = line.to_string();
    let pad = " ".repeat(line_no.len());

    let mut out = String::new();
    let _ = writeln!(out, "error[{}]: {}", diag.code, diag.message);
    let _ = writeln!(out, "{}--> {}:{}:{}", pad, file, line, col);
    let _ = writeln!(out, "{} |", pad);
    let _ = writeln!(out, "{} | {}", line_no, line_text);
    let _ = writeln!(out, "{} | {}{}", pad, " ".repeat(col - 1), "^".repeat(width));
    if let Some(help) = &diag.help {
        let _ = writeln!(out, "{} = help: {}", pad, help);
    }
    out
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

pub fn render_json_diags(file: &str, source: &str, diags: &[Diagnostic]) -> String {
    let mut out = String::from("[");
    for (i, d) in diags.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let (line, col) = line_col(source, d.span.start);
        let help = match &d.help {
            Some(h) => format!("\"{}\"", json_escape(h)),
            None => "null".to_string(),
        };
        let _ = write!(
            out,
            "{{\"code\":\"{}\",\"severity\":\"error\",\"message\":\"{}\",\"file\":\"{}\",\"line\":{},\"column\":{},\"start\":{},\"end\":{},\"help\":{}}}",
            json_escape(d.code),
            json_escape(&d.message),
            json_escape(file),
            line,
            col,
            d.span.start,
            d.span.end,
            help
        );
    }
    out.push(']');
    out
}
