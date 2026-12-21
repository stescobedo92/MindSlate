//! User-adjustable boundaries are fractions, keeping the same proportions
//! when the OS changes the window size or display scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Divider {
    Explorer,
    Inspector,
    Terminal,
    Compare,
}

#[derive(Default)]
pub struct Panes {
    explorer: Option<f32>,
    inspector: Option<f32>,
    terminal: Option<f32>,
    compare: Option<f32>,
    pub dragging: Option<Divider>,
    pub selecting: bool,
}

pub struct Bounds {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub split: f32,
}

impl Panes {
    pub fn bounds(&self, w: f32, h: f32, sidebar: bool, inspect: bool, terminal: bool) -> Bounds {
        let left = if sidebar && w >= 640. {
            self.explorer
                .map_or((w * 0.205).clamp(198., 312.), |v| v * w)
                .clamp(152., (w - if inspect { 450. } else { 290. }).max(152.))
        } else {
            0.
        };
        let available = (w - left).max(0.);
        let right = if inspect {
            let width = (available * self.inspector.unwrap_or(0.43))
                .clamp(190., (available - 220.).max(190.));
            w - width.min(available * 0.86)
        } else {
            w
        };
        let bottom = h
            - 28.
            - if terminal {
                self.terminal
                    .map_or((h * 0.31).clamp(165., 340.), |v| v * h)
                    .clamp(104., (h - 220.).max(104.))
            } else {
                0.
            };
        let split = left + available * self.compare.unwrap_or(0.5).clamp(0.18, 0.82);
        Bounds {
            left,
            right,
            bottom,
            split,
        }
    }
    /// Keep Changes beside a Git comparison when both code columns fit.
    /// On narrow windows the comparison uses the full editor area.
    pub fn fit_review(&self, bounds: &mut Bounds, width: f32) -> bool {
        let available = width - bounds.left;
        if available < 840. {
            return false;
        }
        let inspector = (available * self.inspector.unwrap_or(0.29)).clamp(220., available - 620.);
        bounds.right = width - inspector;
        bounds.split = bounds.left
            + (bounds.right - bounds.left) * self.compare.unwrap_or(0.5).clamp(0.18, 0.82);
        true
    }

    pub fn begin(&mut self, d: Divider, reset: bool) {
        self.selecting = false;
        self.dragging = (!reset).then_some(d);
        if reset {
            match d {
                Divider::Explorer => self.explorer = None,
                Divider::Inspector => self.inspector = None,
                Divider::Compare => self.compare = None,
                Divider::Terminal => self.terminal = None,
            }
        }
    }
    pub fn drag(&mut self, x: f32, y: f32, w: f32, h: f32, left: f32) {
        let available = (w - left).max(1.);
        match self.dragging {
            Some(Divider::Explorer) => self.explorer = Some((x / w.max(1.)).clamp(0., 1.)),
            Some(Divider::Inspector) => self.inspector = Some(((w - x) / available).clamp(0., 1.)),
            Some(Divider::Compare) => self.compare = Some(((x - left) / available).clamp(0., 1.)),
            Some(Divider::Terminal) => {
                self.terminal = Some(((h - 28. - y) / h.max(1.)).clamp(0., 1.))
            }
            None => {}
        }
    }
    pub fn end(&mut self) {
        self.dragging = None;
        self.selecting = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn git_comparison_fits_two_columns_with_a_separate_inspector() {
        let panes = Panes::default();
        let mut wide = panes.bounds(1190., 760., true, false, false);
        assert!(panes.fit_review(&mut wide, 1190.));
        assert!(wide.split - wide.left >= 310. && wide.right - wide.split >= 310.);
        assert!(1190. - wide.right >= 220.);
        let mut narrow = panes.bounds(810., 600., true, false, false);
        assert!(!panes.fit_review(&mut narrow, 810.));
        assert_eq!(narrow.right, 810.);
    }

    #[test]
    fn dragging_stops_on_release_and_respects_editor_space() {
        let mut p = Panes::default();
        let before = p.bounds(1200., 800., true, true, true);
        for (d, x, y) in [
            (Divider::Explorer, 310., 0.),
            (Divider::Inspector, 920., 0.),
            (Divider::Terminal, 0., 430.),
            (Divider::Compare, 600., 0.),
        ] {
            p.begin(d, false);
            p.drag(x, y, 1200., 800., 310.);
            p.end();
            p.drag(0., 0., 1200., 800., 310.);
        }
        let after = p.bounds(1200., 800., true, true, true);
        for (actual, expected) in [
            (after.left, 310.),
            (after.right, 920.),
            (after.bottom, 430.),
            (after.split, 600.),
        ] {
            assert!((actual - expected).abs() < 0.01);
        }
        p.begin(Divider::Explorer, true);
        assert_eq!(p.bounds(1200., 800., true, true, true).left, before.left);
        let small = p.bounds(660., 350., true, true, true);
        assert!(small.right - small.left >= 220. && small.bottom >= 180.);
    }
}
