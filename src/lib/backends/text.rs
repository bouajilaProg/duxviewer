use anyhow::{Context, Result, ensure};
use markdown::{ParseOptions, mdast::Node};
use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    ops::Range,
    path::Path,
};

const PAGE_BYTES: usize = 128 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFormat {
    Markdown,
    PlainText,
}

impl TextFormat {
    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "md" | "markdown" => Some(Self::Markdown),
            "txt" => Some(Self::PlainText),
            _ => None,
        }
    }
}

pub struct TextDocument {
    file: BufReader<File>,
    pages: Vec<Range<u64>>,
    pub byte_len: u64,
    pub preview: Option<String>,
}

impl TextDocument {
    pub fn open(path: &Path, format: TextFormat) -> Result<Self> {
        ensure!(
            path.is_file(),
            "Text file is missing or is not a regular file"
        );
        let mut file = BufReader::new(File::open(path).context("Cannot open text file")?);
        let end = file.get_ref().metadata()?.len();
        let mut buffer = Vec::with_capacity(PAGE_BYTES);
        file.by_ref().take(3).read_to_end(&mut buffer)?;
        let start = if buffer == [0xef, 0xbb, 0xbf] { 3 } else { 0 };
        let mut offset = start;
        let mut pages = Vec::new();
        while offset < end {
            buffer.clear();
            file.seek(SeekFrom::Start(offset))?;
            let count = PAGE_BYTES.min((end - offset).try_into().unwrap_or(usize::MAX));
            file.by_ref().take(count as u64).read_to_end(&mut buffer)?;
            ensure!(buffer.len() == count, "Text file changed while opening");
            let chunk = match std::str::from_utf8(&buffer) {
                Ok(text) => text,
                Err(error) if error.error_len().is_none() && offset + (count as u64) < end => {
                    std::str::from_utf8(&buffer[..error.valid_up_to()])?
                }
                Err(error) => return Err(error).context("Text files must be encoded as UTF-8"),
            };
            ensure!(
                !chunk.contains('\0'),
                "Text files must not contain NUL characters"
            );
            let used = if offset + (count as u64) == end {
                chunk.len()
            } else if let Some(newline) = chunk.rfind('\n').filter(|&i| i >= PAGE_BYTES / 2) {
                newline + 1
            } else {
                chunk.strip_suffix('\r').unwrap_or(chunk).len()
            };
            let next = offset + used as u64;
            pages.push(offset..next);
            offset = next;
        }
        if pages.is_empty() {
            pages.push(start..start);
        }
        let mut document = Self {
            file,
            pages,
            byte_len: end - start,
            preview: None,
        };
        if format == TextFormat::Markdown && document.page_count() == 1 {
            document.preview = Some(offline_markdown(&document.read_page(0)?)?);
        }
        Ok(document)
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub fn read_page(&mut self, index: usize) -> Result<String> {
        let range = self.pages.get(index).context("Text page is out of range")?;
        let mut bytes = vec![0; (range.end - range.start) as usize];
        self.file.seek(SeekFrom::Start(range.start))?;
        self.file
            .read_exact(&mut bytes)
            .context("Cannot read text page")?;
        String::from_utf8(bytes).context("Text files must be encoded as UTF-8")
    }
}

fn literal_markdown(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    // Pick a fence that no line in the source can close.
    let fence = "~".repeat(
        text.split(|c| c != '~')
            .map(str::len)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
            .max(3),
    );
    format!("{fence}\n{text}\n{fence}")
}

fn offline_markdown(source: &str) -> Result<String> {
    let tree = markdown::to_mdast(source, &ParseOptions::gfm())
        .map_err(|error| anyhow::anyhow!("Cannot parse Markdown: {error}"))?;
    let mut pending = vec![&tree];
    let mut preview = String::with_capacity(source.len());
    let mut end = 0;
    while let Some(node) = pending.pop() {
        let replacement = match node {
            Node::Image(image) => image.alt.clone(),
            Node::ImageReference(image) => image.alt.clone(),
            Node::Link(_) | Node::LinkReference(_) => node.to_string(),
            Node::Html(html) => html.value.clone(),
            _ => {
                if let Some(children) = node.children() {
                    pending.extend(children.iter().rev());
                }
                continue;
            }
        };
        if let Some(position) = node.position() {
            preview.push_str(&source[end..position.start.offset]);
            for character in replacement.chars() {
                if character.is_ascii_punctuation() {
                    preview.push('\\');
                }
                preview.push(character);
            }
            end = position.end.offset;
        }
    }
    if end == 0 {
        return Ok(source.to_owned());
    }
    preview.push_str(&source[end..]);
    // Replacing inline markup can change neighboring Markdown syntax. Verify
    // the exact string the viewer will parse before allowing it to render.
    let reparsed = markdown::to_mdast(&preview, &ParseOptions::gfm())
        .map_err(|error| anyhow::anyhow!("Cannot parse Markdown preview: {error}"))?;
    let mut pending = vec![&reparsed];
    while let Some(node) = pending.pop() {
        if matches!(
            node,
            Node::Image(_)
                | Node::ImageReference(_)
                | Node::Link(_)
                | Node::LinkReference(_)
                | Node::Html(_)
        ) {
            return Ok(literal_markdown(source));
        }
        if let Some(children) = node.children() {
            pending.extend(children);
        }
    }
    Ok(preview)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_code_and_displays_external_markup_offline() -> Result<()> {
        let source = "# Guide\n\n![Duck][asset]\n\n[Read more](https://example.com)\n\n<img src=x>\n\n[asset]: https://example.com/duck.png\n\n```rust\n    let x = 1;\n```";
        let preview = offline_markdown(source)?;
        let tree = markdown::to_mdast(&preview, &ParseOptions::gfm()).unwrap();
        let blocks = tree.children().unwrap();
        assert!(matches!(&blocks[0], Node::Heading(_)));
        assert!(
            blocks
                .iter()
                .any(|block| matches!(block, Node::Code(code) if code.value == "    let x = 1;"))
        );
        assert!(tree.to_string().contains("Duck"));
        assert!(tree.to_string().contains("Read more"));
        Ok(())
    }

    #[test]
    fn plain_text_preview_preserves_indentation_and_literal_markup() {
        let source = "    detail\n~~~\n# Not a heading\n";
        let tree = markdown::to_mdast(&literal_markdown(source), &ParseOptions::gfm()).unwrap();
        assert!(
            matches!(tree.children().unwrap().as_slice(), [Node::Code(code)] if code.value == source)
        );
    }

    #[test]
    fn recognizes_text_extensions_and_preserves_content() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("notes.MARKDOWN");
        let content = "# Notes\r\n    let λ = 1;\r\n\n";
        std::fs::write(&path, format!("\u{feff}{content}"))?;
        assert_eq!(TextFormat::from_path(&path), Some(TextFormat::Markdown));
        assert_eq!(
            TextFormat::from_path(Path::new("log.TXT")),
            Some(TextFormat::PlainText)
        );
        assert_eq!(
            TextDocument::open(&path, TextFormat::Markdown)?.read_page(0)?,
            content
        );
        std::fs::write(&path, "")?;
        assert!(
            TextDocument::open(&path, TextFormat::Markdown)?
                .read_page(0)?
                .is_empty()
        );
        Ok(())
    }

    #[test]
    fn validates_utf8_and_reads_past_the_old_cutoff() -> Result<()> {
        use std::io::Write;
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("invalid.txt");
        std::fs::write(&path, [0xff])?;
        assert!(
            TextDocument::open(&path, TextFormat::PlainText)
                .err()
                .unwrap()
                .to_string()
                .contains("UTF-8")
        );
        let mut file = File::create(&path)?;
        // Put a multi-byte character across the first page's byte boundary.
        let line = format!("{}λ\r\n", " ".repeat(PAGE_BYTES - 1));
        for _ in 0..65 {
            file.write_all(line.as_bytes())?;
        }
        let mut document = TextDocument::open(&path, TextFormat::Markdown)?;
        assert!(document.byte_len > 8 * 1024 * 1024);
        assert!(document.preview.is_none());
        let mut source = String::new();
        for page in 0..document.page_count() {
            source.push_str(&document.read_page(page)?);
        }
        assert_eq!(source, line.repeat(65));
        Ok(())
    }
}
