use std::collections::HashSet;

#[derive(Default)]
pub struct GridSelectionGesture {
    anchor: Option<(usize, usize)>,
    base: HashSet<(usize, usize)>,
    dragging: bool,
    last: Option<(usize, usize)>,
}

impl GridSelectionGesture {
    pub fn begin(
        &mut self,
        cells: &mut HashSet<(usize, usize)>,
        cell: (usize, usize),
        ctrl: bool,
        shift: bool,
    ) {
        if !shift || self.anchor.is_none() {
            self.anchor = Some(cell);
        }
        self.base = if ctrl { cells.clone() } else { HashSet::new() };
        self.dragging = true;
        self.last = None;
        if ctrl && !shift {
            if !cells.remove(&cell) {
                cells.insert(cell);
            }
            self.last = Some(cell);
        } else {
            self.extend(cells, cell);
        }
    }

    pub fn extend(&mut self, cells: &mut HashSet<(usize, usize)>, cell: (usize, usize)) {
        if !self.dragging || self.last == Some(cell) {
            return;
        }
        let Some(anchor) = self.anchor else {
            return;
        };
        self.last = Some(cell);
        *cells = self.base.clone();
        for row in anchor.0.min(cell.0)..=anchor.0.max(cell.0) {
            for col in anchor.1.min(cell.1)..=anchor.1.max(cell.1) {
                cells.insert((row, col));
            }
        }
    }

    pub fn end(&mut self) {
        self.dragging = false;
    }

    /// The cell the current selection started from (the keyboard focus cell
    /// for F2 editing), if any.
    pub fn anchor(&self) -> Option<(usize, usize)> {
        self.anchor
    }

    pub fn reset(&mut self, cells: &HashSet<(usize, usize)>) {
        self.anchor = cells.iter().copied().min();
        self.base.clear();
        self.last = None;
        self.dragging = false;
    }
}

pub fn ordered_cells(cells: &HashSet<(usize, usize)>) -> Vec<(usize, usize)> {
    let mut cells: Vec<_> = cells.iter().copied().collect();
    cells.sort_unstable();
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_shift_ctrl_and_reverse_drag() {
        let mut gesture = GridSelectionGesture::default();
        let mut cells = HashSet::new();
        gesture.begin(&mut cells, (2, 2), false, false);
        assert_eq!(ordered_cells(&cells), [(2, 2)]);
        gesture.extend(&mut cells, (1, 1));
        assert_eq!(ordered_cells(&cells), [(1, 1), (1, 2), (2, 1), (2, 2)]);
        gesture.end();
        gesture.extend(&mut cells, (0, 0));
        assert_eq!(cells.len(), 4);
        gesture.begin(&mut cells, (3, 2), false, true);
        assert_eq!(ordered_cells(&cells), [(2, 2), (3, 2)]);
        gesture.end();
        gesture.begin(&mut cells, (2, 2), true, false);
        assert_eq!(ordered_cells(&cells), [(3, 2)]);
        gesture.end();
        gesture.begin(&mut cells, (0, 0), true, false);
        assert_eq!(ordered_cells(&cells), [(0, 0), (3, 2)]);
        gesture.extend(&mut cells, (0, 1));
        assert_eq!(ordered_cells(&cells), [(0, 0), (0, 1), (3, 2)]);
        gesture.reset(&cells);
        gesture.begin(&mut cells, (1, 1), false, true);
        assert_eq!(ordered_cells(&cells), [(0, 0), (0, 1), (1, 0), (1, 1)]);
    }
}
