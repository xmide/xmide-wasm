# xmide-wasm

The plugin of xmide for WebAssembly. With it, these files are coloured:

- WIT, the interfaces of components: `*.wit`.
- WAT, the text of modules and components: `*.wat`.
- WAST, the scripts of the tests of WebAssembly: `*.wast`. They are coloured as WAT, and are a
  language apart so that a language server for WAT does not take them for modules.

**Toggle Line Comment** (cmd-/) and **Toggle Block Comment** (shift-alt-a) comment out and back
in: `//` and `/* */` in WIT, `;;` and `(; ;)` in WAT and WAST.

`*.wasm` files open in a viewer, which says whether the file is a module or a component and
lists its sections with their sizes, its imports and its exports, those of a module with their
types. A file that is not valid says why, and at which byte. When a build writes the file again,
the viewer shows the new one. The file is only read, and no program is run: the plugin asks for
no capability.

**WIT** shows the interfaces of a component, and **Text** the WAT of any file, coloured and in
parts of 500 lines. A click in the text and cmd-A, cmd-C copy the part. Lines of more than 400
bytes, such as those of the data, are cut and end in `…`. For a module, the field above the
text shows one function alone: write its number, its name or the name it is exported by. The
code of a component is in the modules inside it: **Modules** lists them, and a click on one shows
its text, with the same field.

For each language there is a [tree-sitter](https://tree-sitter.github.io) grammar and the query
that says what to colour. Those and the viewer are in this folder ready to use: nothing has to
be built.

## Errors, completion and more

These come from another plugin, [xmide-wasm-tools](https://github.com/xmide/wasm-language-tools).
With it, a WAT file has errors and warnings, hover, completion, go to definition, rename and
formatting. Running with wasmtime is to come there too.

It is apart because it runs programs, which you install yourself: its README says which. This one
runs none. Install both to have the colours as well: neither needs the other.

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
- `icon.svg`, and `icon-dark.svg` for dark themes: the picture of the plugin and of WAT and WAST
  files.
- A folder for each grammar, `wit` and `wat`, which is that of WAST too:
  - `grammar.wasm`: the grammar, the same file for every machine;
  - `highlights.scm`: what to colour, and as what;
  - `icon.svg` and `icon-dark.svg`, in `wit`: the picture of its files;
  - `LICENSE`, in `wit`: the licence of the grammar, and of the query it comes with;
  - `grammar.js` and `scanner.c`, in `wat`: what its grammar is built from.
- `viewer.wasm`: the viewer, built from `src` with `./build.sh viewer`:
  - `src/summary.rs`: what is in a file, read with
    [wasmparser](https://github.com/bytecodealliance/wasm-tools) (MIT, among others);
  - `src/text.rs`: its text, written with wasmprinter and wit-component, of the same project and
    under the same licences;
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
were left. Its text is written for two seconds at most too, which is some millions of lines; one
function of a module is found wherever it is.

xmide gives a plugin files of 128 MB at most, and of 50 MB from another machine: for a larger
one the viewer says its size and the limit.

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

## The pictures

- `icon.svg` is the [logo of WebAssembly](https://github.com/WebAssembly/web-assembly-logo),
  `dist/icon/web-assembly-icon.svg` at the commit `ebac6b0973efcaae12e01364019151fd06c83aad`,
  unchanged. Carlos Baraza drew it and gave it to everybody with
  [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). In `icon-dark.svg` only its
  colour was changed, to a lighter purple. It is here to say that the plugin is for
  WebAssembly, whose project has not made or endorsed it.
- `wit/icon.svg` and `wit/icon-dark.svg` are ours: a piece that fits others, as components do
  by their interfaces.
