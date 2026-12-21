//! Fetch Git blobs and align lines on a worker. Replacing the receiver
//! cancels delivery if the user edits, switches tabs or clicks another row.
use super::*;
use crate::app::{Comparison, Source};

pub struct Loaded {
    path: PathBuf,
    document: Option<Document>,
    diff: Comparison,
}

impl Workbench {
    pub(super) fn compare_change(&mut self, plan: Review) -> Result<()> {
        ensure!(!self.source.busy, "A Git operation is running");
        let root = self
            .source
            .repository
            .as_ref()
            .context("Open a repository")?
            .root
            .clone();
        let path = plan.path(&root)?;
        let buffer = self
            .docs
            .iter()
            .find(|doc| doc.path.as_ref() == Some(&path) && doc.dirty())
            .map(Document::text);
        let (tx, rx) = mpsc::channel();
        self.source.review = Some(rx);
        self.source.error = None;
        self.source.hide_in_review = false;
        self.term_focus = false;
        thread::spawn(move || {
            let result = plan.load(&root, buffer).map(|text| Loaded {
                path,
                document: text.document,
                diff: Comparison::new(
                    text.left,
                    text.right,
                    plan.name,
                    Source::Changes {
                        before: plan.before,
                        after: plan.after,
                    },
                ),
            });
            let _ = tx.send(result);
        });
        Ok(())
    }

    pub(super) fn poll_review(&mut self) -> bool {
        let Some(result) = self
            .source
            .review
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        else {
            return false;
        };
        self.source.review = None;
        match result {
            Ok(review) => self.show_review(review),
            Err(err) => {
                let message = format!("Cannot compare file · {err:#}");
                self.source.error = Some(message.clone());
                self.report(message);
            }
        }
        true
    }

    fn show_review(&mut self, review: Loaded) {
        let existing = self
            .docs
            .iter()
            .position(|doc| doc.path.as_ref() == Some(&review.path));
        if let Some(i) = existing {
            let doc = &mut self.docs[i];
            if let Some(mut fresh) = review.document
                && !doc.dirty()
                && !doc.same_disk(&fresh)
            {
                fresh.go(doc.cursor(), false);
                fresh.label = doc.label.take();
                *doc = fresh;
            }
            self.activate(i);
        } else if let Some(doc) = review.document {
            self.open_document(doc);
        }
        self.syntax.invalidate();
        self.panel = Panel::Diff(review.diff);
        self.position_diff();
    }
}
