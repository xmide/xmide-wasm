; What to colour in WAT files, with the grammar beside this file. It only gives words, so
; what each of them is is said here. The first part of a capture's name is what xmide goes
; by. Of several patterns for the same text, the last one wins.

[(line_comment) (block_comment)] @comment
(string) @string
(number) @number
(annotation) @attribute
["(" ")"] @punctuation
"=" @operator

; An instruction, unless it is one of those below: new ones need no change here.
(word) @function

; Names: of functions where they are made, called and referred to, of types, and the others.
(name) @variable
(named (word) @_word (name) @type
 (#any-of? @_word "type" "sub" "ref" "null" "struct.new" "struct.new_default" "array.new"
  "array.new_default" "array.new_fixed" "call_ref" "return_call_ref"))
(named (word) @_word (name) @function
 (#any-of? @_word "func" "call" "return_call" "ref.func" "start" "canon"))

; What a module, a component or a script of tests (*.wast) is made of.
((word) @keyword (#any-of? @keyword
  "module" "definition" "binary" "quote" "import" "export" "type" "rec" "sub" "final" "func"
  "param" "result" "local" "global" "mut" "memory" "data" "table" "elem" "item" "offset"
  "align" "declare" "start" "tag" "field" "struct" "array" "shared" "unshared" "pagesize"
  "ref" "cont" "on" "descriptor" "describes"
  "component" "core" "instance" "instantiate" "with" "alias" "outer" "canon" "lift" "lower"
  "resource" "rep" "dtor" "async" "callback" "realloc" "post-return" "value" "eq" "case"
  "refines" "implements" "string-encoding"
  "register" "invoke" "get" "either" "thread" "wait"))
((word) @keyword (#match? @keyword "^assert_"))

; The instructions that say what is done next.
((word) @keyword (#any-of? @keyword
  "block" "loop" "if" "then" "else" "end" "return" "call" "call_indirect" "call_ref"
  "return_call" "return_call_indirect" "return_call_ref" "try" "do" "catch" "catch_ref"
  "catch_all" "catch_all_ref" "delegate" "try_table" "throw" "throw_ref" "rethrow"
  "unreachable"))
((word) @keyword (#match? @keyword "^br(_|$)"))

; Types: of values, of references, of a v128, and those of components.
((word) @type (#any-of? @type
  "i8" "i16" "i32" "i64" "f32" "f64" "v128"
  "i8x16" "i16x8" "i32x4" "i64x2" "f32x4" "f64x2"
  "any" "i31" "extern" "noextern" "nofunc" "exn" "noexn" "nocont" "none" "null"
  "bool" "s8" "u8" "s16" "u16" "s32" "u32" "s64" "u64" "char" "string" "error-context"
  "record" "variant" "list" "tuple" "flags" "enum" "option" "error" "own" "borrow"
  "future" "stream" "map"))
((word) @type (#match? @type "^[a-z0-9]+ref$"))
((word) @constant (#any-of? @constant "utf8" "utf16" "latin1+utf16"))
