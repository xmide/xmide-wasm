//! How a file is shown: what it is, and a table with its sections, its imports or its exports,
//! or a part of its text.

use xm_plugin_api::guest::view::{Node, NodeId, NodeKind, Table, TableColumn, TextInput, Tree};

use crate::summary::{Kind, Module, Section, Summary};
use crate::text::{self, PART, Part};

const ROOT: NodeId = 1;
const ABOUT: NodeId = 2;
const PROBLEM: NodeId = 3;
const LISTS: NodeId = 4;
const TABLE: NodeId = 5;
const MODULES: NodeId = 6;
/// The button of the first of [`List::ALL`]; the others follow.
const FIRST_BUTTON: NodeId = 10;
const FUNCTION: NodeId = 20;
const FIELD: NodeId = 21;
const SHOW: NodeId = 22;
const PLACE: NodeId = 23;
const LINES: NodeId = 24;
const PREVIOUS: NodeId = 25;
const NEXT: NodeId = 26;
const NOTE: NodeId = 27;
const MODULE: NodeId = 28;
const MODULE_NAME: NodeId = 29;
const WHOLE: NodeId = 30;
/// What scrolls, with the text in it. Others for each text, which starts at its top: the IDE
/// keeps how far a node was scrolled.
const FIRST_TEXT: NodeId = 100;
/// The first item of the list of modules, far from the ones above.
const FIRST_MODULE: NodeId = 1 << 31;

#[derive(Clone, Copy, PartialEq)]
enum List {
    Sections,
    Imports,
    Exports,
    Modules,
    Wit,
    Text,
}

impl List {
    const ALL: [Self; 6] = [
        Self::Sections,
        Self::Imports,
        Self::Exports,
        Self::Modules,
        Self::Wit,
        Self::Text,
    ];
}

pub struct Viewer {
    summary: Summary,
    list: List,
    /// Another one each time the rows of the table, or the text, are others.
    version: u64,
    /// The part of the text that is shown, once it was written, and its first line.
    part: Option<Part>,
    first: usize,
    /// Which of the modules of a component the text is of, if not of all of it.
    module: Option<usize>,
    /// The function whose text is shown, all if empty, and what is in the field for it.
    function: String,
    typed: String,
}

impl Viewer {
    pub fn new(summary: Summary) -> Self {
        Self {
            summary,
            list: List::Sections,
            version: 1,
            part: None,
            first: 0,
            module: None,
            function: String::new(),
            typed: String::new(),
        }
    }

    /// Whether a file of this kind has it.
    fn has(&self, list: List) -> bool {
        !matches!(list, List::Modules | List::Wit) || self.summary.kind == Kind::Component
    }

    /// Takes the place of `old`, which showed the file as it was before.
    pub fn follow(&mut self, old: &Self) {
        if self.has(old.list) {
            self.list = old.list;
        }
        self.version = old.version + 1;
        // The same module, unless it is gone: another one would be a surprise.
        let name =
            |viewer: &Self, index: usize| Some(viewer.summary.modules.get(index)?.name.clone());
        self.module = old.module.filter(|it| name(self, *it) == name(old, *it));
        if self.module != old.module {
            return;
        }
        self.first = old.first;
        self.function = old.function.clone();
        self.typed = old.typed.clone();
    }

    pub fn typed(&mut self, node: NodeId, value: String) {
        if node == FIELD {
            self.typed = value;
        }
    }

    /// Whether [`Self::write`] is to be called before the tree is shown.
    pub fn needs_text(&self) -> bool {
        matches!(self.list, List::Wit | List::Text) && self.part.is_none()
    }

