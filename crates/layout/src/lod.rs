use crate::Layout;
use diorama_model::Key;
use glam::Vec3;
use std::collections::HashSet;

const HOLD: f32 = 0.7;

#[derive(Default)]
pub struct Lod {
    open: HashSet<Key>,
}

impl Lod {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self, key: &str) -> bool {
        self.open.contains(key)
    }

    pub fn count(&self) -> usize {
        self.open.len()
    }

    pub fn update(&mut self, layout: &Layout, eye: Vec3, pinned: &HashSet<Key>) -> bool {
        let mut open = HashSet::new();
        let mut pending = layout.roots().to_vec();
        while let Some(index) = pending.pop() {
            let item = layout.item(index);
            if item.children.is_empty() {
                continue;
            }
            let apparent = item.radius() / item.distance(eye).max(1e-3);
            let bar = if self.open.contains(&item.key) { item.open_at * HOLD } else { item.open_at };
            if apparent > bar || pinned.contains(&item.key) || item.bare {
                open.insert(item.key.clone());
                pending.extend(&item.children);
            }
        }
        let changed = open != self.open;
        self.open = open;
        changed
    }
}
