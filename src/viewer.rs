//! How a file is shown: what it is, and a table with its sections, its imports or its exports.

use xm_plugin_api::guest::view::{Node, NodeId, NodeKind, Table, TableColumn, Tree};

use crate::summary::{Kind, Section, Summary};

const ROOT: NodeId = 1;
const ABOUT: NodeId = 2;
const PROBLEM: NodeId = 3;
const LISTS: NodeId = 4;
const TABLE: NodeId = 5;
/// The button of the first of [`List::ALL`]; the others follow.
const FIRST_BUTTON: NodeId = 10;

#[derive(Clone, Copy, PartialEq)]
enum List {
    Sections,
    Imports,
    Exports,
}

impl List {
    const ALL: [Self; 3] = [Self::Sections, Self::Imports, Self::Exports];
}

pub struct Viewer {
    summary: Summary,
    list: List,
    /// Another one each time the rows of the table are others.
    version: u64,
}

impl Viewer {
    pub fn new(summary: Summary) -> Self {
        Self {
            summary,
            list: List::Sections,
            version: 1,
        }
    }

    /// Takes the place of `old`, which showed the file as it was before.
    pub fn follow(&mut self, old: &Self) {
        self.list = old.list;
        self.version = old.version + 1;
    }

    /// Whether the click changed what is shown.
    pub fn click(&mut self, node: NodeId) -> bool {
        let button = node.checked_sub(FIRST_BUTTON);
        let list = button.and_then(|index| List::ALL.get(index as usize));
        match list {
            Some(list) if *list != self.list => {
                self.list = *list;
                self.version += 1;
                true
            }
            _ => false,
        }
    }

    pub fn tree(&self) -> Tree {
        let mut nodes = vec![node(ABOUT, NodeKind::Text(self.about()), &[])];
        if let Some(problem) = self.problem() {
            nodes.push(node(PROBLEM, NodeKind::Text(problem), &[]));
        }
        if self.summary.kind != Kind::Unknown {
            let mut buttons = Vec::new();
            for (id, list) in (FIRST_BUTTON..).zip(List::ALL) {
                buttons.push(id);
                nodes.push(node(id, NodeKind::Button(self.label(list)), &[]));
            }
            nodes.push(node(LISTS, NodeKind::Row, &buttons));
            nodes.push(node(TABLE, NodeKind::Table(self.table()), &[]));
        }
        let shown = [ABOUT, PROBLEM, LISTS, TABLE];
        let is_there = |id: &NodeId| nodes.iter().any(|node| node.id == *id);
        let children: Vec<_> = shown.into_iter().filter(is_there).collect();
        nodes.push(node(ROOT, NodeKind::Column, &children));
        Tree { root: ROOT, nodes }
    }

    /// The rows of the table from `first`, `count` at most.
    pub fn rows(&self, first: u64, count: u32) -> Vec<Vec<String>> {
        let places = first as usize..(first as usize).saturating_add(count as usize);
        let end = places.end.min(self.count(self.list));
        let places = places.start.min(end)..end;
        let items = match self.list {
            List::Sections => {
                return self.summary.sections[places].iter().map(section).collect();
            }
            List::Imports => &self.summary.imports[places],
            List::Exports => &self.summary.exports[places],
        };
        let row = |item: &crate::summary::Item| {
            let mut row = vec![item.name.clone(), item.kind.into()];
            if self.summary.kind == Kind::Module {
                row.push(item.ty.clone());
                if self.list == List::Imports {
                    row.insert(0, item.module.clone());
                }
            }
            row
        };
        items.iter().map(row).collect()
    }

    fn table(&self) -> Table {
        let is_module = self.summary.kind == Kind::Module;
        let columns: &[(&str, Option<u32>)] = match self.list {
            List::Sections => &[
                ("Section", None),
                ("Entries", Some(90)),
                ("Size", Some(110)),
                ("Starts at", Some(110)),
            ],
            List::Imports if is_module => &[
                ("Module", Some(240)),
                ("Name", None),
                ("Kind", Some(90)),
                ("Type", Some(300)),
            ],
            List::Exports if is_module => {
                &[("Name", None), ("Kind", Some(90)), ("Type", Some(300))]
            }
            List::Imports | List::Exports => &[("Name", None), ("Kind", Some(110))],
        };
        let column = |(title, width): &(&str, Option<u32>)| TableColumn {
            title: (*title).into(),
            width: *width,
        };
        Table {
            columns: columns.iter().map(column).collect(),
            row_count: self.count(self.list) as u64,
            header: true,
            version: self.version,
            sortable: false,
            sorted_by: None,
            filterable: false,
        }
    }

    fn count(&self, list: List) -> usize {
        match list {
            List::Sections => self.summary.sections.len(),
            List::Imports => self.summary.imports.len(),
            List::Exports => self.summary.exports.len(),
        }
    }

