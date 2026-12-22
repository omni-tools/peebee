# Source this file to make `pb load` evaluate clipboard text in the current shell.
function pb() {
  local peebee_bin=${PEEBEE_BIN:-peebee}

  if [[ ${1-} == load && $# == 1 ]]; then
    local clipboard_text
    clipboard_text=$("$peebee_bin" paste) || return $?
    eval "$clipboard_text"
    return $?
  fi

  command "$peebee_bin" "$@"
}
