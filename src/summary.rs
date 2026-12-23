//! What is in a WebAssembly file, for a person to read.

use std::ops::Range;

use wasmparser::{
    BinaryReaderError, ComponentExternalKind, Encoding, ExternalKind, FuncValidatorAllocations,
    KnownCustom, MemoryType, Name, Parser, Payload, TableType, TypeRef, ValidPayload, Validator,
    WasmFeatures,
    types::{CoreTypeId, TypesRef},
};

#[derive(Debug, Default)]
pub struct Summary {
    pub kind: Kind,
    /// Of the file, in bytes.
    pub size: u64,
    pub sections: Vec<Section>,
    pub imports: Vec<Item>,
    pub exports: Vec<Item>,
    /// Those of a component, and of the components inside it.
    pub modules: Vec<Module>,
    /// The first thing that is wrong. The rest is what could be read all the same.
    pub problem: Option<Problem>,
    /// Functions whose code was not checked, for lack of time.
    pub unchecked: usize,
}

#[derive(Debug, Default, PartialEq)]
pub enum Kind {
    /// The file does not start as WebAssembly does.
    #[default]
    Unknown,
    Module,
    Component,
}

#[derive(Debug, PartialEq)]
pub struct Section {
    pub name: String,
    /// How many things are in it, if it is a list.
    pub count: Option<u32>,
    /// Where its contents are in the file.
    pub range: Range<u64>,
}

/// A module inside a component.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    /// Empty if it has none.
    pub name: String,
    /// Where it is in the file.
    pub range: Range<u64>,
}

/// An import or an export.
#[derive(Debug, PartialEq)]
pub struct Item {
    /// The module an import is from. Components have none: it is all in the name.
    pub module: String,
    pub name: String,
    pub kind: &'static str,
    /// Its type, where it is known.
    pub ty: String,
}

#[derive(Debug, PartialEq)]
pub struct Problem {
    pub message: String,
    /// The byte of the file it is at.
    pub offset: u64,
}

impl From<BinaryReaderError> for Problem {
    fn from(error: BinaryReaderError) -> Self {
        Self {
            message: error.message().into(),
            offset: error.offset(),
        }
    }
}

/// Reads and checks a whole file. Checking the code of the functions is what takes long: it is
/// done while `has_time` says so.
pub fn read(bytes: &[u8], mut has_time: impl FnMut() -> bool) -> Summary {
    let mut summary = Summary {
        size: bytes.len() as u64,
        ..Summary::default()
    };
    // Until something is wrong: what comes after is only read.
    let mut validator = Some(Validator::new_with_features(WasmFeatures::all()));
    let mut allocations = FuncValidatorAllocations::default();
    // How many modules and components we are inside of: only what is in the outer one is listed.
    let mut depth = 0;
    for payload in Parser::new(0).parse_all(bytes) {
        let payload = match payload {
            Ok(payload) => payload,
            Err(error) => {
                summary.problem.get_or_insert(error.into());
                break;
            }
        };
        let checked = validator.as_mut().map(|it| it.payload(&payload));
        let wrong = match checked {
            Some(Ok(ValidPayload::Func(function, body))) if has_time() => {
                let mut function = function.into_validator(std::mem::take(&mut allocations));
                let result = function.validate(&body);
                allocations = function.into_allocations();
                result.err()
            }
            Some(Ok(ValidPayload::Func(..))) => {
                summary.unchecked += 1;
                None
            }
            Some(Err(error)) => Some(error),
            Some(Ok(_)) | None => None,
        };
        if let Some(error) = wrong {
            summary.problem = Some(error.into());
            validator = None;
        }

        summary.add_module(&payload);
        match &payload {
            Payload::Version { encoding, .. } => {
                if depth == 0 {
                    summary.kind = match encoding {
                        Encoding::Module => Kind::Module,
                        Encoding::Component => Kind::Component,
                    };
                }
                depth += 1;
            }
            Payload::End(_) => depth -= 1,
            _ if depth == 1 => {
                let types = validator.as_ref().and_then(|it| it.types(0));
                // An error here is one the validator has said already.
                let _ = summary.add(&payload, types);
            }
            _ => {}
        }
    }
    summary
}

