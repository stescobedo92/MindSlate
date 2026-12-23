//! The tree follows the open buffer. At most one parse runs per inspector,
//! and a newer edit invalidates both visible rows and any pending result.
use anyhow::{Result, anyhow};
use slate_editor::Document;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

type Rows = Result<Vec<String>>;

pub struct DocumentTree {
    pub content: Option<Rows>,
    worker: Option<Receiver<Rows>>,
    edited: Option<Instant>,
}

impl DocumentTree {
    pub fn open(doc: &Document) -> Self {
        Self {
            content: None,
            worker: Some(parse(doc)),
            edited: None,
        }
    }

    pub fn invalidate(&mut self) {
        self.content = None;
        self.edited = Some(Instant::now());
    }

    pub fn poll(&mut self, doc: &Document) -> bool {
        if let Some(worker) = &self.worker {
            let result = match worker.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => Err(anyhow!("Tree parser stopped")),
            };
            self.worker = None;
            if self.edited.is_none() {
                self.content = Some(result);
                return true;
            }
        }
        if self
            .edited
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(150))
        {
            self.edited = None;
            self.worker = Some(parse(doc));
        }
        false
    }

    pub fn len(&self) -> usize {
        match &self.content {
            Some(Ok(rows)) => rows.len(),
            _ => 0,
        }
    }
}

fn parse(doc: &Document) -> Receiver<Rows> {
    let (send, receive) = mpsc::channel();
    let text = doc.text_snapshot();
    let extension = doc.extension();
    thread::spawn(move || {
        let _ = send.send(slate_formats::tree(&text.to_string(), &extension));
    });
    receive
}
