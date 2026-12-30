use crate::{json::Value, number};
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{self, Write};

pub fn serialize(value: &Value<'_>, indent: usize, output: &mut impl Write) -> io::Result<()> {
    Encoder {
        output,
        indent,
        started: false,
    }
    .value(value, None, 0, false)
}

struct Encoder<'w, W> {
    output: &'w mut W,
    indent: usize,
    started: bool,
}

impl<W: Write> Encoder<'_, W> {
    fn line(&mut self, depth: usize, item: bool) -> io::Result<()> {
        if self.started {
            self.output.write_all(b"\n")?;
        }
        self.started = true;
        let spaces = [b' '; 256];
        for _ in 0..depth {
            self.output.write_all(&spaces[..self.indent])?;
        }
        if item {
            self.output.write_all(b"-")?;
        }
        Ok(())
    }

    fn prefix(&mut self, key: Option<&str>, depth: usize, item: bool) -> io::Result<()> {
        self.line(depth, item)?;
        if item {
            self.output.write_all(b" ")?;
        }
        if let Some(key) = key {
            write_key(self.output, key)?;
        }
        Ok(())
    }

    fn value(
        &mut self,
        value: &Value<'_>,
        key: Option<&str>,
        depth: usize,
        item: bool,
    ) -> io::Result<()> {
        let child_depth = depth + 1 + usize::from(item && key.is_some());
        match value {
            Value::Object(members) => {
                if key.is_some() {
                    self.prefix(key, depth, item)?;
                    self.output.write_all(b":")?;
                    for (k, v) in members {
                        self.value(v, Some(k), child_depth, false)?;
                    }
                } else if item {
                    if members.is_empty() {
                        self.line(depth, true)?;
                    }
                    for (index, (k, v)) in members.iter().enumerate() {
                        self.value(
                            v,
                            Some(k),
                            if index == 0 { depth } else { depth + 1 },
                            index == 0,
                        )?;
                    }
                } else {
                    for (k, v) in members {
                        self.value(v, Some(k), depth, false)?;
                    }
                }
            }
            Value::Array(values) => {
                self.prefix(key, depth, item)?;
                if values.is_empty() {
                    self.output.write_all(if key.is_some() {
                        b": []"
                    } else if item {
                        b"[0]:"
                    } else {
                        b"[]"
                    })?;
                } else {
                    write!(self.output, "[{}]", values.len())?;
                    if values.iter().all(Value::primitive) {
                        self.output.write_all(b": ")?;
                        for (index, value) in values.iter().enumerate() {
                            if index > 0 {
                                self.output.write_all(b",")?;
                            }
                            write_primitive(self.output, value, false)?;
                        }
                    } else if (!item || key.is_some()) && table(values) {
                        self.header(&values[0])?;
                        self.output.write_all(b":")?;
                        for value in values {
                            self.line(child_depth, false)?;
                            let mut first = true;
                            self.row(&values[0], value, &mut first)?;
                        }
                    } else {
                        self.output.write_all(b":")?;
                        for value in values {
                            self.value(value, None, child_depth, true)?;
                        }
                    }
                }
            }
            _ => {
                self.prefix(key, depth, item)?;
                if key.is_some() {
                    self.output.write_all(b": ")?;
                }
                write_primitive(self.output, value, key.is_none() && !item)?;
            }
        }
        Ok(())
    }

    fn header(&mut self, template: &Value<'_>) -> io::Result<()> {
        if let Value::Object(members) = template {
            self.output.write_all(b"{")?;
            for (index, (key, value)) in members.iter().enumerate() {
                if index > 0 {
                    self.output.write_all(b",")?;
                }
                write_key(self.output, key)?;
                if matches!(value, Value::Object(_)) {
                    self.header(value)?;
                }
            }
            self.output.write_all(b"}")?;
        }
        Ok(())
    }

    fn row(&mut self, template: &Value<'_>, value: &Value<'_>, first: &mut bool) -> io::Result<()> {
        if let (Value::Object(members), Value::Object(row)) = (template, value) {
            let mut lookup = Lookup::new(row);
            for (position, (key, field)) in members.iter().enumerate() {
                self.row(field, lookup.get(position, key).unwrap(), first)?;
            }
        } else {
            if !*first {
                self.output.write_all(b",")?;
            }
            *first = false;
            write_primitive(self.output, value, false)?;
        }
        Ok(())
    }
}

/// Finds members of one object by name without rescanning it for every column.
///
/// Rows usually share the template's member order, so the same position is tried
/// first. The hash index is built only when the order differs, and is only used
/// for lookups, so it cannot affect output order.
struct Lookup<'v, 'a> {
    members: &'v [(Cow<'a, str>, Value<'a>)],
    index: Option<HashMap<&'v str, &'v Value<'a>>>,
}

impl<'v, 'a> Lookup<'v, 'a> {
    fn new(members: &'v [(Cow<'a, str>, Value<'a>)]) -> Self {
        Self {
            members,
            index: None,
        }
    }

