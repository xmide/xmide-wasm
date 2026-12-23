#!/bin/sh
# Builds the plugin's code, viewer.wasm, or the grammar of a language,
# <language>/grammar.wasm, as `tree-sitter build --wasm` would make it.
#
#   ./build.sh viewer
#   ./build.sh wit <the folder of the sources of its grammar>
#   ./build.sh wat
#
# The viewer needs `rustup target add wasm32-wasip2`. The grammars were built from these:
#
#   wit   https://github.com/bytecodealliance/tree-sitter-wit at the commit
#         f777cdbe11281ccc68ffa30bd7ea34cdf4ddbec6 (after its version 1.4.0), unchanged.
#         It is not on crates.io, so the folder is a checkout of that commit.
#   wat   wat/grammar.js and wat/scanner.c, which are ours. The parser is made from them with
#         the program tree-sitter, version 0.27.3, of
#         https://github.com/tree-sitter/tree-sitter/releases. If it is not in the PATH, say
#         where it is in TREE_SITTER.
#
# A grammar needs a clang that knows the wasm32 target (Apple's does) and the rust-lld that comes
# with Rust, called as the linker for WebAssembly, wasm-ld. The headers in include/ declare
# the few functions of the C library the grammars use, which the IDE gives them when they run.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
language=${1:-}
if [ "$language" = viewer ]; then
    # What is built here is given to others: without the paths of this machine in it.
    unnamed="--remap-path-prefix=$(dirname "$here")=/xmide"
    unnamed="$unnamed --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
    export RUSTFLAGS="$unnamed --remap-path-prefix=$(rustc --print sysroot)=/rust"
    cd "$here"
    cargo build --locked --release --target wasm32-wasip2
    cp target/wasm32-wasip2/release/xmide_wasm.wasm viewer.wasm
    exit
fi
tools=$(mktemp -d)
trap 'rm -rf "$tools"' EXIT
case $language:${2:-} in
wit:?*) source=$2/src ;;
wat:)
    source=$tools/wat
    "${TREE_SITTER:-tree-sitter}" generate --js-runtime native -o "$source" "$here/wat/grammar.js"
    cp "$here/wat/scanner.c" "$source"
    ;;
*)
    echo "usage: build.sh viewer | wat | wit <the folder of the sources of its grammar>" >&2
    exit 2
    ;;
esac
host=$(rustc -vV | sed -n 's/^host: //p')
sysroot=$(rustc --print sysroot)
# The linker may need the LLVM library of Rust, which it does not find by itself.
cat >"$tools/wasm-ld" <<END
#!/bin/sh
export DYLD_LIBRARY_PATH="$sysroot/lib" LD_LIBRARY_PATH="$sysroot/lib"
exec "$sysroot/lib/rustlib/$host/bin/rust-lld" -flavor wasm "\$@"
END
chmod +x "$tools/wasm-ld"
# Not every grammar has a scanner of its own.
set -- "$source/parser.c"
if [ -f "$source/scanner.c" ]; then set -- "$@" "$source/scanner.c"; fi
PATH="$tools:$PATH" clang --target=wasm32-unknown-unknown -ffreestanding -nostdlib \
    -fPIC -shared -Os -fvisibility=hidden -fno-exceptions \
    -I "$here/include" -I "$source" \
    -Wl,--export="tree_sitter_$language" -Wl,--allow-undefined -Wl,--no-entry \
    -o "$here/$language/grammar.wasm" "$@"
