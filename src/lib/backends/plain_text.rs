use anyhow::{Context, Result, ensure};
use std::{fs::File, io::Read, path::Path};

const PREVIEW_BYTES: u64 = 256 * 1024;

pub struct PlainText {
    pub contents: String,
    pub truncated: bool,
}

impl PlainText {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).context("Cannot open file for reading")?;
        ensure!(file.metadata()?.is_file(), "Expected a regular file");
        let mut bytes = Vec::new();
        file.take(PREVIEW_BYTES + 1).read_to_end(&mut bytes)?;
        ensure!(
            !bytes.starts_with(b"%PDF-") && !bytes.starts_with(b"PK\x03\x04"),
            "File has a binary document header"
        );
        let truncated = bytes.len() as u64 > PREVIEW_BYTES;
        bytes.truncate(PREVIEW_BYTES as usize);
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        let text = match std::str::from_utf8(bytes) {
            Ok(text) => text,
            Err(error) if truncated && error.error_len().is_none() => {
                std::str::from_utf8(&bytes[..error.valid_up_to()])?
            }
            Err(error) => return Err(error).context("File is not UTF-8 text"),
        };
        ensure!(
            !text
                .chars()
                .any(|ch| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r' | '\x0c')),
            "File contains binary data"
        );
        Ok(Self {
            contents: text.to_owned(),
            truncated,
        })
    }
}