    fn get(&mut self, position: usize, key: &str) -> Option<&'v Value<'a>> {
        if let Some((name, value)) = self.members.get(position)
            && name == key
        {
            return Some(value);
        }
        let members = self.members;
        self.index
            .get_or_insert_with(|| members.iter().map(|(k, v)| (k.as_ref(), v)).collect())
            .get(key)
            .copied()
    }
}

fn table(values: &[Value<'_>]) -> bool {
    matches!(values.first(), Some(Value::Object(members)) if !members.is_empty())
        && values.iter().all(|value| uniform(&values[0], value))
}

fn uniform(template: &Value<'_>, value: &Value<'_>) -> bool {
    match (template, value) {
        (Value::Object(left), Value::Object(right)) => {
            let mut lookup = Lookup::new(right);
            !left.is_empty()
                && left.len() == right.len()
                && left.iter().enumerate().all(|(position, (k, v))| {
                    lookup
                        .get(position, k)
                        .is_some_and(|other| uniform(v, other))
                })
        }
        _ => template.primitive() && value.primitive(),
    }
}

fn write_primitive(output: &mut impl Write, value: &Value<'_>, root: bool) -> io::Result<()> {
    match value {
        Value::Null => output.write_all(b"null"),
        Value::Bool(true) => output.write_all(b"true"),
        Value::Bool(false) => output.write_all(b"false"),
        Value::Number(raw) => output.write_all(number::canonical(raw).as_bytes()),
        Value::String(text) => {
            let quote = text.is_empty()
                || matches!(text.as_ref(), "true" | "false" | "null")
                || text.starts_with([' ', '\t', '-', '#'])
                || text.ends_with([' ', '\t'])
                || (root && text.starts_with('\u{feff}'))
                || numeric_like(text)
                || text.chars().any(|c| {
                    c <= '\u{1f}' || matches!(c, ':' | '"' | '\\' | '[' | ']' | '{' | '}' | ',')
                });
            if quote {
                write_quoted(output, text)
            } else {
                output.write_all(text.as_bytes())
            }
        }
        _ => unreachable!(),
    }
}

fn write_key(output: &mut impl Write, key: &str) -> io::Result<()> {
    let mut bytes = key.bytes();
    let valid = bytes
        .next()
        .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'));
    if valid {
        output.write_all(key.as_bytes())
    } else {
        write_quoted(output, key)
    }
}

fn write_quoted(output: &mut impl Write, text: &str) -> io::Result<()> {
    output.write_all(b"\"")?;
    let mut segment = 0;
    for (index, ch) in text.char_indices() {
        if ch <= '\u{1f}' || matches!(ch, '"' | '\\') {
            output.write_all(&text.as_bytes()[segment..index])?;
            match ch {
                '"' => output.write_all(b"\\\"")?,
                '\\' => output.write_all(b"\\\\")?,
                '\n' => output.write_all(b"\\n")?,
                '\r' => output.write_all(b"\\r")?,
                '\t' => output.write_all(b"\\t")?,
                _ => write!(output, "\\u{:04x}", ch as u32)?,
            }
            segment = index + ch.len_utf8();
        }
    }
    output.write_all(&text.as_bytes()[segment..])?;
    output.write_all(b"\"")
}

fn numeric_like(text: &str) -> bool {
    fn digits(bytes: &[u8], pos: &mut usize) -> bool {
        let start = *pos;
        while bytes.get(*pos).is_some_and(u8::is_ascii_digit) {
            *pos += 1;
        }
        *pos > start
    }
    let bytes = text.as_bytes();
    let mut pos = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    if !digits(bytes, &mut pos) {
        return false;
    }
    if bytes.get(pos) == Some(&b'.') {
        pos += 1;
        if !digits(bytes, &mut pos) {
            return false;
        }
    }
    if matches!(bytes.get(pos), Some(b'e' | b'E')) {
        pos += 1;
        if matches!(bytes.get(pos), Some(b'+' | b'-')) {
            pos += 1;
        }
        if !digits(bytes, &mut pos) {
            return false;
        }
    }
    pos == bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ShortWriter {
        bytes: Vec<u8>,
        fail_after: usize,
    }
    impl Write for ShortWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.bytes.len() >= self.fail_after {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            let n = bytes.len().min(1);
            self.bytes.extend_from_slice(&bytes[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn short_writes_are_retried_and_late_failures_are_propagated() {
        let value = crate::json::parse("[1,2]").unwrap();
        let mut writer = ShortWriter {
            bytes: Vec::new(),
            fail_after: usize::MAX,
        };
        serialize(&value, 2, &mut writer).unwrap();
        assert_eq!(writer.bytes, b"[2]: 1,2");
        let mut writer = ShortWriter {
            bytes: Vec::new(),
            fail_after: 3,
        };
        assert_eq!(
            serialize(&value, 2, &mut writer).unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        assert_eq!(writer.bytes, b"[2]");
    }
}
