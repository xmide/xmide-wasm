# xmide-wasm

The plugin of xmide for WebAssembly. With it, these files are coloured:

- WIT, the interfaces of components: `*.wit`.
- WAT, the text of modules and components: `*.wat`, and `*.wast`, the scripts of the tests of
  WebAssembly.

**Toggle Line Comment** (cmd-/) and **Toggle Block Comment** (shift-alt-a) comment out and back
in: `//` and `/* */` in WIT, `;;` and `(; ;)` in WAT.

`*.wasm` files open in a viewer, which says whether the file is a module or a component and
lists its sections with their sizes, its imports and its exports, those of a module with their
types. A file that is not valid says why, and at which byte. When a build writes the file again,
the viewer shows the new one. The file is only read, and no program is run: the plugin asks for
no capability.

For each language there is a [tree-sitter](https://tree-sitter.github.io) grammar and the query
that says what to colour. Those and the viewer are in this folder ready to use: nothing has to
be built.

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
- `viewer.wasm`: the viewer, built from `src` with `./build.sh viewer`:
  - `src/summary.rs`: what is in a file, read with
    [wasmparser](https://github.com/bytecodealliance/wasm-tools) (MIT, among others);
  - `src/viewer.rs`: how it is shown;
  - `src/lib.rs`: the calls of the IDE.
- `build.sh`: builds the viewer or a grammar again. It says what it needs.

After a change in `src`, build the viewer again and commit `viewer.wasm` with it. The build
needs xmide's own repository, `ide/`, beside this one: the plugin API comes from there. The
checks:

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Large files

The code of a file is checked for two seconds at most, and the viewer says how many functions
were left. A file of 200 MB opens; from about 250 MB on it does not fit in the memory the IDE
gives a plugin, and the viewer stops until **Plugins: Reload Plugins**.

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
