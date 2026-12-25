//! Silent USB VID/PID detector for Espressif ESP32 and common USB-UART bridge chips.

/// Returns `true` when `(vendor_id, product_id)` matches an ESP32 flashing interface.
#[must_use]
pub fn is_esp32_usb_device(vendor_id: u16, product_id: u16) -> bool {
    match vendor_id {
        0x303A => true,                                  // Native Espressif USB-JTAG / CDC
        0x10C4 => product_id == 0xEA60,                  // Silicon Labs CP2102/CP2104
        0x1A86 => matches!(product_id, 0x7523 | 0x55D4), // QinHeng CH340 / CH9102
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_only_esp32_flashable_usb_devices() {
        assert!(is_esp32_usb_device(0x303A, 0x1001));
        assert!(is_esp32_usb_device(0x10C4, 0xEA60));
        assert!(is_esp32_usb_device(0x1A86, 0x55D4));
        assert!(!is_esp32_usb_device(0x045E, 0x02EA)); // Xbox controller
        assert!(!is_esp32_usb_device(0x054C, 0x0CE6)); // DualSense
    }
}
