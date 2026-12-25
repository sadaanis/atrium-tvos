//! Guided Easy Anti-Cheat Linux v2 wizard state machine (Spec §6.4).

use atrium_ipc::EacDiagnostic;
use serde::{Deserialize, Serialize};

/// Action surfaced to the user in the guided EACv2 wizard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EacWizardStep {
    Ready,
    NeedsBiosSetup {
        checklist: Vec<String>,
        reboot_cmd: String,
    },
    NeedsProvisioning {
        command: String,
        luks_warning: bool,
    },
    PromptBootNext {
        game_id: String,
        message: String,
        command: String,
    },
}

/// Evaluates an `EacDiagnostic` into the exact guided step to display in Settings or launch modal.
#[must_use]
pub fn evaluate_eac_wizard(diag: &EacDiagnostic, pending_game_id: Option<&str>) -> EacWizardStep {
    let mut bios_missing = Vec::new();
    if !diag.tpm2_present {
        bios_missing.push("1. Enable TPM 2.0 (fTPM / PTT) in UEFI/BIOS".to_string());
    }
    if !diag.iommu_active {
        bios_missing.push("2. Enable IOMMU (VT-d / AMD-Vi) in UEFI/BIOS".to_string());
    }
    if !diag.secure_boot_enabled && !diag.setup_mode_disabled {
        bios_missing.push("3. Enter UEFI Setup Mode / clear Secure Boot keys".to_string());
    }

    if !bios_missing.is_empty() {
        return EacWizardStep::NeedsBiosSetup {
            checklist: bios_missing,
            reboot_cmd: "systemctl reboot --firmware-setup".to_string(),
        };
    }

    if !diag.ready {
        return EacWizardStep::NeedsProvisioning {
            command: "eac-setup -y".to_string(),
            luks_warning: diag.luks_or_bitlocker_warning,
        };
    }

    if !diag.running_eac_kernel
        && let Some(game_id) = pending_game_id
    {
        return EacWizardStep::PromptBootNext {
            game_id: game_id.to_string(),
            message: "Reboot into EACv2 and launch automatically?".to_string(),
            command: "eac-setup boot".to_string(),
        };
    }

    EacWizardStep::Ready
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_bios_provisioning_and_bootnext_states() {
        let missing_bios = EacDiagnostic {
            ready: false,
            secure_boot_enabled: false,
            setup_mode_disabled: false,
            tpm2_present: false,
            iommu_active: false,
            luks_or_bitlocker_warning: false,
            running_eac_kernel: false,
            failed_count: 3,
            warning_count: 0,
            checks: vec![],
        };
        assert!(matches!(
            evaluate_eac_wizard(&missing_bios, None),
            EacWizardStep::NeedsBiosSetup { .. }
        ));

        let needs_setup = EacDiagnostic {
            ready: false,
            secure_boot_enabled: true,
            setup_mode_disabled: true,
            tpm2_present: true,
            iommu_active: true,
            luks_or_bitlocker_warning: true,
            running_eac_kernel: false,
            failed_count: 1,
            warning_count: 0,
            checks: vec![],
        };
        assert!(matches!(
            evaluate_eac_wizard(&needs_setup, None),
            EacWizardStep::NeedsProvisioning {
                luks_warning: true,
                ..
            }
        ));

        let ready_std_kernel = EacDiagnostic {
            ready: true,
            secure_boot_enabled: true,
            setup_mode_disabled: true,
            tpm2_present: true,
            iommu_active: true,
            luks_or_bitlocker_warning: false,
            running_eac_kernel: false,
            failed_count: 0,
            warning_count: 0,
            checks: vec![],
        };
        assert!(matches!(
            evaluate_eac_wizard(&ready_std_kernel, Some("fortnite")),
            EacWizardStep::PromptBootNext { .. }
        ));
        assert_eq!(
            evaluate_eac_wizard(&ready_std_kernel, None),
            EacWizardStep::Ready
        );
    }
}
