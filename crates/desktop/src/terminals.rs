//! Each tab owns a PTY, parser and scrollback, even when it is hidden.
use anyhow::Result;
use slate_services::terminal::Terminal;

pub struct Tab<T> {
    pub title: String,
    pub process: T,
}

pub struct Tabs<T = Terminal> {
    pub tabs: Vec<Tab<T>>,
    pub active: usize,
    serial: usize,
}
impl<T> Default for Tabs<T> {
    fn default() -> Self {
        Self {
            tabs: vec![],
            active: 0,
            serial: 0,
        }
    }
}
impl<T> Tabs<T> {
    pub fn add(&mut self, title: &str, process: T) {
        self.serial += 1;
        self.active = self.tabs.len();
        self.tabs.push(Tab {
            title: format!("{}  {title}", self.serial),
            process,
        });
    }
    pub fn current(&self) -> Option<&T> {
        self.tabs.get(self.active).map(|t| &t.process)
    }
    pub fn current_mut(&mut self) -> Option<&mut T> {
        self.tabs.get_mut(self.active).map(|t| &mut t.process)
    }
    pub fn select(&mut self, i: usize) {
        if i < self.tabs.len() {
            self.active = i;
        }
    }
    pub fn cycle(&mut self, delta: isize) {
        self.active =
            (self.active as isize + delta).rem_euclid(self.tabs.len().max(1) as isize) as usize;
    }
    pub fn close(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.tabs.remove(index);
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
    }
}
impl Tabs {
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            let ended = tab.process.ended;
            let output = tab.process.poll();
            changed |= (output && i == self.active) || ended != tab.process.ended;
        }
        changed
    }
    pub fn resize(&mut self, width: f32, height: f32, advance: f32) -> Result<()> {
        if let Some(term) = self.current_mut() {
            term.resize(
                ((height - 42.) / 18.) as u16,
                ((width - 36.) / (13. * advance)) as u16,
            )?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tab_close_preserves_other_sessions_and_output() {
        let mut tabs = Tabs::default();
        tabs.add("Shell", "first");
        tabs.add("Run", "second");
        tabs.add("Shell", "third");
        tabs.cycle(1);
        assert_eq!(tabs.current(), Some(&"first"));
        tabs.select(2);
        tabs.close(0);
        assert_eq!(tabs.current(), Some(&"third"));
        tabs.close(1);
        assert_eq!(tabs.current(), Some(&"second"));
        tabs.close(0);
        assert_eq!(tabs.current(), None);
    }
}