    /// Writes the part of the text to show, from what is in the file, for as long as
    /// `has_time` says so.
    pub fn write(&mut self, bytes: Result<&[u8], String>, mut has_time: impl FnMut() -> bool) {
        let function = match self.is_of_module() {
            true => self.function.as_str(),
            false => "",
        };
        let bytes = bytes.and_then(|bytes| match self.chosen() {
            None => Ok(bytes),
            Some(Module { range, .. }) => bytes
                .get(range.start as usize..range.end as usize)
                .ok_or_else(|| "The file ends before the end of this module.".into()),
        });
        let mut write = |first| match &bytes {
            Err(error) => Part {
                note: Some(error.clone()),
                ..Part::default()
            },
            Ok(bytes) if self.list == List::Wit => text::wit(bytes, first),
            Ok(bytes) => text::wat(bytes, first, function, &mut has_time),
        };
        let mut part = write(self.first);
        // The file became shorter.
        if self.first >= part.lines && self.first > 0 {
            self.first = 0;
            part = write(0);
        }
        self.part = Some(part);
    }

    /// Whether the click changed what is shown.
    pub fn click(&mut self, node: NodeId) -> bool {
        let button = node.checked_sub(FIRST_BUTTON);
        let list = button.and_then(|index| List::ALL.get(index as usize));
        match (node, list) {
            (_, Some(list)) if *list != self.list && self.has(*list) => {
                self.list = *list;
                self.first = 0;
            }
            (FIRST_MODULE.., _) => {
                let index = (node - FIRST_MODULE) as usize;
                if index >= self.summary.modules.len() {
                    return false;
                }
                self.list = List::Text;
                self.choose(Some(index));
            }
            (WHOLE, _) => self.choose(None),
            (SHOW, _) => {
                self.function = self.typed.clone();
                self.first = 0;
            }
            (NEXT, _) => self.first += PART,
            (PREVIOUS, _) => self.first = self.first.saturating_sub(PART),
            _ => return false,
        }
        self.part = None;
        self.version += 1;
        true
    }

    /// Shows the text of a module of the component, or of all of it, from its start.
    fn choose(&mut self, module: Option<usize>) {
        self.module = module;
        self.first = 0;
        self.function.clear();
        self.typed.clear();
    }

    /// The module of the component whose text is shown. The WIT is always of all of it.
    fn chosen(&self) -> Option<&Module> {
        let index = self.module.filter(|_| self.list == List::Text)?;
        self.summary.modules.get(index)
    }

    /// Whether the text is of one module, so that a number says which function is meant.
    fn is_of_module(&self) -> bool {
        let is_text = self.list == List::Text;
        is_text && (self.summary.kind == Kind::Module || self.chosen().is_some())
    }

    pub fn tree(&self) -> Tree {
        let mut nodes = vec![node(ABOUT, NodeKind::Text(self.about()), &[])];
        if let Some(problem) = self.problem() {
            nodes.push(node(PROBLEM, NodeKind::Text(problem), &[]));
        }
        if self.summary.kind != Kind::Unknown {
            let mut buttons = Vec::new();
            for (id, list) in (FIRST_BUTTON..).zip(List::ALL) {
                if self.has(list) {
                    buttons.push(id);
                    nodes.push(node(id, NodeKind::Button(self.label(list)), &[]));
                }
            }
            nodes.push(node(LISTS, NodeKind::Row, &buttons));
            match &self.part {
                Some(part) => self.add_text(part, &mut nodes),
                None if self.list == List::Modules => self.add_modules(&mut nodes),
                None => nodes.push(node(TABLE, NodeKind::Table(self.table()), &[])),
            }
        }
        let text = self.text_node();
        let shown = [
            ABOUT, PROBLEM, LISTS, TABLE, MODULES, MODULE, FUNCTION, PLACE, NOTE, text,
        ];
        let is_there = |id: &NodeId| nodes.iter().any(|node| node.id == *id);
        let children: Vec<_> = shown.into_iter().filter(is_there).collect();
        nodes.push(node(ROOT, NodeKind::Column, &children));
        Tree { root: ROOT, nodes }
    }

    /// What scrolls the text that is shown now.
    fn text_node(&self) -> NodeId {
        FIRST_TEXT + 2 * self.version as NodeId
    }

    fn add_modules(&self, nodes: &mut Vec<Node>) {
        let mut items = Vec::new();
        for (id, module) in (FIRST_MODULE..).zip(&self.summary.modules) {
            let text = format!("{}, at {:#x}", describe(module), module.range.start);
            nodes.push(node(id, NodeKind::Text(text), &[]));
            items.push(id);
        }
        nodes.push(node(MODULES, NodeKind::List, &items));
    }

