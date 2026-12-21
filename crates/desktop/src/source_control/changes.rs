//! A view over disk status and open buffers. Only Git can supply an XY
//! status. A dirty tab may extend an existing row or add an editor-only row.
use slate_editor::Document;
use slate_services::git::Change;
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Default)]
pub(super) struct Buffers {
    pub files: BTreeMap<PathBuf, String>,
    unsaved: BTreeMap<String, PathBuf>,
    extra: Vec<String>,
}

pub struct Row<'a> {
    pub name: &'a str,
    pub disk: Option<&'a Change>,
    pub buffer: Option<&'a PathBuf>,
}

impl Buffers {
    /// Rebuild on a status snapshot or a dirty/clean transition, never on
    /// each paint or each character typed into an already dirty document.
    pub fn sync(&mut self, docs: &[Document], disk: &[Change]) {
        self.unsaved.clear();
        for doc in docs.iter().filter(|d| d.dirty()) {
            if let Some(path) = &doc.path
                && let Some(name) = self.files.get(path)
            {
                self.unsaved.insert(name.clone(), path.clone());
            }
        }
        self.extra.clear();
        self.extra.extend(self.unsaved.keys().cloned());
        if !self.extra.is_empty() {
            // Porcelain rows keep their order and all stage/conflict flags.
            for change in disk {
                if let Ok(i) = self.extra.binary_search(&change.path) {
                    self.extra.remove(i);
                    if self.extra.is_empty() {
                        break;
                    }
                }
            }
        }
    }

    pub fn len(&self, disk: &[Change]) -> usize {
        self.extra.len() + disk.len()
    }

    pub fn row<'a>(&'a self, disk: &'a [Change], i: usize) -> Option<Row<'a>> {
        let (name, disk) = if let Some(name) = self.extra.get(i) {
            (name, None)
        } else {
            let change = disk.get(i - self.extra.len())?;
            (&change.path, Some(change))
        };
        Some(Row {
            name,
            disk,
            buffer: self.unsaved.get(name),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modified(path: &str) -> Document {
        let mut doc = Document::default();
        doc.path = Some(path.into());
        doc.edit("edit");
        doc
    }

    fn buffers() -> Buffers {
        let mut buffers = Buffers::default();
        for name in ["one.csproj", "src/two.cs"] {
            buffers
                .files
                .insert(PathBuf::from("project").join(name), name.into());
        }
        buffers
    }

    #[test]
    fn dirty_tabs_follow_undo_redo_and_close_without_counting_unrelated_files() {
        let mut view = buffers();
        let mut docs = vec![
            modified("project/one.csproj"),
            modified("project/src/two.cs"),
            modified("project/ignored"),
            modified("another/one.csproj"),
        ];
        let mut scratch = Document::default();
        scratch.edit("unnamed");
        docs.push(scratch);
        view.sync(&docs, &[]);
        assert_eq!(view.len(&[]), 2);
        assert_eq!(view.row(&[], 0).unwrap().name, "one.csproj");
        assert!(view.row(&[], 1).unwrap().disk.is_none());
        docs[0].undo();
        view.sync(&docs, &[]);
        assert_eq!(view.len(&[]), 1);
        assert_eq!(view.row(&[], 0).unwrap().name, "src/two.cs");
        docs[0].redo();
        view.sync(&docs, &[]);
        assert_eq!(view.len(&[]), 2);
        docs.drain(..2);
        view.sync(&docs, &[]);
        assert!(view.row(&[], 0).is_none());
    }

    #[test]
    fn a_buffer_and_git_share_one_row_without_losing_index_or_conflict_state() {
        let mut view = buffers();
        let mut doc = modified("project/one.csproj");
        for xy in ["M.", ".M", "MM", "??", "UU", ".D"] {
            let disk = [Change {
                path: "one.csproj".into(),
                xy: xy.into(),
                conflict: xy == "UU",
            }];
            view.sync(std::slice::from_ref(&doc), &disk);
            assert_eq!(view.len(&disk), 1);
            let row = view.row(&disk, 0).unwrap();
            assert_eq!(row.buffer, doc.path.as_ref());
            assert_eq!(row.disk.unwrap().xy, xy);
            assert_eq!(row.disk.unwrap().conflict, xy == "UU");
            doc.undo();
            view.sync(std::slice::from_ref(&doc), &disk);
            assert!(view.row(&disk, 0).unwrap().buffer.is_none());
            doc.redo();
        }
    }
}
