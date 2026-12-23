# xmide-wasm

The plugin of xmide for WebAssembly. With it, these files are coloured:

- WIT, the interfaces of components: `*.wit`.
- WAT, the text of modules and components: `*.wat`, and `*.wast`, the scripts of the tests of
  WebAssembly.

**Toggle Line Comment** (cmd-/) and **Toggle Block Comment** (shift-alt-a) comment out and back
in: `//` and `/* */` in WIT, `;;` and `(; ;)` in WAT.

It has no code: it is a manifest, and for each language a
[tree-sitter](https://tree-sitter.github.io) grammar and the query that says what to colour,
all in this folder and ready to use. Nothing has to be built.

## Install

In xmide, run **Plugins: Install from Folder...** from the command palette and choose this
folder. After a change, install it again.

While working on it, xmide can load the plugin from here instead. From `ide/`, this takes
every plugin whose repository is beside it, and **Plugins: Reload Plugins** takes a change:

```sh
XMIDE_PLUGINS_DIR=.. cargo run
```

## What is in it

- `xmide-plugin.toml`: the manifest.
- A folder for each language, `wit` and `wat`:
  - `grammar.wasm`: the grammar, the same file for every machine;
  - `highlights.scm`: what to colour, and as what;
  - `LICENSE`, in `wit`: the licence of the grammar, and of the query it comes with;
  - `grammar.js` and `scanner.c`, in `wat`: what its grammar is built from.
- `build.sh`: builds a grammar again, for another version of it. It says what it needs.

## The grammars

- WIT: [tree-sitter-wit](https://github.com/bytecodealliance/tree-sitter-wit) of the Bytecode
  Alliance, unchanged, at the commit `f777cdbe11281ccc68ffa30bd7ea34cdf4ddbec6`, under the
  licence Apache 2.0 with the LLVM exception. The query is based on the one that comes with it.
  It does not know `own<...>`, the `get` and `set` of a property, nor a `use` of no names
  (`use other.{};`): there a piece of the line can be without colour, and the rest of the file
  is as always.
- WAT: ours, `wat/grammar.js`, with nothing taken from another grammar. It knows words and
  parentheses, not what may be written where, so a proposal it has not heard of is no error: a
  new instruction is coloured as the others. A new keyword or type is too, until it is added
  to the lists in `wat/highlights.scm`. The parser is made by
  [tree-sitter](https://github.com/tree-sitter/tree-sitter) 0.27.3, whose licence is MIT.
