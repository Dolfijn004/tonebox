#!/usr/bin/env bash
set -euo pipefail
source <(sed -n "/^# BEGIN owned link-handler functions$/,/^# END owned link-handler functions$/p" "$(dirname "$0")/../install-linux.sh")
t="$(mktemp -d)"; trap 'rm -f -- "$t/config/mimeapps.list" "$t/log"; rmdir "$t/config" "$t"' EXIT
export HOME="$t" XDG_CONFIG_HOME="$t/config" XDG_DATA_HOME="$t/share";mkdir -p "$XDG_CONFIG_HOME"
info(){ :; }; warn(){ :; }
xdg-mime(){ if [ "$1" = query ]; then printf '%s' "${CURRENT:-}"; else printf '%s\n' "$*" >>"$t/log";fi; }
CURRENT='other.desktop';tonebox_register_links;[ ! -f "$t/log" ]
CURRENT='';tonebox_register_links;grep -qx 'default tonebox.desktop x-scheme-handler/tonebox' "$t/log"
CURRENT='tonebox.desktop';tonebox_register_links;[ "$(wc -l < "$t/log")" -eq 1 ]
printf '%s\n' '[Default Applications]' 'x-scheme-handler/tonebox=other.desktop;tonebox.desktop;' 'x-scheme-handler/http=keep.desktop;' '[Added Associations]' 'x-scheme-handler/tonebox=tonebox.desktop;' '[Removed Associations]' 'x-scheme-handler/tonebox=tonebox.desktop;' >"$XDG_CONFIG_HOME/mimeapps.list"
tonebox_forget_link_default
expected="$(printf '%s\n' '[Default Applications]' 'x-scheme-handler/tonebox=other.desktop;' 'x-scheme-handler/http=keep.desktop;' '[Added Associations]' '[Removed Associations]' 'x-scheme-handler/tonebox=tonebox.desktop;')"
[ "$(cat "$XDG_CONFIG_HOME/mimeapps.list")" = "$expected" ]
tonebox_forget_link_default;[ "$(cat "$XDG_CONFIG_HOME/mimeapps.list")" = "$expected" ]
printf 'PASS Linux handler: absent, owned, existing foreign choice, unregistration and idempotence; other associations preserved.\n'
