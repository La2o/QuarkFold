//! Display-only hierarchy. Real indices always refer to the original member list.
use super::*;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct Tree {
    implied: Vec<Entry>,
    pub(super) flat: bool,
    children: HashMap<usize, Vec<usize>>,
    roots: Vec<usize>,
    expanded: HashSet<usize>,
    /// Folders to unfold in the next list, which can have other numbers.
    pub(super) unfold: Option<HashSet<String>>,
    loaded: HashSet<usize>,
    pub(super) guides: Vec<(usize, u32)>,
}

fn split(name: &str, archive: bool) -> Option<(&str, &str)> {
    if archive {
        name.trim_end_matches('/').rsplit_once('/')
    } else {
        name.rsplit_once(std::path::MAIN_SEPARATOR)
    }
}

pub(super) fn leaf(name: &str, archive: bool) -> &str {
    split(name, archive).map_or(name, |(_, leaf)| leaf)
}

/// Whether one of two paths in an archive lies below the other.
pub(super) fn nested(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim_end_matches('/'), b.trim_end_matches('/'));
    let (above, below) = if a.len() < b.len() { (a, b) } else { (b, a) };
    let rest = below.strip_prefix(above);
    rest.is_some_and(|rest| rest.starts_with('/'))
}

impl Tree {
    /// How many folders exist only as a part of longer names. Their numbers
    /// follow those of the entries.
    pub(super) fn implied(&self) -> usize {
        self.implied.len()
    }

    pub(crate) fn entry<'a>(&'a self, entries: &'a [Entry], id: usize) -> &'a Entry {
        entries
            .get(id)
            .unwrap_or_else(|| &self.implied[id - entries.len()])
    }

    /// Nothing for a number from an earlier list.
    pub(super) fn name<'a>(&'a self, entries: &'a [Entry], id: usize) -> Option<&'a str> {
        let entry = entries
            .get(id)
            .or_else(|| self.implied.get(id - entries.len()));
        entry.map(|e| e.name.as_str())
    }

    pub(super) fn open(&self, id: usize) -> bool {
        self.expanded.contains(&id)
    }

    pub(super) fn unfolded<'a>(&'a self, rows: &'a [Entry]) -> impl Iterator<Item = &'a str> {
        let ids = self.expanded.iter();
        ids.map(|&id| self.entry(rows, id).name.as_str())
    }

    pub(super) fn branch(&self, id: usize, archive: bool) -> bool {
        self.children.contains_key(&id) || (!archive && !self.loaded.contains(&id))
    }

    fn build(&mut self, rows: &[Entry], archive: bool, sort: Option<(Column, bool)>) {
        let first = self.roots.is_empty();
        self.implied.clear();
        self.children.clear();
        self.roots.clear();
        let mut dirs = HashMap::new();
        for (id, row) in rows.iter().enumerate().filter(|(_, e)| e.dir) {
            dirs.entry(row.name.trim_end_matches('/')).or_insert(id);
        }
        // ZIP writers may omit every directory entry. Resolve these prefixes
        // once, even when a child precedes its explicit directory.
        if archive {
            // Deep paths in untrusted input can otherwise amplify a few bytes
            // into quadratic storage for implied prefixes. Fall back to the
            // original full-path view without hiding any entries.
            let mut budget = (1 << 20) + rows.iter().map(|r| r.name.len()).sum::<usize>();
            for row in rows {
                let mut path = row.name.as_str();
                while let Some((parent, _)) = split(path, true) {
                    if parent.is_empty() || dirs.contains_key(parent) {
                        break;
                    }
                    let cost = parent.len() + 96;
                    if cost > budget {
                        *self = Self {
                            flat: true,
                            ..Self::default()
                        };
                        return;
                    }
                    budget -= cost;
                    dirs.insert(parent, rows.len() + self.implied.len());
                    self.implied.push(Entry {
                        name: parent.into(),
                        dir: true,
                        size: 0,
                    });
                    path = parent;
                }
            }
        }
        for (id, e) in rows.iter().chain(&self.implied).enumerate() {
            if let Some(parent) = split(&e.name, archive).and_then(|(p, _)| dirs.get(p)) {
                self.children.entry(*parent).or_default().push(id);
            } else {
                self.roots.push(id);
            }
        }
        let (column, desc) = sort.unwrap_or((Column::Name, false));
        for list in self.children.values_mut().chain([&mut self.roots]) {
            if list.len() < 2 {
                continue;
            }
            let entry = |i: usize| rows.get(i).unwrap_or_else(|| &self.implied[i - rows.len()]);
            let name = |i| leaf(&entry(i).name, archive);
            list.sort_by_cached_key(|&i| {
                let e = entry(i);
                let key = match column {
                    Column::Name => name(i).to_lowercase(),
                    Column::Kind if !e.dir => browser::kind(Path::new(name(i))),
                    _ => String::new(),
                };
                let size = if column == Column::Size { e.size } else { 0 };
                (!e.dir, key, size)
            });
            if desc {
                let n = list.partition_point(|&i| entry(i).dir);
                list[..n].reverse();
                list[n..].reverse();
            }
        }
        if let Some(names) = self.unfold.take() {
            let entry = |i: usize| rows.get(i).unwrap_or_else(|| &self.implied[i - rows.len()]);
            let folders = self.children.keys().copied();
            self.expanded = folders
                .filter(|&i| names.contains(entry(i).name.trim_end_matches('/')))
                .collect();
        } else if first
            && archive
            && self.roots.len() == 1
            && self.children.contains_key(&self.roots[0])
        {
            self.expanded.insert(self.roots[0]);
        }
    }

