use anyhow::{Context, Result, ensure};
use ropey::Rope;
use std::{
    collections::{BTreeSet, VecDeque},
    fs,
    io::Write,
    ops::Range,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

impl Encoding {
    pub fn decode(bytes: &[u8]) -> Result<(Self, String)> {
        if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[254, 255]) {
            let little = bytes[0] == 255;
            ensure!(bytes.len().is_multiple_of(2), "Truncated UTF-16 code unit");
            let words: Vec<_> = bytes[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| {
                    if little {
                        u16::from_le_bytes(*p)
                    } else {
                        u16::from_be_bytes(*p)
                    }
                })
                .collect();
            return Ok((
                if little { Self::Utf16Le } else { Self::Utf16Be },
                String::from_utf16(&words)?,
            ));
        }
        ensure!(!bytes.contains(&0), "Binary file detected");
        let text = std::str::from_utf8(bytes).context("Unsupported encoding")?;
        Ok(match text.strip_prefix('\u{feff}') {
            Some(s) => (Self::Utf8Bom, s.to_owned()),
            None => (Self::Utf8, text.to_owned()),
        })
    }
    pub fn encode(self, text: &str) -> Vec<u8> {
        match self {
            Self::Utf8 => text.as_bytes().to_owned(),
            Self::Utf8Bom => [b"\xef\xbb\xbf".as_slice(), text.as_bytes()].concat(),
            Self::Utf16Le | Self::Utf16Be => std::iter::once(0xfeff)
                .chain(text.encode_utf16())
                .flat_map(if self == Self::Utf16Le {
                    u16::to_le_bytes
                } else {
                    u16::to_be_bytes
                })
                .collect(),
        }
    }
}

/// Write next to the destination so replacement stays on one filesystem.
/// Never truncate a live document, follow symlinks or silently change its mode.
pub fn atomic_write(path: &Path, bytes: &[u8], expected: Option<&[u8]>) -> Result<()> {
    let parent = path.parent().context("Missing parent")?;
    let mut stage = NamedTempFile::new_in(parent)?;
    stage.write_all(bytes)?;
    if let Some(old) = expected {
        let meta = path.symlink_metadata()?;
        ensure!(
            meta.is_file() && !meta.permissions().readonly(),
            "Not a writable regular file"
        );
        stage.as_file().set_permissions(meta.permissions())?;
        stage.as_file().sync_all()?;
        ensure!(
            fs::read(path)? == old,
            "File changed on disk: {}",
            path.display()
        );
        stage.persist(path)?;
    } else {
        stage.as_file().sync_all()?;
        stage.persist_noclobber(path)?;
    }
    Ok(())
}

