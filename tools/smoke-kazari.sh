#!/usr/bin/env bash
# Runs a built `kazari` binary through a few commands, to show it starts and highlights
# on the machine it was built for. The release workflow runs this on every target before
# packaging; locally:
#
#   cargo build --profile dist -p kazari-cli
#   tools/smoke-kazari.sh target/dist/kazari
#
# KAZARI_RUN, when set, is a wrapper to run the binary under (for example
# `arch -x86_64` for the Intel macOS binary on Apple Silicon). If the wrapper itself
# does not work on this machine, the test is skipped.
set -euo pipefail

if [ "$#" -ne 1 ]; then
  echo "usage: $0 <path-to-kazari-binary>" >&2
  exit 2
fi
bin=$1
if [ ! -f "$bin" ]; then
  echo "FAILED: no binary at $bin" >&2
  exit 1
fi

read -r -a wrapper <<< "${KAZARI_RUN:-}"
if [ "${#wrapper[@]}" -gt 0 ] && ! "${wrapper[@]}" /usr/bin/true 2> /dev/null; then
  echo "skipped: '${KAZARI_RUN}' does not work on this machine ($(uname -sm))"
  exit 0
fi

echo "machine: $(uname -sm)"
echo "binary:  $bin${KAZARI_RUN:+ (under '$KAZARI_RUN')}"

# Runs the binary with the given arguments, stdin passed through, carriage returns removed.
kazari() {
  # The `+` form keeps an empty wrapper from tripping `set -u` on bash 3.2 (macOS).
  ${wrapper[@]+"${wrapper[@]}"} "$bin" "$@" | tr -d '\r'
}

fail() {
  echo "FAILED: $1" >&2
  exit 1
}

out=$(kazari version) || fail "'version' exited with an error"
[[ "$out" =~ ^kazari\ [0-9]+\.[0-9]+\.[0-9]+ ]] || fail "'version' printed '$out', expected 'kazari <version>'"
echo "ok: $out"

out=$(kazari themes) || fail "'themes' exited with an error"
grep -qx 'github-dark' <<< "$out" || fail "'themes' does not list github-dark"
echo "ok: themes lists github-dark ($(wc -l <<< "$out" | tr -d ' ') themes)"

out=$(kazari languages) || fail "'languages' exited with an error"
grep -qx 'rust' <<< "$out" || fail "'languages' does not list rust"
echo "ok: languages lists rust ($(wc -l <<< "$out" | tr -d ' ') languages)"

out=$(printf 'fn main() {}\n' | kazari render - --lang rust) || fail "'render' exited with an error"
grep -q 'kazari-block' <<< "$out" || fail "'render' output has no kazari-block"
grep -q '#[0-9a-fA-F]\{6\}' <<< "$out" || fail "'render' output has no colour"
echo "ok: render highlights Rust"

out=$(printf 'fn main() {}\n' | kazari render - --lang rust --engine syntect) \
  || fail "'render --engine syntect' exited with an error"
grep -q 'kazari-block' <<< "$out" || fail "'render --engine syntect' output has no kazari-block"
echo "ok: render with the syntect engine"