    fn flatten(&mut self, visible: &mut Vec<usize>) {
        visible.clear();
        self.guides.clear();
        let mut stack: Vec<_> = self
            .roots
            .iter()
            .rev()
            .map(|&i| (i, 0usize, 0u32))
            .collect();
        while let Some((id, depth, lines)) = stack.pop() {
            visible.push(id);
            self.guides.push((depth, lines));
            if self.open(id)
                && let Some(children) = self.children.get(&id)
            {
                // Bit n continues the vertical guide when a sibling at depth n+1 follows.
                let bit = 1u32.checked_shl(depth as u32).unwrap_or(0);
                stack.extend(children.iter().rev().enumerate().map(|(i, &child)| {
                    (child, depth + 1, if i == 0 { lines } else { lines | bit })
                }));
            }
        }
    }
}

impl App {
    pub(super) fn refresh_rows(&mut self) {
        if self.cached_query.as_ref() == Some(&self.search) {
            return;
        }
        self.anchor = None;
        // Another filter shows another list. Sorting only moves the rows.
        let moved = self.cached_query.is_none();
        if !moved {
            self.keys.cursor = None;
        }
        if self.search.is_empty() && !self.tree.flat {
            self.tree
                .build(&self.rows, self.archive.is_some(), self.sort);
            if !self.tree.flat {
                self.tree.flatten(&mut self.visible_rows);
            }
        }
        if self.tree.flat || !self.search.is_empty() {
            let query = self.search.to_lowercase();
            self.visible_rows.clear();
            self.visible_rows.extend(
                self.rows
                    .iter()
                    .enumerate()
                    .filter_map(|(i, row)| row.name.to_lowercase().contains(&query).then_some(i)),
            );
            self.order_visible();
        }
        if moved {
            self.scroll_to = self.marked_row();
        }
        self.cached_query = Some(self.search.clone());
    }

    /// Whether this is a folder that can be unfolded in the list. A filtered
    /// list has no folders to unfold.
    pub(super) fn unfolds(&self, id: usize) -> bool {
        let hierarchy = self.search.is_empty() && !self.tree.flat;
        hierarchy
            && self.tree.entry(&self.rows, id).dir
            && self.tree.branch(id, self.archive.is_some())
    }