#[derive(Default, Clone)]
struct Snapshot {
    body: Rope,
    cursor: usize,
    anchor: usize,
    revision: u64,
    encoding: Encoding,
    crlf: bool,
}
#[derive(Default)]
pub struct Document {
    pub path: Option<PathBuf>,
    /// A display label is independent of the path used for saving and Git.
    pub label: Option<String>,
    pub bookmarks: BTreeSet<usize>,
    pub top: usize,
    pub left: usize,
    current: Snapshot,
    undo: VecDeque<Snapshot>,
    redo: Vec<Snapshot>,
    serial: u64,
    saved: u64,
    disk: Vec<u8>,
}
impl Document {
    pub fn open(path: &Path) -> Result<Self> {
        let path = path.canonicalize()?;
        ensure!(path.is_file(), "Choose a regular file");
        let disk = fs::read(&path)?;
        let (encoding, s) = Encoding::decode(&disk)?;
        let crlf = s.contains("\r\n");
        let body = Rope::from_str(&s.replace("\r\n", "\n"));
        Ok(Self {
            path: Some(path),
            disk,
            current: Snapshot {
                encoding,
                crlf,
                body,
                ..Default::default()
            },
            ..Default::default()
        })
    }
    pub fn save(&mut self, path: &Path) -> Result<()> {
        let text = self.text();
        let disk = self.encoding().encode(&if self.crlf() {
            text.replace('\n', "\r\n")
        } else {
            text
        });
        let expected = if self.path.as_deref() == Some(path) {
            Some(self.disk.as_slice())
        } else {
            None
        };
        atomic_write(path, &disk, expected)?;
        self.path = Some(path.canonicalize()?);
        self.disk = disk;
        self.saved = self.current.revision;
        Ok(())
    }
    pub fn title(&self) -> &str {
        self.label.as_deref().unwrap_or_else(|| self.filename())
    }
    pub fn filename(&self) -> &str {
        self.path
            .as_ref()
            .and_then(|p| p.file_name()?.to_str())
            .unwrap_or("Untitled")
    }
    pub fn extension(&self) -> String {
        self.path
            .as_deref()
            .or_else(|| self.label.as_deref().map(Path::new))
            .and_then(|p| p.extension()?.to_str())
            .unwrap_or("txt")
            .to_ascii_lowercase()
    }
    pub fn rename_tab(&mut self, name: &str) -> Result<()> {
        let name = name.trim();
        ensure!(
            name.chars().count() <= 150 && !name.chars().any(char::is_control),
            "Use a single line up to 150 characters"
        );
        self.label = (!name.is_empty() && name != self.filename()).then(|| name.to_owned());
        Ok(())
    }
    pub fn same_disk(&self, other: &Document) -> bool {
        self.path == other.path && self.disk == other.disk
    }
    pub fn dirty(&self) -> bool {
        self.saved != self.revision()
    }
    pub fn revision(&self) -> u64 {
        self.current.revision
    }
    pub fn crlf(&self) -> bool {
        self.current.crlf
    }
    pub fn encoding(&self) -> Encoding {
        self.current.encoding
    }
    pub fn set_format(&mut self, encoding: Encoding, crlf: bool) {
        self.snapshot();
        self.current.encoding = encoding;
        self.current.crlf = crlf;
    }
    pub fn text(&self) -> String {
        self.current.body.to_string()
    }
    /// Share the current text with a worker without flattening the rope on
    /// the UI thread. Subsequent edits leave the worker's snapshot intact.
    pub fn text_snapshot(&self) -> Rope {
        self.current.body.clone()
    }
    pub fn len(&self) -> usize {
        self.current.body.len_chars()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn lines(&self) -> usize {
        self.current.body.len_lines()
    }
    pub fn line(&self, row: usize) -> String {
        self.current
            .body
            .get_line(row)
            .map(|l| l.to_string().trim_end_matches(['\n', '\r']).to_owned())
            .unwrap_or_default()
    }
    /// Limit work per visible line even when a minified document has no line breaks.
    pub fn segment(&self, row: usize, left: usize, width: usize) -> String {
        let start = self.offset(row, left);
        let end = self.offset(row, left.saturating_add(width));
        self.current.body.slice(start..end).to_string()
    }
    pub fn word_boundary(&self, backward: bool) -> usize {
        let mut it = self.current.body.chars_at(self.cursor());
        if backward {
            it.reverse();
        }
        let mut chars = it.peekable();
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        let mut n = 0;
        if backward {
            while chars.next_if(|c| c.is_whitespace()).is_some() {
                n += 1;
            }
        }
        if let Some(first) = chars.peek().copied()
            && !first.is_whitespace()
        {
            while chars
                .next_if(|c| !c.is_whitespace() && is_word(*c) == is_word(first))
                .is_some()
            {
                n += 1;
            }
        }
        if !backward {
            while chars.next_if(|c| c.is_whitespace()).is_some() {
                n += 1;
            }
        }
        if backward {
            self.cursor() - n
        } else {
            self.cursor() + n
        }
    }
    pub fn cursor(&self) -> usize {
        self.current.cursor
    }
    pub fn row(&self) -> usize {
        self.current.body.char_to_line(self.cursor())
    }
    pub fn column(&self) -> usize {
        self.cursor() - self.offset(self.row(), 0)
    }
    pub fn offset(&self, row: usize, col: usize) -> usize {
        if row >= self.lines() {
            return self.len();
        }
        let start = self.current.body.line_to_char(row);
        let end = if row + 1 == self.lines() {
            self.len()
        } else {
            self.current.body.line_to_char(row + 1) - 1
        };
        start + col.min(end - start)
    }
    /// LSP columns are UTF-16 code units relative to the current line.
    pub fn utf16_column(&self) -> usize {
        let body = &self.current.body;
        body.char_to_utf16_cu(self.cursor()) - body.char_to_utf16_cu(self.offset(self.row(), 0))
    }
    /// Convert a protocol position without allocating the line. Reject invalid
    /// rows, positions beyond the line and offsets inside a surrogate pair.
    pub fn utf16_offset(&self, row: usize, column: usize) -> Option<usize> {
        if row >= self.lines() {
            return None;
        }
        let body = &self.current.body;
        let units = body
            .char_to_utf16_cu(self.offset(row, 0))
            .checked_add(column)?;
        if units > body.len_utf16_cu() {
            return None;
        }
        let index = body.utf16_cu_to_char(units);
        (index <= self.offset(row, usize::MAX) && body.char_to_utf16_cu(index) == units)
            .then_some(index)
    }
    pub fn selection(&self) -> Range<usize> {
        self.cursor().min(self.current.anchor)..self.cursor().max(self.current.anchor)
    }
    pub fn selected(&self) -> String {
        self.current.body.slice(self.selection()).to_string()
    }
    pub fn go(&mut self, pos: usize, extend: bool) {
        self.current.cursor = pos.min(self.len());
        if !extend {
            self.current.anchor = self.cursor()
        }
    }
    pub fn select(&mut self, range: Range<usize>) {
        self.go(range.start, false);
        self.go(range.end, true)
    }
    fn snapshot(&mut self) {
        if self.undo.len() >= 512 {
            self.undo.pop_front();
        }
        self.undo.push_back(self.current.clone());
        self.redo.clear();
        self.serial += 1;
        self.current.revision = self.serial;
    }
    pub fn edit(&mut self, insert: &str) {
        self.replace_range(self.selection(), insert);
    }
    /// Apply one completion without changing the cursor or selection recorded
    /// in the undo snapshot. Offsets use Unicode scalar values.
    pub fn replace_range(&mut self, range: Range<usize>, insert: &str) {
        if range.start > range.end || range.end > self.len() {
            return;
        }
        if range.is_empty() && insert.is_empty() {
            return;
        }
        self.snapshot();
        self.current.body.remove(range.clone());
        let clean = insert.replace("\r\n", "\n");
        self.current.body.insert(range.start, &clean);
        self.go(range.start + clean.chars().count(), false);
    }
    pub fn replace(&mut self, text: &str) {
        let pos = self.cursor();
        self.snapshot();
        self.current.body = Rope::from_str(&text.replace("\r\n", "\n"));
        self.go(pos, false);
    }
    pub fn undo(&mut self) {
        if let Some(state) = self.undo.pop_back() {
            self.redo.push(std::mem::replace(&mut self.current, state))
        }
    }
    pub fn redo(&mut self) {
        if let Some(state) = self.redo.pop() {
            self.undo
                .push_back(std::mem::replace(&mut self.current, state))
        }
    }
    pub fn delete(&mut self, back: bool) {
        if self.selection().is_empty() {
            self.go(
                if back {
                    self.cursor().saturating_sub(1)
                } else {
                    self.cursor() + 1
                },
                true,
            );
        }
        self.edit("");
    }
    /// Search starts at the selection boundary and wraps once.
    pub fn find(&mut self, pattern: &regex::Regex, reverse: bool) -> bool {
        let text = self.text();
        let body = &self.current.body;
        let start = body.char_to_byte(self.selection().start);
        let end = body.char_to_byte(self.selection().end);
        let hit = if reverse {
            pattern
                .find_iter(&text)
                .filter(|m| m.start() < start)
                .last()
                .or_else(|| pattern.find_iter(&text).last())
        } else {
            pattern.find_at(&text, end).or_else(|| pattern.find(&text))
        };
        if let Some(m) = hit {
            self.select(body.byte_to_char(m.start())..body.byte_to_char(m.end()));
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_history() {
        let mut d = Document::default();
        d.edit("A📚\r\nβ");
        assert_eq!(d.row(), 1);
        d.go(2, false);
        d.delete(true);
        assert_eq!(d.text(), "A\nβ");
        d.undo();
        assert_eq!(d.column(), 1);
        d.redo();
        assert_eq!(d.cursor(), 1);
        d.go(100, false);
        assert_eq!(d.cursor(), 3);
    }
    #[test]
    fn unicode_viewport_and_word_navigation() {
        let mut d = Document::default();
        d.edit("abc_33  mañana\n光明");
        assert_eq!(d.segment(0, 8, 4), "maña");
        assert_eq!(d.segment(1, 0, 5000), "光明");
        assert_eq!(d.segment(9, 42, 1), "");
        d.go(0, false);
        assert_eq!(d.word_boundary(true), 0);
        d.go(d.word_boundary(false), false);
        assert_eq!(d.cursor(), 8);
        assert_eq!(d.word_boundary(true), 0);
        assert_eq!(d.word_boundary(false), 15);
    }
    #[test]
    fn round_trip() {
        for e in [
            Encoding::Utf8,
            Encoding::Utf8Bom,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
        ] {
            assert_eq!(
                Encoding::decode(&e.encode("📘\r\n")).unwrap(),
                (e, "📘\r\n".to_owned())
            );
        }
        assert!(Encoding::decode(&[255, 254, 42]).is_err());
    }
}