    /// What the button of a list says. The one that is shown has a dot.
    fn label(&self, list: List) -> String {
        let name = match list {
            List::Sections => "Sections",
            List::Imports => "Imports",
            List::Exports => "Exports",
        };
        let dot = if list == self.list { "● " } else { "" };
        format!("{dot}{name} ({})", self.count(list))
    }

    fn about(&self) -> String {
        let kind = match self.summary.kind {
            Kind::Unknown => "Not a WebAssembly file",
            Kind::Module => "WebAssembly module",
            Kind::Component => "WebAssembly component",
        };
        format!("{kind}, {}", size(self.summary.size))
    }

    fn problem(&self) -> Option<String> {
        if self.summary.kind == Kind::Unknown {
            return Some("It does not start with the bytes “\\0asm” and a version.".into());
        }
        if let Some(problem) = &self.summary.problem {
            let at = problem.offset;
            let of_section = |section: &&Section| section.range.contains(&at);
            let section = self.summary.sections.iter().find(of_section);
            let section = section.map(|it| format!(", in the section “{}”", it.name));
            return Some(format!(
                "Not valid: {}, at byte {at} ({at:#x}){}.",
                problem.message,
                section.unwrap_or_default()
            ));
        }
        match self.summary.unchecked {
            0 => None,
            count => Some(format!(
                "The code of {count} functions was not checked: the file is too large."
            )),
        }
    }
}

/// A tree with only a text, for a file that cannot be read.
pub fn message(text: String) -> Tree {
    Tree {
        root: ROOT,
        nodes: vec![node(ROOT, NodeKind::Text(text), &[])],
    }
}

fn section(section: &Section) -> Vec<String> {
    vec![
        section.name.clone(),
        section.count.map(|it| it.to_string()).unwrap_or_default(),
        size(section.range.end - section.range.start),
        format!("{:#x}", section.range.start),
    ]
}

fn size(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} B"),
        1_000..1_000_000 => format!("{:.1} KB", bytes as f64 / 1e3),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}

fn node(id: NodeId, kind: NodeKind, children: &[NodeId]) -> Node {
    Node {
        id,
        kind,
        children: children.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::summary;

    fn viewer(text: &str) -> Viewer {
        Viewer::new(summary::read(&wat::parse_str(text).unwrap(), || true))
    }

    /// The texts and the buttons, and the titles of the table.
    fn shown(viewer: &Viewer) -> Vec<String> {
        let mut shown = Vec::new();
        for node in viewer.tree().nodes {
            match node.kind {
                NodeKind::Text(text) | NodeKind::Button(text) => shown.push(text),
                NodeKind::Table(table) => {
                    shown.extend(table.columns.into_iter().map(|it| it.title));
                }
                _ => {}
            }
        }
        shown
    }

    #[test]
    fn a_click_on_a_list_shows_its_rows() {
        let mut viewer = viewer(r#"(module (import "a" "b" (func)) (memory (export "m") 1))"#);
        assert_eq!(viewer.rows(0, 1)[0][0], "types");
        assert!(viewer.click(FIRST_BUTTON + 1));
        assert_eq!(
            shown(&viewer),
            [
                "WebAssembly module, 35 B",
                "Sections (4)",
                "● Imports (1)",
                "Exports (1)",
                "Module",
                "Name",
                "Kind",
                "Type"
            ]
        );
        assert_eq!(viewer.rows(0, 100), [["a", "b", "function", "()"]]);
        // The same list again, and what is no button.
        assert!(!viewer.click(FIRST_BUTTON + 1) && !viewer.click(TABLE));
        assert!(viewer.click(FIRST_BUTTON + 2));
        assert_eq!(viewer.rows(0, 100), [["m", "memory", "1 or more pages"]]);
        assert!(viewer.rows(1, 100).is_empty() && viewer.rows(9, 100).is_empty());
    }

    #[test]
    fn a_file_read_again_stays_on_the_same_list_and_its_rows_are_asked_for_again() {
        let mut old = viewer(r#"(module (memory (export "m") 1))"#);
        old.click(FIRST_BUTTON + 2);
        let mut new = viewer(r#"(module (memory (export "new") 1))"#);
        new.follow(&old);
        assert_eq!(new.rows(0, 1)[0][0], "new");
        assert!(new.version > old.version);
    }

    #[test]
    fn a_problem_says_its_place_and_the_section() {
        let viewer = viewer("(module (func (result i32) (i64.const 1)))");
        let problem = viewer.problem().unwrap();
        assert!(problem.starts_with("Not valid: type mismatch"), "{problem}");
        assert!(problem.contains("(0x") && problem.ends_with("in the section “code”."));
        let text = Viewer::new(summary::read(b"some text", || true));
        assert_eq!(shown(&text).len(), 2);
    }
}
