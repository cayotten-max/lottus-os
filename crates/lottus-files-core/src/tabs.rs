//! Tab manager, browser-style back/forward navigation history, and 3 Big Sur view modes.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Presentation mode inside **`Lottus Files`**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FileViewMode {
    /// Icon grid cards (Grade).
    #[default]
    Grid,
    /// Detailed sortable table rows (Lista).
    List,
    /// Finder-style horizontal Miller Columns (Colunas).
    Columns,
}

impl FileViewMode {
    /// Ordered modes for toolbar display.
    pub const ALL: [Self; 3] = [Self::Grid, Self::List, Self::Columns];

    /// Returns a Portuguese label for the view-mode switcher.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Grid => "Grade",
            Self::List => "Lista",
            Self::Columns => "Colunas",
        }
    }

    /// Returns a zero-based index (`0..=2`) for spring animations.
    pub const fn index(self) -> usize {
        match self {
            Self::Grid => 0,
            Self::List => 1,
            Self::Columns => 2,
        }
    }
}

/// Independent file-browsing tab maintaining its own directory, selection, and history stacks.
#[derive(Debug, Clone)]
pub struct FileTab {
    /// Unique monotonic tab identifier.
    pub id: u64,
    /// Active directory displayed in this tab.
    pub current_dir: PathBuf,
    /// History of previously visited directories (`Back`).
    pub back_stack: Vec<PathBuf>,
    /// History of undone navigations (`Forward`).
    pub forward_stack: Vec<PathBuf>,
    /// Currently selected entry inside `current_dir`, if any.
    pub selected_path: Option<PathBuf>,
}

impl FileTab {
    /// Creates a new tab rooted at `dir`.
    pub const fn new(id: u64, dir: PathBuf) -> Self {
        Self {
            id,
            current_dir: dir,
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            selected_path: None,
        }
    }

    /// Returns a concise tab title derived from the active folder name or drive letter.
    pub fn title(&self) -> String {
        self.current_dir.file_name().map_or_else(
            || self.current_dir.to_string_lossy().into_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
    }

    /// Returns `true` when navigating backward is possible.
    pub fn can_go_back(&self) -> bool {
        !self.back_stack.is_empty()
    }

    /// Returns `true` when navigating forward is possible.
    pub fn can_go_forward(&self) -> bool {
        !self.forward_stack.is_empty()
    }

    /// Navigates to `next_dir`, pushing the previous directory onto `back_stack`.
    pub fn navigate_to(&mut self, next_dir: PathBuf) -> bool {
        if next_dir == self.current_dir {
            return false;
        }
        let prev = std::mem::replace(&mut self.current_dir, next_dir);
        self.back_stack.push(prev);
        self.forward_stack.clear();
        self.selected_path = None;
        true
    }

    /// Steps backward in history if possible.
    pub fn go_back(&mut self) -> bool {
        let Some(prev) = self.back_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.current_dir, prev);
        self.forward_stack.push(current);
        self.selected_path = None;
        true
    }

    /// Steps forward in history if possible.
    pub fn go_forward(&mut self) -> bool {
        let Some(next) = self.forward_stack.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.current_dir, next);
        self.back_stack.push(current);
        self.selected_path = None;
        true
    }

    /// Navigates to the parent directory if one exists.
    pub fn go_up(&mut self) -> bool {
        let Some(parent) = self.current_dir.parent().map(PathBuf::from) else {
            return false;
        };
        self.navigate_to(parent)
    }
}

/// Manages open [`FileTab`] instances (`Ctrl+T`, `Ctrl+W`, tab switching).
#[derive(Debug, Clone)]
pub struct TabManager {
    tabs: Vec<FileTab>,
    active_index: usize,
    next_id: u64,
}

impl TabManager {
    /// Creates a tab manager with a single initial tab open at `initial_dir`.
    pub fn new(initial_dir: PathBuf) -> Self {
        Self {
            tabs: vec![FileTab::new(1, initial_dir)],
            active_index: 0,
            next_id: 2,
        }
    }

    /// Returns all open tabs in display order.
    pub fn tabs(&self) -> &[FileTab] {
        &self.tabs
    }

    /// Returns the index of the active tab.
    pub const fn active_index(&self) -> usize {
        self.active_index
    }

    /// Returns the active [`FileTab`].
    pub fn active(&self) -> &FileTab {
        &self.tabs[self.active_index]
    }

    /// Returns a mutable reference to the active [`FileTab`].
    pub fn active_mut(&mut self) -> &mut FileTab {
        &mut self.tabs[self.active_index]
    }

    /// Opens a new tab at `dir`, selects it, and returns its index.
    pub fn open_tab(&mut self, dir: PathBuf) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(FileTab::new(id, dir));
        self.active_index = self.tabs.len() - 1;
        self.active_index
    }

    /// Switches to tab `index` if valid.
    pub fn select_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() && index != self.active_index {
            self.active_index = index;
            true
        } else {
            false
        }
    }

    /// Closes tab `index` if more than one tab is open (keeps at least 1 tab alive).
    pub fn close_tab(&mut self, index: usize) -> bool {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return false;
        }
        self.tabs.remove(index);
        if self.active_index >= self.tabs.len() {
            self.active_index = self.tabs.len() - 1;
        } else if index < self.active_index {
            self.active_index -= 1;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_manager_supports_new_close_switch_and_back_forward_history() {
        let mut mgr = TabManager::new(PathBuf::from("/home/lotus"));
        assert_eq!(mgr.tabs().len(), 1);
        assert!(
            mgr.active_mut()
                .navigate_to(PathBuf::from("/home/lotus/docs"))
        );
        assert!(mgr.active().can_go_back());
        assert!(!mgr.active().can_go_forward());

        assert!(mgr.active_mut().go_back());
        assert_eq!(mgr.active().current_dir, PathBuf::from("/home/lotus"));
        assert!(mgr.active().can_go_forward());

        assert!(mgr.active_mut().go_forward());
        assert_eq!(mgr.active().current_dir, PathBuf::from("/home/lotus/docs"));

        let second = mgr.open_tab(PathBuf::from("/tmp"));
        assert_eq!(second, 1);
        assert_eq!(mgr.tabs().len(), 2);
        assert!(mgr.select_tab(0));
        assert_eq!(mgr.active_index(), 0);

        assert!(mgr.close_tab(1));
        assert_eq!(mgr.tabs().len(), 1);
        // Never closes the final remaining tab.
        assert!(!mgr.close_tab(0));
    }
}