impl Summary {
    /// Takes the start of a module, and the name it has, which is said inside it.
    fn add_module(&mut self, payload: &Payload) {
        if let Payload::ModuleSection {
            unchecked_range, ..
        } = payload
        {
            self.modules.push(Module {
                name: String::new(),
                range: unchecked_range.clone(),
            });
        }
        // The names of a component are in a section of another kind.
        if let (Some(module), Payload::CustomSection(section)) = (self.modules.last_mut(), payload)
            && let KnownCustom::Name(names) = section.as_known()
        {
            for name in names.into_iter().map_while(Result::ok) {
                if let Name::Module { name, .. } = name {
                    module.name = name.into();
                }
            }
        }
    }

    /// `types` are those of the file up to here, if nothing was wrong until now.
    fn add(&mut self, payload: &Payload, types: Option<TypesRef>) -> wasmparser::Result<()> {
        if let Some((id, range)) = payload.as_section() {
            let (name, count) = section(payload, id);
            self.sections.push(Section { name, count, range });
        }
        match payload {
            Payload::ImportSection(imports) => {
                for import in imports.clone().into_imports() {
                    let import = import?;
                    let (kind, ty) = import_type(import.ty, types);
                    self.imports.push(Item {
                        module: import.module.into(),
                        name: import.name.into(),
                        kind,
                        ty,
                    });
                }
            }
            Payload::ExportSection(exports) => {
                for export in exports.clone() {
                    let export = export?;
                    let (kind, ty) = export_type(export.kind, export.index, types);
                    self.exports.push(Item {
                        module: String::new(),
                        name: export.name.into(),
                        kind,
                        ty,
                    });
                }
            }
            Payload::ComponentImportSection(imports) => {
                for import in imports.clone() {
                    let import = import?;
                    let item = component_item(&import.name.full_name(), import.ty.kind());
                    self.imports.push(item);
                }
            }
            Payload::ComponentExportSection(exports) => {
                for export in exports.clone() {
                    let export = export?;
                    let item = component_item(&export.name.full_name(), export.kind);
                    self.exports.push(item);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn section(payload: &Payload, id: u8) -> (String, Option<u32>) {
    use Payload::*;
    let (name, count) = match payload {
        TypeSection(it) => ("types", Some(it.count())),
        ImportSection(it) => ("imports", Some(it.count())),
        FunctionSection(it) => ("functions", Some(it.count())),
        TableSection(it) => ("tables", Some(it.count())),
        MemorySection(it) => ("memories", Some(it.count())),
        TagSection(it) => ("tags", Some(it.count())),
        GlobalSection(it) => ("globals", Some(it.count())),
        ExportSection(it) => ("exports", Some(it.count())),
        StartSection { .. } | ComponentStartSection { .. } => ("start", None),
        ElementSection(it) => ("elements", Some(it.count())),
        DataCountSection { .. } => ("data count", None),
        DataSection(it) => ("data", Some(it.count())),
        CodeSectionStart { count, .. } => ("code", Some(*count)),
        ModuleSection { .. } => ("core module", None),
        InstanceSection(it) => ("core instances", Some(it.count())),
        CoreTypeSection(it) => ("core types", Some(it.count())),
        ComponentSection { .. } => ("component", None),
        ComponentInstanceSection(it) => ("instances", Some(it.count())),
        ComponentAliasSection(it) => ("aliases", Some(it.count())),
        ComponentTypeSection(it) => ("types", Some(it.count())),
        ComponentCanonicalSection(it) => ("canonical functions", Some(it.count())),
        ComponentImportSection(it) => ("imports", Some(it.count())),
        ComponentExportSection(it) => ("exports", Some(it.count())),
        CustomSection(it) => return (format!("custom: {}", it.name()), None),
        _ => return (format!("unknown, number {id}"), None),
    };
    (name.into(), count)
}

fn import_type(ty: TypeRef, types: Option<TypesRef>) -> (&'static str, String) {
    match ty {
        TypeRef::Func(index) | TypeRef::FuncExact(index) => {
            let ty = types.map(|it| signature(it, it.core_type_at_in_module(index)));
            ("function", ty.unwrap_or_default())
        }
        TypeRef::Table(ty) => ("table", table(ty)),
        TypeRef::Memory(ty) => ("memory", memory(ty)),
        TypeRef::Global(ty) => ("global", global(ty)),
        TypeRef::Tag(tag) => {
            let index = tag.func_type_idx;
            let ty = types.map(|it| signature(it, it.core_type_at_in_module(index)));
            ("tag", ty.unwrap_or_default())
        }
    }
}

fn export_type(kind: ExternalKind, index: u32, types: Option<TypesRef>) -> (&'static str, String) {
    let name = match kind {
        ExternalKind::Func | ExternalKind::FuncExact => "function",
        ExternalKind::Table => "table",
        ExternalKind::Memory => "memory",
        ExternalKind::Global => "global",
        ExternalKind::Tag => "tag",
    };
    // The validator has seen that `index` exists.
    let ty = types.map(|it| match kind {
        ExternalKind::Func | ExternalKind::FuncExact => signature(it, it.core_function_at(index)),
        ExternalKind::Table => table(it.table_at(index)),
        ExternalKind::Memory => memory(it.memory_at(index)),
        ExternalKind::Global => global(it.global_at(index)),
        ExternalKind::Tag => signature(it, it.tag_at(index)),
    });
    (name, ty.unwrap_or_default())
}

/// `(i32, i64) -> f32`
fn signature(types: TypesRef, id: CoreTypeId) -> String {
    let function = types[id].unwrap_func();
    let list = |types: &[wasmparser::ValType]| {
        let types: Vec<_> = types.iter().map(ToString::to_string).collect();
        types.join(", ")
    };
    let params = format!("({})", list(function.params()));
    match function.results() {
        [] => params,
        [one] => format!("{params} -> {one}"),
        more => format!("{params} -> ({})", list(more)),
    }
}

fn table(ty: TableType) -> String {
    format!("{} {}", limits(ty.initial, ty.maximum), ty.element_type)
}

fn memory(ty: MemoryType) -> String {
    let bits = if ty.memory64 { ", 64 bits" } else { "" };
    let shared = if ty.shared { ", shared" } else { "" };
    format!("{} pages{bits}{shared}", limits(ty.initial, ty.maximum))
}

fn global(ty: wasmparser::GlobalType) -> String {
    let mutable = if ty.mutable { "mut " } else { "" };
    format!("{mutable}{}", ty.content_type)
}

fn limits(least: u64, most: Option<u64>) -> String {
    match most {
        Some(most) => format!("{least} to {most}"),
        None => format!("{least} or more"),
    }
}

fn component_item(name: &str, kind: ComponentExternalKind) -> Item {
    let kind = match kind {
        ComponentExternalKind::Module => "core module",
        ComponentExternalKind::Func => "function",
        ComponentExternalKind::Value => "value",
        ComponentExternalKind::Type => "type",
        ComponentExternalKind::Instance => "instance",
        ComponentExternalKind::Component => "component",
    };
    Item {
        module: String::new(),
        name: name.into(),
        kind,
        ty: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_text(text: &str) -> Summary {
        read(&wat::parse_str(text).unwrap(), || true)
    }

    fn items(items: &[Item]) -> Vec<[&str; 4]> {
        let all = items.iter();
        all.map(|it| [&*it.module, &*it.name, it.kind, &*it.ty])
            .collect()
    }

    #[test]
    fn a_module_has_its_imports_exports_and_sections() {
        let summary = read_text(
            r#"(module
                (import "env" "log" (func (param i32 i64)))
                (import "env" "e" (tag (param i32)))
                (memory (export "mem") 1 16)
                (table (export "t") 2 funcref)
                (global (export "g") (mut i32) (i32.const 0))
                (func (export "add") (param i32 i32) (result i32)
                    (i32.add (local.get 0) (local.get 1)))
                (func (export "two") (result i32 f64) (i32.const 1) (f64.const 2))
                (@custom "note" "hello"))"#,
        );
        assert_eq!(summary.kind, Kind::Module);
        assert_eq!((&summary.problem, summary.unchecked), (&None, 0));
        assert_eq!(
            items(&summary.imports),
            [
                ["env", "log", "function", "(i32, i64)"],
                ["env", "e", "tag", "(i32)"],
            ]
        );
        assert_eq!(
            items(&summary.exports),
            [
                ["", "mem", "memory", "1 to 16 pages"],
                ["", "t", "table", "2 or more funcref"],
                ["", "g", "global", "mut i32"],
                ["", "add", "function", "(i32, i32) -> i32"],
                ["", "two", "function", "() -> (i32, f64)"],
            ]
        );
        let sections: Vec<_> = summary.sections.iter().map(|it| &*it.name).collect();
        assert_eq!(sections[..2], ["types", "imports"]);
        let code = summary.sections.iter().find(|it| it.name == "code");
        assert_eq!(code.unwrap().count, Some(2));
        assert!(sections.contains(&"custom: note"));
    }

    #[test]
    fn after_a_mistake_the_types_are_not_known() {
        let summary = read_text(
            r#"(module
                (import "a" "b" (func (param i32)))
                (memory (export "m") 1)
                (global i32 (i64.const 0)))"#,
        );
        assert!(summary.problem.is_some());
        assert_eq!(items(&summary.imports), [["a", "b", "function", "(i32)"]]);
        assert_eq!(items(&summary.exports), [["", "m", "memory", ""]]);
    }

    #[test]
    fn a_component_lists_what_is_its_own_and_not_what_is_in_its_modules() {
        let summary = read_text(
            r#"(component
                (import "wasi:io/poll@0.2.0" (instance))
                (core module $m (func (export "run")))
                (core instance $i (instantiate $m))
                (func (export "go") (canon lift (core func $i "run"))))"#,
        );
        assert_eq!(summary.kind, Kind::Component);
        assert_eq!(summary.problem, None);
        let imports = [["", "wasi:io/poll@0.2.0", "instance", ""]];
        assert_eq!(items(&summary.imports), imports);
        assert_eq!(items(&summary.exports), [["", "go", "function", ""]]);
        let modules = summary.sections.iter();
        assert_eq!(modules.filter(|it| it.name == "core module").count(), 1);
        assert!(!summary.sections.iter().any(|it| it.name == "code"));
    }

    #[test]
    fn wrong_code_is_said_with_its_place_and_the_rest_is_read() {
        let summary = read_text(
            r#"(module (func (export "f") (result i32) (i64.const 1)) (@custom "end" ""))"#,
        );
        let problem = summary.problem.unwrap();
        assert!(problem.message.contains("type mismatch"), "{problem:?}");
        let code = summary.sections.iter().find(|it| it.name == "code");
        assert!(code.unwrap().range.contains(&problem.offset));
        assert_eq!(summary.exports.len(), 1);
        assert_eq!(summary.sections.last().unwrap().name, "custom: end");
    }

    #[test]
    fn a_file_cut_anywhere_or_with_any_byte_changed_is_read_without_a_crash() {
        let whole = wat::parse_str(
            r#"(component
                (core module $m
                    (import "a" "b" (func (param i32)))
                    (memory (export "m") 1)
                    (func (export "f") (param i32) (call 0 (local.get 0))))
                (export "m" (core module $m)))"#,
        )
        .unwrap();
        let module = wat::parse_str(
            r#"(module (import "a" "b" (func (param i32))) (table (export "t") 1 funcref)
                (func (export "f") (param i32) (call 0 (local.get 0))))"#,
        )
        .unwrap();
        for whole in [whole, module] {
            for end in 0..whole.len() {
                // An end between two sections of a module leaves a file that is right.
                read(&whole[..end], || true);
            }
            for place in 0..whole.len() {
                for byte in 0..=255 {
                    let mut changed = whole.clone();
                    changed[place] = byte;
                    read(&changed, || true);
                }
            }
        }
    }

    #[test]
    fn what_is_no_webassembly_is_said() {
        for bytes in [&b""[..], b"\0as", b"hello, this is text"] {
            let summary = read(bytes, || true);
            assert_eq!(summary.kind, Kind::Unknown);
            assert!(summary.problem.is_some());
        }
    }

    #[test]
    fn without_time_the_code_is_not_checked_and_that_is_counted() {
        let text = r#"(module (func (result i32) (i64.const 1)) (func))"#;
        let summary = read(&wat::parse_str(text).unwrap(), || false);
        assert_eq!((summary.problem, summary.unchecked), (None, 2));
    }
}
