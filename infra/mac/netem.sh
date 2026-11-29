#!/usr/bin/env bash
set -euo pipefail

ANCHOR=infosci-ws
PIPE=1
PORT="${PORT:-1883}"

usage() {
  echo "usage: $0 on <delay_ms> <loss_rate> | off" >&2
  exit 2
}

case "${1:-}" in
  on)
    if [[ $# -ne 3 ]]; then
      usage
    fi
    dnctl pipe "$PIPE" config delay "$2" plr "$3"
    {
      cat /etc/pf.conf
      echo "dummynet-anchor \"${ANCHOR}\""
      echo "anchor \"${ANCHOR}\""
    } | pfctl -q -f -
    echo "dummynet in quick proto tcp from any to any port ${PORT} pipe ${PIPE}" | pfctl -q -a "$ANCHOR" -f -
    pfctl -q -E
    ;;
  off)
    pfctl -q -a "$ANCHOR" -F all || true
    dnctl -q flush
    pfctl -q -f /etc/pf.conf
    ;;
  *)
    usage
    ;;
esac
