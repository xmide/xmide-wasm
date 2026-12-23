//! The text of a file, WAT or WIT, a part at a time: that of a file of some MB has hundreds of
//! thousands of lines. All of it is written each time, and only the lines of the part are kept.

use std::io;

use wasmparser::{ExternalKind, KnownCustom, Name, Parser, Payload, TypeRef};
use wasmprinter::Print;
use wit_component::{DecodedWasm, WitPrinter};

/// How many lines a part has at most.
pub const PART: usize = 500;

/// Longer lines are cut: all of the data of a module can be in one.
const LONGEST: usize = 400;

/// How the first line of a function starts.
const FUNCTION: &str = "  (func ";

/// Lines written between two looks at the time.
const LOOK: usize = 4096;

/// How many names are said when none is the one that was asked for.
const CLOSE: usize = 8;

#[derive(Debug, Default, PartialEq)]
pub struct Part {
    pub text: String,
    /// How many lines the whole has, as far as it was written.
    pub lines: usize,
    /// Why it has not all, or what else there is to say.
    pub note: Option<String>,
}

/// The lines from `first` of the WIT of a component.
pub fn wit(bytes: &[u8], first: usize) -> Part {
    let mut lines = Lines::new(first, None, || true);
    let result = write_wit(bytes).and_then(|text| Ok(lines.write_str(&text)?));
    lines.end(result)
}

fn write_wit(bytes: &[u8]) -> anyhow::Result<String> {
    let decoded: DecodedWasm = wit_component::decode(bytes)?;
    let (all, main) = (decoded.resolve(), decoded.package());
    let others = all.packages.iter().map(|(id, _)| id);
    let others: Vec<_> = others.filter(|id| *id != main).collect();
    let mut printer = WitPrinter::default();
    printer.print(all, main, &others)?;
    Ok(printer.output.to_string())
}

/// The lines from `first` of the WAT of a file, or of the one function of a module that
/// `function` says: its number, its name or the name it is exported by. For as long as
/// `has_time` says so.
pub fn wat(bytes: &[u8], first: usize, function: &str, has_time: impl FnMut() -> bool) -> Part {
    let function = function.trim();
    let print = |bytes: &[u8], function| {
        let mut lines = Lines::new(first, function, has_time);
        let result = wasmprinter::Config::new().print(bytes, &mut lines);
        lines.end(result)
    };
    if function.is_empty() {
        return print(bytes, None);
    }
    match find(bytes, function.trim_start_matches('$')) {
        Ok(index) => print(&with_only(bytes, index), Some(index)),
        Err(note) => Part {
            note: Some(note),
            ..Part::default()
        },
    }
}

/// The number of the function with this number or name, or what to say if there is none.
fn find(bytes: &[u8], function: &str) -> Result<u32, String> {
    if let Ok(index) = function.parse() {
        return Ok(index);
    }
    let mut close = Vec::new();
    let mut is_it = |name: &str| {
        if name.contains(function) && close.len() < CLOSE && !close.iter().any(|it| it == name) {
            close.push(name.to_owned());
        }
        name == function
    };
    for payload in Parser::new(0).parse_all(bytes).map_while(Result::ok) {
        match payload {
            Payload::ExportSection(exports) => {
                let exports = exports.into_iter().map_while(Result::ok);
                let mut functions = exports.filter(|it| it.kind == ExternalKind::Func);
                if let Some(export) = functions.find(|it| is_it(it.name)) {
                    return Ok(export.index);
                }
            }
            Payload::CustomSection(section) => {
                let KnownCustom::Name(names) = section.as_known() else {
                    continue;
                };
                for names in names.into_iter().map_while(Result::ok) {
                    let Name::Function(names) = names else {
                        continue;
                    };
                    let mut names = names.into_iter().map_while(Result::ok);
                    if let Some(naming) = names.find(|it| is_it(it.name)) {
                        return Ok(naming.index);
                    }
                }
            }
            _ => {}
        }
    }
    Err(match close.is_empty() {
        true => format!("No function is called “{function}”."),
        false => format!(
            "No function is called “{function}”. With it in their names: {}.",
            close.join(", ")
        ),
    })
}

