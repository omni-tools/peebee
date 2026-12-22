#!/bin/zsh
set -eu

repo_root=${0:A:h:h}
tmp_dir=$(mktemp -d)
trap 'rm -rf "$tmp_dir"' EXIT

cat > "$tmp_dir/peebee" <<'STUB'
#!/bin/sh
case "$1" in
  paste) printf '%s\n' 'loaded_value=from_clipboard' ;;
  *) printf '%s\n' "$*" >> "$PEEBEE_CALL_LOG" ;;
esac
STUB
chmod +x "$tmp_dir/peebee"
export PEEBEE_CALL_LOG="$tmp_dir/calls"
export PEEBEE_BIN="$tmp_dir/peebee"
source "$repo_root/shell/peebee.zsh"

pb load
[[ "$loaded_value" == from_clipboard ]]
pb copy
[[ "$(cat "$PEEBEE_CALL_LOG")" == copy ]]
