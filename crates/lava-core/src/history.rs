use crate::Project;
use std::collections::VecDeque;

/// One snapshot per completed gesture, capped to avoid unbounded editor memory.
#[derive(Default)]
pub struct History {
    undo: VecDeque<Project>,
    redo: Vec<Project>,
}
impl History {
    fn bytes(&self) -> usize {
        self.undo
            .iter()
            .chain(self.redo.iter())
            .map(Project::estimated_bytes)
            .sum()
    }
    fn trim(&mut self) {
        while self.undo.len() + self.redo.len() > 1 && self.bytes() > 64 * 1024 * 1024 {
            if !self.undo.is_empty() {
                self.undo.pop_front();
            } else {
                self.redo.remove(0);
            }
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn record(&mut self, before: Project, after: &Project) {
        if before == *after {
            return;
        }
        if self.undo.len() == 64 {
            self.undo.pop_front();
        }
        self.undo.push_back(before);
        self.redo.clear();
        self.trim();
    }
    pub fn undo(&mut self, project: &mut Project) {
        if let Some(p) = self.undo.pop_back() {
            self.redo.push(std::mem::replace(project, p));
            self.trim();
        }
    }
    pub fn redo(&mut self, project: &mut Project) {
        if let Some(p) = self.redo.pop() {
            self.undo.push_back(std::mem::replace(project, p));
            self.trim();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undo_redo_and_branch() {
        let mut h = History::default();
        let mut p = Project::default();
        let old = p.clone();
        p.name = "A".into();
        h.record(old.clone(), &p);
        h.undo(&mut p);
        assert_eq!(p, old);
        h.redo(&mut p);
        assert_eq!(p.name, "A");
        h.undo(&mut p);
        let before = p.clone();
        p.name = "B".into();
        h.record(before, &p);
        h.redo(&mut p);
        assert_eq!(p.name, "B");
    }
}
