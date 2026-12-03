mod json;
mod number;
mod serialize;
mod transform;

use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub struct Error {
    pub code: u8,
    pub message: String,
}

impl Error {
    pub fn new(code: u8, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug)]
pub struct Options {
    root: Option<Vec<String>>,
    fields: Option<Vec<String>>,
    indent: usize,
}

impl Options {
    pub fn new(root: Option<&str>, fields: Option<&str>, indent: usize) -> Result<Self, Error> {
        if !(1..=256).contains(&indent) {
            return Err(Error::new(1, "indent must be an integer from 1 to 256"));
        }
        Ok(Self {
            root: root
                .map(transform::path_tokens)
                .transpose()
                .map_err(|e| Error::new(1, e))?,
            fields: fields
                .map(transform::fields)
                .transpose()
                .map_err(|e| Error::new(1, e))?,
            indent,
        })
    }
}

#[derive(Debug)]
pub struct Metrics {
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub elapsed: Duration,
}

pub fn convert(
    input: &mut impl Read,
    output: &mut impl Write,
    options: &Options,
) -> Result<Metrics, Error> {
    let start = Instant::now();
    let mut bytes = Vec::new();
    input
        .read_to_end(&mut bytes)
        .map_err(|e| Error::new(1, format!("input read failed: {e}")))?;
    let text =
        std::str::from_utf8(&bytes).map_err(|e| Error::new(2, format!("invalid UTF-8: {e}")))?;
    let mut value = json::parse(text).map_err(|e| Error::new(2, e))?;
    if let Some(tokens) = &options.root {
        value = transform::select_owned(value, tokens).map_err(|e| Error::new(3, e))?;
    }
    if let Some(fields) = &options.fields {
        transform::project(&mut value, fields);
    }
    let mut writer = CountingWriter {
        inner: output,
        bytes: 0,
    };
    serialize::serialize(&value, options.indent, &mut writer)
        .and_then(|()| writer.flush())
        .map_err(|e| Error::new(4, format!("stdout write failed: {e}")))?;
    Ok(Metrics {
        input_bytes: bytes.len(),
        output_bytes: writer.bytes,
        elapsed: start.elapsed(),
    })
}

struct CountingWriter<W> {
    inner: W,
    bytes: usize,
}
impl<W: Write> Write for CountingWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(bytes)?;
        self.bytes += n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

pub fn stats(metrics: &Metrics) -> String {
    let input = metrics.input_bytes as u128;
    let output = metrics.output_bytes as u128;
    let hundredths = (output.abs_diff(input) * 10000 + input / 2)
        .checked_div(input)
        .unwrap_or(0);
    let sign = if output < input && hundredths != 0 {
        "-"
    } else {
        ""
    };
    let percent = format!("{sign}{}.{:02}%", hundredths / 100, hundredths % 100);
    format!(
        "[toonify::stats]\n  Raw Bytes:       {} B -> {} B ({percent})\n  Est. Tokens:     {} -> {} ({percent}) [heuristic: ~4 bytes/token]\n  Elapsed Time:    {:.2} ms\n",
        grouped(metrics.input_bytes),
        grouped(metrics.output_bytes),
        grouped(metrics.input_bytes / 4),
        grouped(metrics.output_bytes / 4),
        metrics.elapsed.as_secs_f64() * 1000.0,
    )
}

fn grouped(value: usize) -> String {
    let text = value.to_string();
    let mut out = String::new();
    for (index, ch) in text.chars().enumerate() {
        if index > 0 && (text.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_errors_precede_parsing_and_never_emit_output() {
        struct FailingReader;
        impl Read for FailingReader {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::ErrorKind::PermissionDenied.into())
            }
        }
        let mut output = Vec::new();
        let error = convert(
            &mut FailingReader,
            &mut output,
            &Options::new(None, None, 2).unwrap(),
        )
        .unwrap_err();
        assert_eq!(error.code, 1);
        assert!(output.is_empty());
    }

    #[test]
    fn a_flush_failure_is_an_output_error_even_after_all_bytes_were_written() {
        struct FailingFlush;
        impl Write for FailingFlush {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }
        assert_eq!(
            convert(
                &mut &b"true"[..],
                &mut FailingFlush,
                &Options::new(None, None, 2).unwrap()
            )
            .unwrap_err()
            .code,
            4
        );
    }

    #[test]
    fn stats_use_grouping_and_exact_half_away_from_zero_percentage_rounding() {
        let metrics = Metrics {
            input_bytes: 12450,
            output_bytes: 4820,
            elapsed: Duration::from_micros(1420),
        };
        assert_eq!(
            stats(&metrics),
            "[toonify::stats]\n  Raw Bytes:       12,450 B -> 4,820 B (-61.29%)\n  Est. Tokens:     3,112 -> 1,205 (-61.29%) [heuristic: ~4 bytes/token]\n  Elapsed Time:    1.42 ms\n"
        );
        let metrics = Metrics {
            input_bytes: 20000,
            output_bytes: 19999,
            elapsed: Duration::ZERO,
        };
        assert!(stats(&metrics).contains("(-0.01%)"));
    }
}
