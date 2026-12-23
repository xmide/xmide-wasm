#!/bin/sh
# Builds the grammar of a language, <language>/grammar.wasm, as `tree-sitter build --wasm`
# would make it.
#
#   ./build.sh <language> <the folder of the sources of its grammar>
#
# The files here were built from these, unchanged:
#
#   wit   https://github.com/bytecodealliance/tree-sitter-wit at the commit
#         f777cdbe11281ccc68ffa30bd7ea34cdf4ddbec6 (after its version 1.4.0)
#
# It is not on crates.io, so the folder is a checkout of that commit.
#
# It needs a clang that knows the wasm32 target (Apple's does) and the rust-lld that comes
# with Rust, called as the linker for WebAssembly, wasm-ld. The headers in include/ declare
# the few functions of the C library the grammars use, which the IDE gives them when they run.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
language=${1:-}
case $language in
wit) ;;
*) language= ;;
esac
if [ -z "$language" ] || [ -z "${2:-}" ]; then
    echo "usage: build.sh wit <the folder of the sources of its grammar>" >&2
    exit 2
fi
source=$2/src
tools=$(mktemp -d)
trap 'rm -rf "$tools"' EXIT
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
