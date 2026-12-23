; What to colour in WIT files, from the query that comes with tree-sitter-wit (LICENSE). The
; first part of a capture's name is what xmide goes by. Of several patterns for the same
; text, the last one wins.

[(line_comment) (block_comment)] @comment
(string_literal) @string
(uint) @number
(version) @number

[
  "package" "world" "interface" "use" "include" "import" "export" "as" "with"
  "type" "record" "flags" "enum" "variant" "resource" "constructor"
  "func" "static" "async"
] @keyword

[
  "u8" "u16" "u32" "u64" "s8" "s16" "s32" "s64" "f32" "f64" "bool" "char" "string"
  "tuple" "list" "map" "option" "result" "borrow" "future" "stream"
] @type

; Names. Those of worlds, interfaces and types are types; those of packages stay plain.

(ty (id) @type)
(handle (id) @type)
(world_item name: (id) @type)
(interface_item name: (id) @type)
(import_item name: (id) @type (extern_type (body)))
(export_item name: (id) @type (extern_type (body)))
(type_item alias: (id) @type)
(record_item name: (id) @type)
(flags_items name: (id) @type)
(variant_items name: (id) @type)
(enum_items name: (id) @type)
(resource_item name: (id) @type)
(use_names_item (id) @type)
(alias_item (id) @type)
(toplevel_use_item alias: (id) @type)
; The interface at the end of a path (wasi:clocks/wall-clock), or alone.
(use_path "/" . (id) @type)
(use_path . (id) @type .)

(func_item name: (id) @function)
(resource_method (id) @function)
(import_item name: (id) @function (extern_type (func_type)))
(export_item name: (id) @function (extern_type (func_type)))

(named_type name: (id) @variable)
(include_names_item (id) @variable)
(record_field name: (id) @property)
(flags_field) @property
(variant_case name: (id) @constant)
(enum_case) @constant

; What a piece is there from, until when, or only as a trial: @since(version = 1.0.0).
(_ . "@" @attribute . ["since" "unstable" "deprecated"] @attribute)
(since_gate "version" @attribute)
(deprecated_gate "version" @attribute)
(unstable_gate "feature" @attribute)
(unstable_gate feature: (id) @string)
(external_id "@" @attribute "external-id" @attribute)

["->" "="] @operator
["," ";" ":" "." "{" "}" "(" ")" "<" ">" "_"] @punctuation
; Not everywhere: a comment has slashes too.
(use_path ["/" "@"] @punctuation)
(decl_head ["/" "@"] @punctuation)
