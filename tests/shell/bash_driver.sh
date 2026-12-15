#!/usr/bin/env bash
# Drives the bash completion that `runt --completion bash` generates by calling
# _runt_completions directly (no pty needed). Usage: bash tests/shell/bash_driver.sh [path-to-runt]
# Prints one line per case and exits 1 if any failed.
set -u

RUNT_BIN=${1:-${RUNT_BIN:-./target/debug/runt}}
[[ -x $RUNT_BIN ]] || { echo "no runt binary at $RUNT_BIN" >&2; exit 1; }
# the cases cd into a temp dir, so resolve the binary to an absolute path first
RUNT_BIN=$(cd "$(dirname "$RUNT_BIN")" && pwd)/$(basename "$RUNT_BIN")

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
tmp=$(mktemp -d) || exit 1
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/work/d1" || exit 1
: > "$tmp/work/f.txt"
cp "$here/fixtures/Runtfile.sh" "$tmp/work/Runtfile.sh" || exit 1
cd "$tmp/work" || exit 1

# The generated script calls `runt` by name; pin it to the binary under test so a
# stale installed runt cannot answer these lookups instead.
runt() { "$RUNT_BIN" "$@"; }
# shellcheck disable=SC1090
source <("$RUNT_BIN" --completion bash)

fails=0
# case_ label COMP_CWORD want nowant COMP_WORDS...
case_() {
  local label=$1 cword=$2 want=$3 nowant=$4
  shift 4
  COMP_WORDS=("$@")
  COMP_CWORD=$cword
  COMPREPLY=()
  _runt_completions
  local got="${COMPREPLY[*]}" ok=1
  [[ -n $want && $got != *"$want"* ]] && ok=0
  [[ -n $nowant && $got == *"$nowant"* ]] && ok=0
  if (( ok )); then
    echo "ok    $label"
  else
    echo "FAIL  $label: want [$want] nowant [$nowant] got [$got]"
    fails=$((fails + 1))
  fi
}

case_ "task name at word 1"      1 filey  ""     runt fi
case_ "NAME slot offers dirs"    2 "d1"   ""     runt filey d
case_ "PATH slot offers files"   2 f.txt  ""     runt filey f
case_ "DIR slot rejects files"   3 ""     f.txt  runt dironly x f
case_ "DIR slot offers dirs"     3 "d1"   ""     runt dironly x d
case_ "no @args falls back"      2 f.txt  ""     runt plain f
case_ "unknown task falls back"  2 f.txt  ""     runt nosuch f
case_ "runt flag confuses lookup" 3 f.txt ""     runt -f Other f

err=$("$RUNT_BIN" --complete-args nosuch 1 2>&1 >/dev/null)
if [[ -z $err ]]; then
  echo "ok    lookup miss prints nothing"
else
  echo "FAIL  lookup miss printed: [$err]"
  fails=$((fails + 1))
fi

if (( fails )); then
  echo "$fails case(s) failed"
  exit 1
fi
echo "all cases passed"
