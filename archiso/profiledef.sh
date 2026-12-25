#!/usr/bin/env bash
# Atrium TVOS V1 archiso profile definition (clean Arch base + selective CachyOS packages)

iso_name="atrium-tvos"
iso_label="ATRIUM_TVOS_10"
iso_publisher="Atrium TVOS <https://anid.sadaani.com>"
iso_application="Atrium TVOS Live Installer"
iso_version="1.0"
install_dir="arch"
buildmodes=('iso')
bootmodes=('uefi-x64.systemd-boot.esp' 'uefi-x64.systemd-boot.eltorito')
arch="x86_64"
pacman_conf="pacman.conf"
airootfs_image_type="squashfs"
airootfs_image_tool_options=('-comp' 'zstd' '-Xcompression-level' '6' '-b' '1M')
file_permissions=(
  ["/usr/lib/systemd/system-sleep/atrium-dongle-guard"]="0:0:755"
  ["/usr/local/bin/atrium-iptv-sync"]="0:0:755"
  ["/usr/local/bin/atrium-live-session"]="0:0:755"
  ["/usr/local/bin/atrium-session"]="0:0:755"
)
