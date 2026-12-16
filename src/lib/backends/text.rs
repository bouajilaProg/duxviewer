use anyhow::{Context, Result, ensure};
use markdown::{
    ParseOptions,
    mdast::{Definition, Image, Node, Paragraph, Text},
};
use percent_encoding::percent_decode_str;
use std::{
    collections::HashMap,
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    ops::Range,
    path::{Component, Path, PathBuf, Prefix},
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
    pub preview: Option<MarkdownPreview>,
}

pub struct MarkdownPreview {
    pub tree: Node,
    pub images: HashMap<String, PathBuf>,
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
            let path = std::path::absolute(path)?;
            document.preview = Some(offline_markdown(
                &document.read_page(0)?,
                path.parent()
                    .context("Markdown file has no parent directory")?,
            )?);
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

fn offline_markdown(source: &str, directory: &Path) -> Result<MarkdownPreview> {
    let mut tree = markdown::to_mdast(source, &ParseOptions::gfm())
        .map_err(|error| anyhow::anyhow!("Cannot parse Markdown: {error}"))?;
    let mut definitions = HashMap::new();
    let mut pending = vec![&tree];
    while let Some(node) = pending.pop() {
        if let Node::Definition(definition) = node {
            definitions
                .entry(definition.identifier.clone())
                .or_insert_with(|| definition.clone());
        }
        if let Some(children) = node.children() {
            pending.extend(children.iter().rev());
        }
    }

    let mut images = HashMap::new();
    sanitize_markdown(&mut tree, directory, &definitions, &mut images);
    Ok(MarkdownPreview { tree, images })
}

fn local_image_path(destination: &str, directory: &Path) -> Option<PathBuf> {
    let path = destination.split(['?', '#']).next()?;
    let path = percent_decode_str(path).decode_utf8().ok()?;
    // Both URL authorities and Windows UNC paths can refer to network resources.
    if path.is_empty()
        || path.contains('\0')
        || matches!(path.as_bytes(), [b'/' | b'\\', b'/' | b'\\', ..])
    {
        return None;
    }

    let local = Path::new(path.as_ref());
    let first_component = local.components().next();
    let drive_path = local.is_absolute()
        && matches!(first_component, Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)));
    if (path.split(['/', '\\']).next()?.contains(':') && !drive_path)
        || (local.has_root() && !local.is_absolute())
        || (matches!(first_component, Some(Component::Prefix(_))) && !drive_path)
    {
        return None;
    }
    Some(directory.join(local))
}

fn sanitize_markdown(
    node: &mut Node,
    directory: &Path,
    definitions: &HashMap<String, Definition>,
    images: &mut HashMap<String, PathBuf>,
) {
    let inline = matches!(
        node,
        Node::Paragraph(_)
            | Node::Heading(_)
            | Node::TableCell(_)
            | Node::Emphasis(_)
            | Node::Strong(_)
            | Node::Delete(_)
            | Node::Link(_)
            | Node::LinkReference(_)
    );
    let Some(children) = node.children_mut() else {
        return;
    };
    let mut sanitized = Vec::with_capacity(children.len());
    for mut child in std::mem::take(children) {
        if let Node::ImageReference(reference) = &child {
            child = match definitions.get(&reference.identifier) {
                Some(definition) => Node::Image(Image {
                    url: definition.url.clone(),
                    title: definition.title.clone(),
                    alt: reference.alt.clone(),
                    position: reference.position.clone(),
                }),
                None => Node::Text(Text {
                    value: reference.alt.clone(),
                    position: reference.position.clone(),
                }),
            };
        }

        match child {
            Node::Image(image) => match local_image_path(&image.url, directory) {
                Some(path) => {
                    images.entry(image.url.clone()).or_insert(path);
                    sanitized.push(Node::Image(image));
                }
                None => sanitized.push(Node::Text(Text {
                    value: image.alt,
                    position: image.position,
                })),
            },
            Node::Html(html) => {
                let text = Node::Text(Text {
                    value: html.value,
                    position: html.position.clone(),
                });
                sanitized.push(if inline {
                    text
                } else {
                    Node::Paragraph(Paragraph {
                        children: vec![text],
                        position: html.position,
                    })
                });
            }
            Node::Link(_) | Node::LinkReference(_) => {
                sanitize_markdown(&mut child, directory, definitions, images);
                sanitized.append(child.children_mut().unwrap());
            }
            _ => {
                sanitize_markdown(&mut child, directory, definitions, images);
                sanitized.push(child);
            }
        }
    }
    *children = sanitized;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_code_and_displays_external_markup_offline() -> Result<()> {
        let source = "# Guide\n\n![Duck][asset]\n\n[Read more](https://example.com)\n\n<img src=x>\n\n[asset]: https://example.com/duck.png\n\n```rust\n    let x = 1;\n```";
        let MarkdownPreview { tree, images } = offline_markdown(source, Path::new("."))?;
        let blocks = tree.children().unwrap();
        assert!(matches!(&blocks[0], Node::Heading(_)));
        assert!(
            blocks
                .iter()
                .any(|block| matches!(block, Node::Code(code) if code.value == "    let x = 1;"))
        );
        assert!(tree.to_string().contains("Duck"));
        assert!(tree.to_string().contains("Read more"));
        assert!(tree.to_string().contains("<img src=x>"));
        assert!(images.is_empty());
        Ok(())
    }

    #[test]
    fn opens_local_markdown_images_relative_to_the_document() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("guide.md");
        std::fs::write(
            &path,
            "![Duck](pics/duck%20one.png)\n\n[![Diagram][art]](https://example.com)\n\n![Remote](//example.com/duck.png)\n\n[art]: pics/diagram.svg\n",
        )?;
        let preview = TextDocument::open(&path, TextFormat::Markdown)?
            .preview
            .unwrap();
        assert_eq!(preview.images.len(), 2);
        assert_eq!(
            preview.images["pics/duck%20one.png"],
            directory.path().join("pics/duck one.png")
        );
        assert_eq!(
            preview.images["pics/diagram.svg"],
            directory.path().join("pics/diagram.svg")
        );
        let blocks = preview.tree.children().unwrap();
        assert!(
            matches!(&blocks[1], Node::Paragraph(p) if matches!(p.children.as_slice(), [Node::Image(image)] if image.alt == "Diagram"))
        );
        assert!(
            matches!(&blocks[2], Node::Paragraph(p) if matches!(p.children.as_slice(), [Node::Text(text)] if text.value == "Remote"))
        );
        Ok(())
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