/// The module with no code in its functions but in the one with this number, and without its
/// data: writing all of a large one to come to a function near its end would take too long.
fn with_only(bytes: &[u8], index: u32) -> Vec<u8> {
    let mut module = bytes[..bytes.len().min(8)].to_vec();
    let (mut next, mut count, mut left) = (0, 0, 0);
    let mut code = Vec::new();
    for payload in Parser::new(0).parse_all(bytes).map_while(Result::ok) {
        if let Payload::ImportSection(imports) = &payload {
            let imports = imports.clone().into_imports().map_while(Result::ok);
            let is_function = |ty| matches!(ty, TypeRef::Func(_) | TypeRef::FuncExact(_));
            next = imports.filter(|it| is_function(it.ty)).count() as u32;
        }
        match &payload {
            Payload::CodeSectionStart { count: all, .. } => (count, left) = (*all, *all),
            Payload::CodeSectionEntry(body) => {
                // No local variables, and the end.
                let empty: &[u8] = &[0, 0x0b];
                let body = body.as_bytes();
                add_sized(&mut code, if next == index { body } else { empty });
                next += 1;
                left -= 1;
                if left == 0 {
                    let mut section = Vec::new();
                    add_number(&mut section, count as usize);
                    section.append(&mut code);
                    module.push(10);
                    add_sized(&mut module, &section);
                }
            }
            Payload::DataSection(_) | Payload::DataCountSection { .. } => {}
            // Of the others only the names are of use, and some speak of places in the code.
            Payload::CustomSection(section) if section.name() != "name" => {}
            other => {
                if let Some((id, range)) = other.as_section() {
                    module.push(id);
                    add_sized(
                        &mut module,
                        &bytes[range.start as usize..range.end as usize],
                    );
                }
            }
        }
    }
    module
}

fn add_sized(to: &mut Vec<u8>, bytes: &[u8]) {
    add_number(to, bytes.len());
    to.extend_from_slice(bytes);
}

/// As WebAssembly writes its numbers: seven bits in each byte, the lowest first.
fn add_number(to: &mut Vec<u8>, mut number: usize) {
    while number >= 0x80 {
        to.push(number as u8 | 0x80);
        number >>= 7;
    }
    to.push(number as u8);
}

/// Is given a text and keeps the lines of a part.
struct Lines<T> {
    part: Part,
    first: usize,
    /// The line that is being written, and whether there was more of it than is kept.
    line: String,
    is_cut: bool,
    /// The number of the function whose lines are kept, if not all are.
    function: Option<u32>,
    place: Place,
    /// All lines, also those that are not of the function.
    written: usize,
    has_time: T,
    is_late: bool,
}

/// Where the function that was asked for is.
#[derive(PartialEq)]
enum Place {
    Ahead,
    Here,
    Behind,
}

impl<T: FnMut() -> bool> Lines<T> {
    fn new(first: usize, function: Option<u32>, has_time: T) -> Self {
        Self {
            part: Part::default(),
            first,
            line: String::new(),
            is_cut: false,
            function,
            place: Place::Ahead,
            written: 0,
            has_time,
            is_late: false,
        }
    }

    fn end_line(&mut self) -> io::Result<()> {
        let mut line = std::mem::take(&mut self.line);
        if std::mem::take(&mut self.is_cut) {
            close_line(&mut line);
        }
        self.written += 1;
        if self.is_of_function(&line) {
            let places = self.first..self.first + PART;
            if places.contains(&self.part.lines) {
                self.part.text.push_str(&line);
                self.part.text.push('\n');
            }
            self.part.lines += 1;
        }
        self.is_late = self.written.is_multiple_of(LOOK) && !(self.has_time)();
        match self.is_late || self.place == Place::Behind {
            true => Err(io::Error::other("no more is needed")),
            false => Ok(()),
        }
    }

