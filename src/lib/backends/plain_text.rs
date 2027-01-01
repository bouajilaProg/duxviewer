use anyhow::{Context, Result, ensure};
use std::{fmt::Write, fs::File, io::Read, path::Path};

const TEXT_BYTES: usize = 256 * 1024;
const BINARY_BYTES: usize = 4096;

pub struct PlainText {
    pub contents: String,
    pub truncated: bool,
}

fn read_prefix(path: &Path, limit: usize) -> Result<(Vec<u8>, bool)> {
    ensure!(path.metadata()?.is_file(), "Expected a regular file");
    let mut bytes = Vec::new();
    File::open(path)
        .context("Cannot open file for reading")?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    let truncated = bytes.len() > limit;
    bytes.truncate(limit);
    Ok((bytes, truncated))
}

fn text_character(ch: char) -> bool {
    !ch.is_control() || matches!(ch, '\t' | '\n' | '\r' | '\x0c')
}

fn decode(bytes: &[u8], truncated: bool, lossy: bool) -> Result<String> {
    if let Some((bytes, big_endian)) = bytes
        .strip_prefix(b"\xff\xfe")
        .map(|b| (b, false))
        .or_else(|| bytes.strip_prefix(b"\xfe\xff").map(|b| (b, true)))
    {
        let (units_bytes, remainder) = bytes.as_chunks::<2>();
        let mut units: Vec<_> = units_bytes
            .iter()
            .map(|pair| {
                if big_endian {
                    u16::from_be_bytes(*pair)
                } else {
                    u16::from_le_bytes(*pair)
                }
            })
            .collect();
        if truncated && units.last().is_some_and(|u| (0xd800..=0xdbff).contains(u)) {
            units.pop();
        }
        if lossy {
            let mut text = String::from_utf16_lossy(&units);
            if !truncated && !remainder.is_empty() {
                text.push(char::REPLACEMENT_CHARACTER);
            }
            return Ok(text);
        }
        ensure!(
            truncated || bytes.len() % 2 == 0,
            "Incomplete UTF-16 code unit"
        );
        return Ok(String::from_utf16(&units)?);
    }

    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(text.to_owned()),
        Err(error) if truncated && error.error_len().is_none() => {
            Ok(std::str::from_utf8(&bytes[..error.valid_up_to()])?.to_owned())
        }
        Err(_) if lossy => Ok(String::from_utf8_lossy(bytes).into_owned()),
        Err(error) => Err(error).context("File is not readable Unicode text"),
    }
}

impl PlainText {
    pub fn open(path: &Path) -> Result<Self> {
        let (bytes, truncated) = read_prefix(path, TEXT_BYTES)?;
        ensure!(
            !bytes.starts_with(b"%PDF-") && !bytes.starts_with(b"PK\x03\x04"),
            "File has a binary document header"
        );
        let contents = decode(&bytes, truncated, false)?;
        ensure!(
            contents.chars().all(text_character),
            "File contains binary data"
        );
        Ok(Self {
            contents,
            truncated,
        })
    }

    pub fn open_explicit(path: &Path) -> Result<Self> {
        let (bytes, truncated) = read_prefix(path, TEXT_BYTES)?;
        let contents = decode(&bytes, truncated, true)?
            .chars()
            .map(|ch| {
                if text_character(ch) {
                    ch
                } else {
                    char::REPLACEMENT_CHARACTER
                }
            })
            .collect();
        Ok(Self {
            contents,
            truncated,
        })
    }

    pub fn open_binary(path: &Path) -> Result<Self> {
        let (bytes, truncated) = read_prefix(path, BINARY_BYTES)?;
        let mut contents = String::new();
        for (row, chunk) in bytes.chunks(16).enumerate() {
            write!(contents, "{:08x}  ", row * 16)?;
            for byte in chunk {
                write!(contents, "{byte:02x} ")?;
            }
            for _ in chunk.len()..16 {
                contents.push_str("   ");
            }
            contents.push_str(" |");
            for &byte in chunk {
                contents.push(if byte.is_ascii_graphic() || byte == b' ' {
                    char::from(byte)
                } else {
                    '.'
                });
            }
            contents.push_str("|\n");
        }
        Ok(Self {
            contents,
            truncated,
        })
    }
}