    fn add_text(&self, part: &Part, nodes: &mut Vec<Node>) {
        if let Some(module) = self.chosen() {
            let name = NodeKind::Text(format!("Module {}", describe(module)));
            nodes.push(node(MODULE_NAME, name, &[]));
            let whole = NodeKind::Button("Whole Component".into());
            nodes.push(node(WHOLE, whole, &[]));
            nodes.push(node(MODULE, NodeKind::Row, &[MODULE_NAME, WHOLE]));
        }
        if self.is_of_module() {
            let field = TextInput {
                value: self.typed.clone(),
                placeholder: Some("Only one function: its number or its name".into()),
            };
            nodes.push(node(FIELD, NodeKind::TextInput(field), &[]));
            nodes.push(node(SHOW, NodeKind::Button("Show".into()), &[]));
            nodes.push(node(FUNCTION, NodeKind::Row, &[FIELD, SHOW]));
        }
        if part.lines > PART {
            let last = part.lines.min(self.first + PART);
            let more = if part.note.is_some() { " or more" } else { "" };
            let lines = format!("Lines {} to {last} of {}{more}", self.first + 1, part.lines);
            nodes.push(node(LINES, NodeKind::Text(lines), &[]));
            let mut row = vec![LINES];
            let (has_previous, has_next) = (self.first > 0, last < part.lines);
            for (id, label, is_there) in [
                (PREVIOUS, "Previous", has_previous),
                (NEXT, "Next", has_next),
            ] {
                if is_there {
                    row.push(id);
                    nodes.push(node(id, NodeKind::Button(label.into()), &[]));
                }
            }
            nodes.push(node(PLACE, NodeKind::Row, &row));
        }
        if let Some(note) = &part.note {
            nodes.push(node(NOTE, NodeKind::Text(note.clone()), &[]));
        }
        if !part.text.is_empty() {
            // As code in Markdown the IDE colours it, and it can be selected and copied.
            let language = if self.list == List::Wit { "wit" } else { "wat" };
            let code = format!("``````{language}\n{}``````", part.text);
            let scrolling = self.text_node();
            nodes.push(node(scrolling + 1, NodeKind::Markdown(code), &[]));
            nodes.push(node(scrolling, NodeKind::List, &[scrolling + 1]));
        }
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
            List::Modules | List::Wit | List::Text => return Vec::new(),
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
            List::Modules | List::Wit | List::Text => &[],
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
            List::Modules => self.summary.modules.len(),
            List::Wit | List::Text => 0,
        }
    }

    /// What the button of a list says. The one that is shown has a dot.
    fn label(&self, list: List) -> String {
        let dot = if list == self.list { "● " } else { "" };
        let name = match list {
            List::Sections => "Sections",
            List::Imports => "Imports",
            List::Exports => "Exports",
            List::Modules => "Modules",
            List::Wit => return format!("{dot}WIT"),
            List::Text => return format!("{dot}Text"),
        };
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

fn describe(module: &Module) -> String {
    let name = match module.name.as_str() {
        "" => "without a name",
        name => name,
    };
    format!("{name}, {}", size(module.range.end - module.range.start))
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
                NodeKind::Text(text) | NodeKind::Button(text) | NodeKind::Markdown(text) => {
                    shown.push(text);
                }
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
                "Text",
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
    fn the_text_is_shown_in_parts_and_one_function_of_it() {
        let functions = "(func)".repeat(PART);
        let text = format!("(module (func $first (nop)) {functions})");
        let bytes = wat::parse_str(text).unwrap();
        let mut viewer = Viewer::new(summary::read(&bytes, || true));
        let mut click = |node| {
            assert!(viewer.click(node) && viewer.needs_text());
            viewer.write(Ok(&bytes), || true);
            shown(&viewer)[4..].to_vec()
        };
        // No WIT: it is a module.
        let first = click(FIRST_BUTTON + 5);
        assert_eq!(
            first[..4],
            ["● Text", "Show", "Lines 1 to 500 of 506", "Next"]
        );
        assert!(first[4].starts_with("``````wat\n(module\n"), "{}", first[4]);
        let second = click(NEXT);
        assert_eq!(second[2..4], ["Lines 501 to 506 of 506", "Previous"]);
        assert!(second[4].ends_with("\n)\n``````"), "{}", second[4]);

        viewer.typed(FIELD, "first".into());
        assert!(viewer.click(SHOW));
        viewer.write(Ok(&bytes), || true);
        let one = "``````wat\n  (func $first (;0;) (type 0)\n    nop\n  )\n``````";
        assert_eq!(shown(&viewer)[4..], ["● Text", "Show", one]);
        assert!(!viewer.click(FIRST_BUTTON + 3) && !viewer.click(FIRST_BUTTON + 4));

        // Built again as a component, which has no such button for the function.
        let mut new = self::viewer("(component)");
        new.follow(&viewer);
        assert!(new.needs_text());
        new.write(Ok(&wat::parse_str("(component)").unwrap()), || true);
        assert!(shown(&new)[7].starts_with("``````wat\n(component"));
        new.write(Err("cannot read it".into()), || true);
        let expected = ["Modules (0)", "WIT", "● Text", "cannot read it"];
        assert_eq!(shown(&new)[4..], expected);
    }

    #[test]
    fn a_module_of_a_component_is_chosen_and_then_a_function_of_it() {
        let parse = |second: &str| {
            let text = format!(
                r#"(component
                    (core module $one (func $f (nop)))
                    (component (core module ${second} (func $f (drop (i32.const 2)))))
                    (core module (func)))"#
            );
            let bytes = wat::parse_str(text).unwrap();
            (Viewer::new(summary::read(&bytes, || true)), bytes)
        };
        let (mut viewer, bytes) = parse("two");
        assert!(viewer.click(FIRST_BUTTON + 3) && !viewer.needs_text());
        let list = shown(&viewer);
        assert_eq!(list[4], "● Modules (3)");
        assert!(list[7].starts_with("one, ") && list[8].starts_with("two, "));
        assert!(list[9].starts_with("without a name, "), "{list:?}");
        assert!(!viewer.click(FIRST_MODULE + 3));

        let mut click = |node| {
            assert!(viewer.click(node) && viewer.needs_text());
            viewer.write(Ok(&bytes), || true);
            shown(&viewer)[6..].to_vec()
        };
        let two = click(FIRST_MODULE + 1);
        assert!(two[1].starts_with("Module two, "), "{two:?}");
        assert_eq!(two[2..4], ["Whole Component", "Show"]);
        assert!(
            two[4].starts_with("``````wat\n(module $two\n"),
            "{}",
            two[4]
        );
        viewer.typed(FIELD, "f".into());
        let mut click = |node| {
            assert!(viewer.click(node) && viewer.needs_text());
            viewer.write(Ok(&bytes), || true);
            shown(&viewer)[6..].to_vec()
        };
        let function = click(SHOW).pop().unwrap();
        assert!(function.starts_with("``````wat\n  (func $f (;0;)"));
        assert!(function.contains("i32.const 2"), "{function}");

        // Built again: the same function, or the whole if there is no such module.
        let (mut same, bytes_of_same) = parse("two");
        same.follow(&viewer);
        same.write(Ok(&bytes_of_same), || true);
        assert_eq!(shown(&same).pop().unwrap(), function);
        // The file ends before the module does.
        same.write(Ok(&bytes_of_same[..20]), || true);
        assert!(shown(&same).pop().unwrap().starts_with("The file ends"));
        let (mut other, bytes_of_other) = parse("three");
        other.follow(&viewer);
        other.write(Ok(&bytes_of_other), || true);
        assert!(shown(&other)[7].starts_with("``````wat\n(component"));

        assert!(viewer.click(WHOLE));
        viewer.write(Ok(&bytes), || true);
        assert!(shown(&viewer)[7].starts_with("``````wat\n(component"));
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
