# xmide-wasm

The plugin of xmide for WebAssembly. With it, these files are coloured:

- WIT, the interfaces of components: `*.wit`.

**Toggle Line Comment** (cmd-/) and **Toggle Block Comment** (shift-alt-a) comment out and back
in, as `//` and `/* */`.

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
- A folder for each language, now `wit`:
  - `grammar.wasm`: the grammar, the same file for every machine;
  - `highlights.scm`: what to colour, and as what;
  - `LICENSE`: the licence of the grammar, and of the query it comes with.
- `build.sh`: builds a grammar again, for another version of it. It says what it needs.

## The grammars

They are used unchanged. The queries here are based on those that come with them.

- WIT: [tree-sitter-wit](https://github.com/bytecodealliance/tree-sitter-wit) of the Bytecode
  Alliance, at the commit `f777cdbe11281ccc68ffa30bd7ea34cdf4ddbec6`, under the licence Apache
  2.0 with the LLVM exception. It does not know `own<...>`, the `get` and `set` of a property,
  nor a `use` of no names (`use other.{};`): there a piece of the line can be without colour,
  and the rest of the file is as always.