    /// Whether the line is one to show: any, if no function was asked for.
    fn is_of_function(&mut self, line: &str) -> bool {
        let Some(function) = self.function else {
            return true;
        };
        if self.place == Place::Here {
            // What is in it is further in, and its end is as far in as its start.
            if !line.starts_with("    ") {
                self.place = Place::Behind;
            }
            return self.place == Place::Here || line == "  )";
        }
        if number_of(line) != Some(function) {
            return false;
        }
        self.place = Place::Here;
        true
    }

    fn end(mut self, result: anyhow::Result<()>) -> Part {
        if !self.line.is_empty() && self.place != Place::Behind {
            // An error for having enough is none.
            let _ = self.end_line();
        }
        self.part.note = match (&self.function, result) {
            _ if self.is_late => Some("The file is too large to write all of it.".into()),
            (Some(_), _) if self.place != Place::Ahead => None,
            (_, Err(error)) => Some(format!("It cannot all be written: {error}.")),
            (Some(function), Ok(())) => {
                Some(format!("No function with code has the number {function}."))
            }
            (None, Ok(())) => None,
        };
        self.part
    }
}

impl<T: FnMut() -> bool> Print for Lines<T> {
    fn write_str(&mut self, text: &str) -> io::Result<()> {
        for (index, piece) in text.split('\n').enumerate() {
            if index > 0 {
                self.end_line()?;
            }
            // The number of a function is after its name, which can be longer than that.
            let longest = match self.line.starts_with(FUNCTION) {
                true => usize::MAX,
                false => LONGEST,
            };
            let room = longest.saturating_sub(self.line.len());
            let end = piece.floor_char_boundary(room);
            self.line.push_str(&piece[..end]);
            self.is_cut |= end < piece.len();
        }
        Ok(())
    }
}

