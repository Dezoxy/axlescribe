//! Shared CSV records with physical line and quote diagnostics.

use csv::{Reader, ReaderBuilder, StringRecord};

pub(crate) struct Records<'a> {
    reader: Reader<&'a [u8]>,
    bytes: &'a [u8],
    line: usize,
}

pub(crate) struct RecordStart {
    pub(crate) line: usize,
    pub(crate) blank_lines: usize,
    pub(crate) valid_quotes: bool,
    pub(crate) trailing_delimiter: bool,
}

impl<'a> Records<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self {
            reader: ReaderBuilder::new()
                .has_headers(false)
                .flexible(true)
                .from_reader(bytes),
            bytes,
            line: 1,
        }
    }

    pub(crate) fn read(&mut self, row: &mut StringRecord) -> Result<Option<RecordStart>, String> {
        let begin = self.reader.position().byte() as usize;
        if !self
            .reader
            .read_record(row)
            .map_err(|error| error.to_string())?
        {
            return Ok(None);
        }
        let end = self.reader.position().byte() as usize;
        // The CSV reader skips empty lines and can leave the LF of CRLF for
        // the next call. Use raw offsets so both cases preserve physical lines.
        let raw = &self.bytes[begin..end];
        let leading = raw.iter().take_while(|&&byte| is_newline(byte)).count();
        let body = &raw[leading..];
        let end_of_body = body
            .iter()
            .rposition(|&byte| !is_newline(byte))
            .map_or(0, |index| index + 1);
        let trimmed = &body[..end_of_body];
        let blank_lines = self.newlines(begin, begin + leading);
        let line = self.line + blank_lines;
        self.line += self.newlines(begin, end);
        Ok(Some(RecordStart {
            line,
            blank_lines,
            valid_quotes: valid_quotes(trimmed),
            trailing_delimiter: trimmed.ends_with(b","),
        }))
    }

    fn newlines(&self, begin: usize, end: usize) -> usize {
        (begin..end)
            .filter(|&i| {
                self.bytes[i] == b'\r'
                    || (self.bytes[i] == b'\n' && (i == 0 || self.bytes[i - 1] != b'\r'))
            })
            .count()
    }

    pub(crate) fn required(
        &mut self,
        row: &mut StringRecord,
        label: &str,
    ) -> Result<RecordStart, String> {
        match self.read(row)? {
            Some(record) if record.valid_quotes => Ok(record),
            Some(record) => Err(format!(
                "line {}: malformed CSV quoting in {label}",
                record.line
            )),
            None => Err(format!("missing {label}")),
        }
    }
}

fn is_newline(byte: u8) -> bool {
    matches!(byte, b'\r' | b'\n')
}

/// The CSV reader decodes cells but accepts malformed quoting. Check only
/// the quote boundaries in the raw record, without decoding fields again.
fn valid_quotes(record: &[u8]) -> bool {
    let mut bytes = record.iter().copied().peekable();
    let mut at_field_start = true;
    while let Some(byte) = bytes.next() {
        match byte {
            b'"' if at_field_start => loop {
                match bytes.next() {
                    Some(b'"') if bytes.next_if_eq(&b'"').is_some() => {}
                    Some(b'"') if bytes.peek().is_none() || bytes.peek() == Some(&b',') => break,
                    Some(b'"') | None => return false,
                    Some(_) => {}
                }
            },
            b'"' | b'\r' | b'\n' => return false,
            _ => {}
        }
        at_field_start = byte == b',';
    }
    true
}
