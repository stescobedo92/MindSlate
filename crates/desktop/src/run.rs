//! Availability belongs to the active tab. Dropping its receiver also discards
//! a slow result if the user switches files during runtime discovery.
use crate::app::Workbench;
use slate_editor::Document;
use slate_services::terminal::Terminal;
use std::{sync::mpsc, thread};

type Check = Result<(), &'static str>;

#[derive(Default)]
pub enum Availability {
    #[default]
    Unsupported,
    Checking(mpsc::Receiver<Check>),
    Checked(Check),
}

impl Availability {
    pub fn check(doc: &Document) -> Self {
        let Some(path) = doc.path.as_ref().filter(|path| Terminal::supports(path)) else {
            return Self::Unsupported;
        };
        let path = path.clone();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(Terminal::check_runner(&path));
        });
        Self::Checking(rx)
    }

    pub fn poll(&mut self) -> bool {
        let Self::Checking(rx) = self else {
            return false;
        };
        match rx.try_recv() {
            Ok(result) => *self = Self::Checked(result),
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(mpsc::TryRecvError::Disconnected) => {
                *self = Self::Checked(Err("Runtime check failed"))
            }
        }
        true
    }

    fn reason(&self, doc: &Document) -> Option<&'static str> {
        match self {
            _ if doc.path.is_none() => Some("Save a supported file to run it"),
            Self::Unsupported => Some("This file type cannot be run"),
            _ if doc.dirty() => Some("Save changes before running"),
            Self::Checking(_) => Some("Checking the runtime"),
            Self::Checked(result) => result.err(),
        }
    }
}

impl Workbench {
    pub fn run_disabled(&self) -> Option<&'static str> {
        self.runner.reason(self.doc())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saved_state_and_real_path_control_availability() {
        let mut doc = Document::default();
        doc.rename_tab("script.py").unwrap();
        let ready = Availability::Checked(Ok(()));
        assert!(ready.reason(&doc).is_some());
        doc.path = Some("Demo.slnx".into());
        assert!(matches!(
            Availability::check(&doc),
            Availability::Unsupported
        ));
        doc.path = Some("file.py".into());
        assert!(Availability::Checked(Err("missing")).reason(&doc).is_some());
        assert_eq!(ready.reason(&doc), None);
        doc.edit("x");
        assert!(ready.reason(&doc).is_some());
        doc.undo();
        assert_eq!(ready.reason(&doc), None);
    }
}
