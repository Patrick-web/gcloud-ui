//! The open tabs of a tool, in order, without any drawing. A tool says what a tab shows, and what
//! else it remembers of it.

use serde::{Deserialize, Serialize};
use std::ops::{Deref, DerefMut};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tab<D, E> {
    pub id: u64,
    pub doc: D,
    pub name: String,
    /// A tab that is not kept is replaced by the next thing that is looked at.
    pub keep: bool,
    #[serde(flatten)]
    pub more: E,
}

impl<D, E> Deref for Tab<D, E> {
    type Target = E;

    fn deref(&self) -> &E {
        &self.more
    }
}

impl<D, E> DerefMut for Tab<D, E> {
    fn deref_mut(&mut self) -> &mut E {
        &mut self.more
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, bound(deserialize = "D: Deserialize<'de>, E: Deserialize<'de>"))]
pub struct Tabs<D, E> {
    list: Vec<Tab<D, E>>,
    active: usize,
    next: u64,
    queries: u64,
    /// Closed ones with their place, newest last.
    #[serde(skip)]
    closed: Vec<(usize, Tab<D, E>)>,
}

impl<D, E> Default for Tabs<D, E> {
    fn default() -> Self {
        Self {
            list: vec![],
            active: 0,
            next: 0,
            queries: 0,
            closed: vec![],
        }
    }
}

const REOPEN: usize = 20;

impl<D: PartialEq, E: Default> Tabs<D, E> {
    pub fn list(&self) -> &[Tab<D, E>] {
        &self.list
    }

    pub fn active(&self) -> Option<&Tab<D, E>> {
        self.list.get(self.active)
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn get(&self, id: u64) -> Option<&Tab<D, E>> {
        self.list.iter().find(|t| t.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Tab<D, E>> {
        self.list.iter_mut().find(|t| t.id == id)
    }

    fn index(&self, id: u64) -> Option<usize> {
        self.list.iter().position(|t| t.id == id)
    }

    pub fn activate(&mut self, index: usize) {
        self.active = index.min(self.list.len().saturating_sub(1));
    }

    pub fn step(&mut self, by: isize) {
        let n = self.list.len() as isize;
        if n > 0 {
            self.active = (self.active as isize + by).rem_euclid(n) as usize;
        }
    }

    fn insert(&mut self, at: usize, doc: D, name: String, keep: bool) -> u64 {
        self.next += 1;
        let id = self.next;
        let tab = Tab {
            id,
            doc,
            name,
            keep,
            more: E::default(),
        };
        let at = at.min(self.list.len());
        self.list.insert(at, tab);
        self.active = at;
        id
    }

    fn beside(&self) -> usize {
        if self.list.is_empty() { 0 } else { self.active + 1 }
    }

    /// Goes to the tab of this document, or opens one. What is only looked at takes the place of
    /// what was only looked at before.
    pub fn open(&mut self, doc: D, name: String, keep: bool) -> u64 {
        if let Some(i) = self.list.iter().position(|t| t.doc == doc) {
            self.active = i;
            self.list[i].keep |= keep;
            return self.list[i].id;
        }
        let at = match self.list.iter().position(|t| !t.keep) {
            Some(i) if !keep => {
                self.list.remove(i);
                i
            }
            _ => self.beside(),
        };
        self.insert(at, doc, name, keep)
    }

    /// Always a new tab, beside the one in front.
    pub fn open_new(&mut self, doc: D, name: String) -> u64 {
        self.insert(self.beside(), doc, name, true)
    }

    /// `Query 1`, `Query 2` and so on, for a query that has no name.
    pub fn query_name(&mut self) -> String {
        self.queries += 1;
        format!("Query {}", self.queries)
    }

    pub fn close(&mut self, id: u64) {
        let Some(at) = self.index(id) else { return };
        let tab = self.list.remove(at);
        self.closed.push((at, tab));
        if self.closed.len() > REOPEN {
            self.closed.remove(0);
        }
        if at < self.active || self.active >= self.list.len() {
            self.active = self.active.saturating_sub(1);
        }
    }

    pub fn others(&self, id: u64) -> Vec<u64> {
        self.list.iter().map(|t| t.id).filter(|t| *t != id).collect()
    }

    pub fn right_of(&self, id: u64) -> Vec<u64> {
        self.index(id)
            .map_or(vec![], |i| self.list[i + 1..].iter().map(|t| t.id).collect())
    }

    pub fn can_reopen(&self) -> bool {
        !self.closed.is_empty()
    }

    pub fn reopen(&mut self) -> Option<u64> {
        let (at, mut tab) = self.closed.pop()?;
        self.next += 1;
        tab.id = self.next;
        tab.keep = true;
        let (at, id) = (at.min(self.list.len()), tab.id);
        self.list.insert(at, tab);
        self.active = at;
        Some(id)
    }

    pub fn move_tab(&mut self, from: usize, to: usize) {
        if from < self.list.len() && to < self.list.len() {
            let current = self.active().map(|t| t.id);
            let tab = self.list.remove(from);
            self.list.insert(to, tab);
            self.active = current.and_then(|id| self.index(id)).unwrap_or(0);
        }
    }

    pub fn rename(&mut self, id: u64, name: &str) {
        if let (Some(t), false) = (self.get_mut(id), name.trim().is_empty()) {
            t.name = name.trim().to_string();
        }
    }
}