/// Ends a line that was cut so that the colours of the next ones are right: with the quote and
/// the parentheses it lacks.
fn close_line(line: &mut String) {
    line.truncate(line.trim_end_matches('\\').len());
    let (mut is_text, mut depth) = (false, 0usize);
    for character in line.chars() {
        match character {
            '"' => is_text = !is_text,
            '(' if !is_text => depth += 1,
            ')' if !is_text => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    line.push_str(if is_text { "…\"" } else { "…" });
    line.extend(std::iter::repeat_n(')', depth));
}

/// The number of the function that starts at a line, as in `  (func $name (;5;) (type 0)`.
fn number_of(line: &str) -> Option<u32> {
    let (_, rest) = line.strip_prefix(FUNCTION)?.split_once("(;")?;
    rest.split_once(";)")?.0.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module() -> Vec<u8> {
        let text = r#"(module
            (func $first (export "one") (result i32) (i32.const 1))
            (func $second (block (nop)))
            (func (export "last")))"#;
        wat::parse_str(text).unwrap()
    }

    #[test]
    fn a_text_is_given_in_parts() {
        let functions = "(func)".repeat(PART + 100);
        let bytes = wat::parse_str(format!("(module {functions})")).unwrap();
        let first = wat(&bytes, 0, "", || true);
        let second = wat(&bytes, PART, "", || true);
        assert_eq!(first.text.lines().count(), PART);
        assert_eq!(first.lines, second.lines);
        let whole = wasmprinter::print_bytes(&bytes).unwrap();
        assert_eq!(first.text + &second.text, whole);
        assert_eq!(wat(&bytes, 9 * PART, "", || true).text, "");
    }

    #[test]
    fn one_function_is_found_by_number_name_or_export() {
        let bytes = module();
        let first = "  (func $first (;0;) (type 0) (result i32)\n    i32.const 1\n  )\n";
        for asked in ["0", "first", "$first", " one "] {
            assert_eq!(wat(&bytes, 0, asked, || true).text, first, "{asked}");
        }
        let second = wat(&bytes, 0, "second", || true);
        assert!(second.text.contains("block") && second.text.ends_with("    end\n  )\n"));
        let last = wat(&bytes, 0, "last", || true);
        assert_eq!(
            (last.text.as_str(), last.note),
            ("  (func (;2;) (type 1))\n", None)
        );
        let close = wat(&bytes, 0, "ir", || true);
        assert!(close.text.is_empty() && close.note.unwrap().ends_with("names: first."));
        let none = wat(&bytes, 0, "7", || true);
        assert_eq!(
            none.note.unwrap(),
            "No function with code has the number 7."
        );
    }

    #[test]
    fn the_code_of_the_other_functions_is_not_written() {
        let others = "(func (nop) (nop))".repeat(300);
        let text = format!(
            r#"(module (import "a" "b" (func)) (memory 1) (data "x") {others}
                (func $late (memory.init 0 (i32.const 0) (i32.const 0) (i32.const 0)))
                (@custom "other" "y"))"#
        );
        let bytes = wat::parse_str(text).unwrap();
        let mut whole = wasmprinter::print_bytes(&bytes).unwrap();
        let late = whole.split_off(whole.find("  (func $late").unwrap());
        let late = &late[..late.find("\n  )\n").unwrap() + 5];
        assert_eq!(
            wat(&bytes, 0, "late", || true),
            Part {
                text: late.into(),
                lines: 6,
                note: None
            }
        );
        assert_eq!(wat(&bytes, 0, "301", || true).text, late);
        assert!(with_only(&bytes, 301).len() < bytes.len());
        // An import has no code.
        assert!(wat(&bytes, 0, "0", || true).note.is_some());
        // Cut anywhere, it says something and does not crash.
        for end in 0..bytes.len() {
            let part = wat(&bytes[..end], 0, "301", || true);
            assert!(part.note.is_some() || part.text.contains("memory.init 0"));
        }
    }

    #[test]
    fn a_long_line_is_cut_and_closed() {
        let data = "\\00".repeat(LONGEST);
        let text = format!(r#"(module (memory 1) (data (i32.const 0) "{data}"))"#);
        let part = wat(&wat::parse_str(text).unwrap(), 0, "", || true);
        let line = part
            .text
            .lines()
            .find(|line| line.contains("data"))
            .unwrap();
        assert!(line.len() < LONGEST + 9 && line.ends_with("…\")"), "{line}");
        assert!(part.text.ends_with("\n)\n"), "{}", part.text);
        // The first line of a function has its number after its name.
        let name = "long".repeat(LONGEST);
        let bytes = wat::parse_str(format!("(module (func) (func ${name}))")).unwrap();
        assert!(wat(&bytes, 0, "1", || true).text.contains(&name));
    }

    #[test]
    fn what_cannot_be_written_is_said_after_what_can() {
        let mut bytes = module();
        bytes.truncate(bytes.len() - 45);
        let part = wat(&bytes, 0, "", || true);
        assert!(part.text.starts_with("(module"));
        assert!(part.note.unwrap().starts_with("It cannot all be written: "));
        assert!(wit(b"\0asm", 0).note.is_some());

        let functions = "(func)".repeat(2 * LOOK);
        let bytes = wat::parse_str(format!("(module {functions})")).unwrap();
        let late = wat(&bytes, 0, "", || false);
        assert_eq!((late.lines, late.text.lines().count()), (LOOK, PART));
        assert!(late.note.unwrap().contains("too large"));
    }

    #[test]
    fn a_component_has_its_wit() {
        let text = r#"(component
            (import "log" (func (param "text" string)))
            (import "a:b/c" (instance (export "run" (func)))))"#;
        let part = wit(&wat::parse_str(text).unwrap(), 0);
        assert_eq!(part.note, None);
        assert!(
            part.text.contains("import log: func(text: string);"),
            "{}",
            part.text
        );
        assert!(part.text.contains("package a:b {"), "{}", part.text);
    }
}
