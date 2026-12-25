# Atrium TVOS — ESP32 Bridge Firmware

Static release artifacts and `manifest.json` are published exclusively to **GitHub Releases** (`esp32-bridge-v1.0`) to keep hosting 100% free.

- `cec-wol`: Spare HDMI-port CEC control + Wi-Fi Wake-on-LAN transmitter (`esp32s3`).
- `ir-nvs`: IR receiver/blaster with NVS learning protocol (`LEARN <BUTTON>`, `SEND <BUTTON>`, `SAVE_NVS`) (`esp32c3`).

Update each entry's `sha256` field in `manifest.json` after building release `.bin` images with ESP-IDF.
