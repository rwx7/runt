#!/bin/bash
# @doc Tasks for runt project:

set -euo pipefail

FOO=bar

# Build debug mode
build() {
	cargo build
}

# Build release mode
build-release() {
	cargo build --release
}

test() {
	cargo test
}

baz() {
	echo $FOO
}

# Build, then install to $PREFIX dir
#
# # install to ~/.local
# PREFIX=~/.local runt install
install() {
	local PREFIX="${PREFIX:-$HOME/.cargo}"
	build-release
	cp target/release/runt "$PREFIX/bin"/.
	cp target/release/runt "$DOTFILES/scripts/bin"/.
}

unset FOO
