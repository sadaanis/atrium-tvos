/*
 * Atrium TVOS ESP32 Bridge Firmware (Reference Skeleton — ESP-IDF v5+)
 *
 * Modules:
 *  - Spare HDMI-port CEC bridge (power/input wake & standby)
 *  - Wi-Fi Wake-on-LAN magic packet relay
 *  - IR receiver / blaster with NVS key-value learning (`LEARN`, `SEND`, `SAVE_NVS`)
 */

#include <stdio.h>
#include <string.h>

void app_main(void) {
    printf("ATRIUM_BRIDGE_READY v1.0.0 (CEC/WoL/IR-NVS)\n");
    /* Serial protocol handlers match atrium-os/crates/atrium-bridge/src/ir_nvs.rs */
}
