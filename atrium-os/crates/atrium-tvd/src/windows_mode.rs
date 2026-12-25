//! Guided Windows Mode (Win11 KVM + VFIO 4K DRM) prerequisite checks & libvirt XML builder.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Preflight probe result for Windows Mode KVM/VFIO readiness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsModePreflight {
    pub kvm_present: bool,
    pub iommu_groups_present: bool,
    pub ovmf_present: bool,
    pub ready: bool,
}

/// Inspects host kernel/firmware paths for KVM/VFIO support.
#[must_use]
pub fn check_preflight() -> WindowsModePreflight {
    let kvm_present = Path::new("/dev/kvm").exists();
    let iommu_groups_present = Path::new("/sys/kernel/iommu_groups")
        .read_dir()
        .is_ok_and(|mut d| d.next().is_some());
    let ovmf_present = Path::new("/usr/share/edk2/x64/OVMF_CODE.4m.fd").exists();
    WindowsModePreflight {
        kvm_present,
        iommu_groups_present,
        ovmf_present,
        ready: kvm_present && iommu_groups_present && ovmf_present,
    }
}

/// Generates a minimal Q35 + OVMF + Hyper-V libvirt domain XML template with VFIO GPU passthrough.
#[must_use]
pub fn render_libvirt_xml(vm_name: &str, pci_bus: &str, pci_slot: &str, pci_func: &str) -> String {
    format!(
        r#"<domain type='kvm'>
  <name>{vm_name}</name>
  <memory unit='GiB'>8</memory>
  <vcpu placement='static'>4</vcpu>
  <os firmware='efi'>
    <type arch='x86_64' machine='q35'>hvm</type>
  </os>
  <features>
    <acpi/>
    <apic/>
    <hyperv mode='custom'>
      <relaxed state='on'/>
      <vapic state='on'/>
      <spinlocks state='on' retries='8191'/>
    </hyperv>
  </features>
  <devices>
    <hostdev mode='subsystem' type='pci' managed='yes'>
      <source>
        <address domain='0x0000' bus='{pci_bus}' slot='{pci_slot}' function='{pci_func}'/>
      </source>
    </hostdev>
  </devices>
</domain>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_q35_vfio_domain_xml() {
        let xml = render_libvirt_xml("atrium-win11", "0x01", "0x00", "0x0");
        assert!(xml.contains("machine='q35'"));
        assert!(xml.contains("firmware='efi'"));
        assert!(xml.contains("bus='0x01' slot='0x00' function='0x0'"));
    }
}
