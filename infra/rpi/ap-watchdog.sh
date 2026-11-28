#!/usr/bin/env bash
set -euo pipefail

IFACE="${IFACE:-wlan0}"
LEASES="${LEASES:-/var/lib/NetworkManager/dnsmasq-${IFACE}.leases}"
GRACE_SECONDS="${GRACE_SECONDS:-20}"
INTERVAL_SECONDS="${INTERVAL_SECONDS:-5}"
MAX_FAILURES="${MAX_FAILURES:-3}"

declare -A failures=()

lease_ip() {
  awk -v mac="$1" 'tolower($2) == tolower(mac) { ip = $3 } END { print ip }' "$LEASES" 2>/dev/null
}

while true; do
  declare -A seen=()
  while read -r mac connected; do
    seen["$mac"]=1
    if ((connected < GRACE_SECONDS)); then
      continue
    fi
    ip="$(lease_ip "$mac")"
    if [[ -z "$ip" ]]; then
      continue
    fi
    if arping -q -c 3 -w 3 -I "$IFACE" "$ip"; then
      failures["$mac"]=0
      continue
    fi
    failures["$mac"]=$((${failures["$mac"]:-0} + 1))
    if ((failures["$mac"] >= MAX_FAILURES)); then
      logger -t ap-watchdog "removing stale station ${mac} (${ip})"
      iw dev "$IFACE" station del "$mac" || true
      failures["$mac"]=0
    fi
  done < <(iw dev "$IFACE" station dump | awk '/^Station/ { mac = $2 } /connected time:/ { print mac, $3 }')
  for mac in "${!failures[@]}"; do
    if [[ -z "${seen[$mac]:-}" ]]; then
      unset 'failures[$mac]'
    fi
  done
  unset seen
  sleep "$INTERVAL_SECONDS"
done
