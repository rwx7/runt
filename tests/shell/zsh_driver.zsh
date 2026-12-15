#!/usr/bin/env zsh
# Drives the zsh completion that `runt --completion zsh` generates, through a real
# zle completion in a pty. Usage: zsh tests/shell/zsh_driver.zsh [path-to-runt]
# Prints one line per case and exits 1 if any failed.
set -u
zmodload zsh/zpty || exit 1

RUNT_BIN=${1:-${RUNT_BIN:-./target/debug/runt}}
[[ -x $RUNT_BIN ]] || { print -u2 -- "no runt binary at $RUNT_BIN"; exit 1 }
RUNT_BIN=${RUNT_BIN:A}

tmp=$(mktemp -d) || exit 1
zdot=$tmp/zdot
work=$tmp/work
dump=$tmp/buf
mkdir -p $zdot $work/d1
: > $work/f.txt
cp "${0:A:h}/fixtures/Runtfile.sh" $work/Runtfile.sh || exit 1

$RUNT_BIN --completion zsh > $tmp/comp.zsh || exit 1

cat > $zdot/.zshrc <<EOF
PS1= PS2= RPS1= RPS2= PROMPT= RPROMPT=
HISTFILE=/dev/null
# The completion calls `runt` by name; pin it to the binary under test so a stale
# installed runt cannot answer these lookups instead.
runt() { $RUNT_BIN "\$@"; }
autoload -Uz compinit && compinit -u -C -d $tmp/.zcompdump
source $tmp/comp.zsh
_runt_driver_complete() { zle complete-word; print -r -- "BUF<\$BUFFER>" >> $dump; }
zle -N _runt_driver_complete
bindkey '^X^T' _runt_driver_complete
EOF

: > $dump
export TERM=xterm ZDOTDIR=$zdot
zpty -b ZT zsh -i
trap 'zpty -d ZT 2>/dev/null; rm -rf $tmp' EXIT

type() { sleep 0.15; zpty -w -n ZT "$1"; }
drain() { local v; local -i n=0; while (( n++ < 300 )); do zpty -t ZT || break; zpty -r ZT v 2>/dev/null || break; done }

sleep 1; drain
type "cd $work"; type $'\n'; sleep 0.8; drain

typeset -a fails
# case: line typed, then completion. want / nowant are substrings of the buffer.
case_() {
  local label=$1 input=$2 want=$3 nowant=${4:-}
  : > $dump
  drain
  type "$input"; sleep 0.3; drain
  type $'\x18\x14'; sleep 1.0
  local buf=$(tail -1 $dump 2>/dev/null)
  local ok=1
  [[ -n $want && $buf != *$want* ]] && ok=0
  [[ -n $nowant && $buf == *$nowant* ]] && ok=0
  if (( ok )); then
    print -r -- "ok    $label"
  else
    print -r -- "FAIL  $label: want [$want] nowant [$nowant] got [$buf]"
    fails+=("$label")
  fi
  type $'\x15'; sleep 0.2
}

case_ "task name at arg 1"      'runt fi'         'runt filey'
case_ "NAME slot offers dirs"   'runt filey d'    'd1/'
case_ "PATH slot offers files"  'runt filey f'    'f.txt'
case_ "DIR slot rejects files"  'runt dironly x f' 'runt dironly x f' 'f.txt'
case_ "DIR slot offers dirs"    'runt dironly x d' 'd1/'
case_ "no @args falls back"     'runt plain f'    'f.txt'
case_ "unknown task falls back" 'runt nosuch f'   'f.txt'
case_ "runt flag confuses lookup" 'runt -f Other f' 'f.txt'

if (( ${#fails} )); then
  print -r -- "${#fails} case(s) failed"
  exit 1
fi
print -r -- "all cases passed"
