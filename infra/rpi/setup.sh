#!/usr/bin/env bash
set -euo pipefail

: "${WIFI_SSID:?WIFI_SSID is required}"
: "${WIFI_PASSWORD:?WIFI_PASSWORD is required}"
AP_ADDRESS="${AP_ADDRESS:-10.42.0.1/24}"
WIFI_CHANNEL="${WIFI_CHANNEL:-6}"
WIFI_COUNTRY="${WIFI_COUNTRY:-JP}"
CONNECTION=ws-ap
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

apt_opts=()
if [[ -n "${APT_PROXY:-}" ]]; then
  apt_opts=(-o "Acquire::http::Proxy=${APT_PROXY}" -o "Acquire::https::Proxy=${APT_PROXY}")
fi

export DEBIAN_FRONTEND=noninteractive
apt-get "${apt_opts[@]}" update
apt-get "${apt_opts[@]}" install -y --no-install-recommends mosquitto mosquitto-clients iw iputils-arping tcpdump

install -m 0644 "${HERE}/workshop.conf" /etc/mosquitto/conf.d/workshop.conf
systemctl enable mosquitto
systemctl restart mosquitto

raspi-config nonint do_wifi_country "${WIFI_COUNTRY}"
nmcli radio wifi on

nmcli connection delete "${CONNECTION}" >/dev/null 2>&1 || true
nmcli connection add type wifi ifname wlan0 con-name "${CONNECTION}" autoconnect yes \
  ssid "${WIFI_SSID}" \
  802-11-wireless.mode ap \
  802-11-wireless.band bg \
  802-11-wireless.channel "${WIFI_CHANNEL}" \
  ipv4.method shared \
  ipv4.addresses "${AP_ADDRESS}" \
  ipv6.method disabled \
  wifi-sec.key-mgmt wpa-psk \
  wifi-sec.proto rsn \
  wifi-sec.pairwise ccmp \
  wifi-sec.group ccmp \
  wifi-sec.pmf disable \
  wifi-sec.psk "${WIFI_PASSWORD}"
nmcli connection up "${CONNECTION}"

install -m 0755 "${HERE}/ap-watchdog.sh" /usr/local/bin/ap-watchdog
install -m 0644 "${HERE}/ap-watchdog.service" /etc/systemd/system/ap-watchdog.service
systemctl daemon-reload
systemctl enable ap-watchdog
systemctl restart ap-watchdog

iw dev wlan0 info
systemctl --no-pager --lines=0 status mosquitto