    pub(super) fn toggle_branch(&mut self, id: usize) {
        self.anchor = None;
        if self.tree.expanded.remove(&id) {
            self.tree.flatten(&mut self.visible_rows);
            // Collapsed selections must never be passed invisibly to Add or Edit.
            let visible: HashSet<_> = self.visible_rows.iter().copied().collect();
            self.selected.retain(|i| visible.contains(i));
            return;
        }
        if self.archive.is_none() && !self.tree.loaded.contains(&id) {
            let prefix = Path::new(&self.rows[id].name);
            match Self::directory(&self.folder.join(prefix), prefix) {
                Ok(children) => self.rows.extend(children),
                Err(e) => {
                    self.error = Some(e.to_string());
                    return;
                }
            }
            self.tree.loaded.insert(id);
            self.tree.build(&self.rows, false, self.sort);
        }
        self.tree.expanded.insert(id);
        self.tree.flatten(&mut self.visible_rows);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ctx: &Context) -> App {
        let mut app = App::with_args(ctx, std::iter::empty());
        app.reset();
        app.archive = Some("bundle.qfold".into());
        app.archive_indexed = true;
        app.rows = [
            ("project/notes/z.txt", false),
            ("project/src/lib.rs", false),
            ("project/notes/a.txt", false),
            ("project/src", true),
        ]
        .into_iter()
        .map(|(n, dir)| Entry {
            name: n.into(),
            dir,
            size: 0,
        })
        .collect();
        app.refresh_rows();
        app
    }

    #[test]
    fn implied_directories_never_change_member_ids_or_filter_paths() {
        let mut app = sample(&Context::default());
        let nodes = app.visible_rows.clone();
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[2], 3);
        app.toggle_branch(nodes[1]);
        assert_eq!(app.visible_rows, [nodes[0], nodes[1], 2, 0, 3]);
        app.selected.insert(2);
        app.sort_rows(Column::Name);
        app.refresh_rows();
        assert_eq!(app.visible_rows, [nodes[0], 3, nodes[1], 0, 2]);
        let Task::ExtractSelected(_, _, names) =
            app.extract_task("bundle.qfold".into(), "output".into())
        else {
            panic!()
        };
        assert_eq!(names, ["project/notes/a.txt"]);
        app.toggle_branch(nodes[1]);
        assert!(app.selected.is_empty());
        app.search = "a.txt".into();
        app.refresh_rows();
        assert_eq!(app.visible_rows, [2]);
        app.search.clear();
        app.refresh_rows();
        assert_eq!(app.visible_rows, [nodes[0], 3, nodes[1]]);
    }

    #[test]
    fn deeply_nested_archive_is_bounded_and_keeps_full_paths() {
        let mut app = sample(&Context::default());
        app.reset();
        app.rows.truncate(1);
        app.rows[0].name = "a/".repeat(2000) + "f";
        app.refresh_rows();
        assert!(app.tree.flat && app.tree.implied.is_empty());
        assert_eq!(app.visible_rows, [0]);
    }

    #[test]
    fn local_expansion_is_lazy_and_add_deduplicates_subtrees() -> std::io::Result<()> {
        let mut app = sample(&Context::default());
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path().join("one");
        fs::create_dir(&dir)?;
        fs::write(dir.join("a.txt"), b"a")?;
        app.browse(tmp.path().into());
        app.refresh_rows();
        assert_eq!(app.rows.len(), 1);
        app.toggle_branch(0);
        app.selected.insert(1);
        assert_eq!(app.inputs(), [dir.join("a.txt")]);
        app.selected.insert(0);
        assert_eq!(app.inputs(), [dir]);
        app.toggle_branch(0);
        assert_eq!(app.selected, BTreeSet::from([0]));
        app.toggle_branch(0);
        assert_eq!(app.visible_rows, [0, 1]);
        Ok(())
    }

    #[test]
    fn arrow_expands_without_selecting_at_minimum_size_in_both_themes() {
        for dark in [false, true] {
            let ctx = Context::default();
            let mut app = sample(&ctx);
            app.dark = dark;
            let mut render = |events| {
                ctx.run(
                    RawInput {
                        events,
                        ..compact_input(1.)
                    },
                    |ctx| app.panels(ctx),
                )
            };
            let _ = render(vec![]);
            let output = render(vec![]);
            let mut pos = visible_label(&output, "notes");
            pos.x = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == "notes" => Some(t.pos.x - 39.),
                    _ => None,
                })
                .unwrap();
            for pressed in [true, false] {
                let _ = render(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            let output = render(vec![]);
            visible_label(&output, "a.txt");
            assert!(app.selected.is_empty());
        }
    }
}
