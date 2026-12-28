/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 10:51:10.876746
+ Revised: 	2026/12/28 14:23:40.202275
*/

//! What tells this computer from others for the trial: Windows' system ID, which lives in the
//! security chip or the firmware and so outlives a new installation of Windows, or else the ID of
//! the installation itself. It never leaves the computer;
//! [`clavren_protocol::trial::computer_hash`] of it does. A virtual machine has no lasting identity
//! (each new one is a new computer), so it can be recognised and refused.

/// Whether this is a virtual machine of a kind it can recognise, where [`crate::Config::with_trial`]
/// gives no trial: the application may say so next to its key prompt. A computer that only uses
/// virtualisation for its own protection (as Windows 11 does) isn't one. Never goes online.
pub fn is_virtual_machine() -> bool {
    let (maker, model) = system::maker_and_model();
    runs_under_hypervisor() || is_virtual_hardware(&maker, &model)
}

/// Whether the maker or model a computer gives itself is a virtual one's.
fn is_virtual_hardware(maker: &str, model: &str) -> bool {
    const MAKERS: [&str; 8] = ["vmware", "innotek", "qemu", "xen", "parallels", "bochs", "amazon ec2", "google"];
    const MODELS: [&str; 6] = ["virtual machine", "virtualbox", "vmware", "kvm", "standard pc (", "hvm domu"];
    let (maker, model) = (maker.to_lowercase(), model.to_lowercase());
    // Google also makes laptops: only its cloud machines are virtual
    let google_laptop = maker.starts_with("google") && !model.contains("compute engine");
    (MAKERS.iter().any(|name| maker.starts_with(name)) && !google_laptop)
        || MODELS.iter().any(|name| model.contains(name))
}

/// The processor names the hypervisor a virtual machine runs under. Windows' own also runs under
/// ordinary Windows installations, which are then allowed to create virtual machines.
#[cfg(target_arch = "x86_64")]
fn runs_under_hypervisor() -> bool {
    use std::arch::x86_64::__cpuid;

    const HYPERVISOR_PRESENT: u32 = 1 << 31;
    const CREATE_PARTITIONS: u32 = 1;
    if __cpuid(1).ecx & HYPERVISOR_PRESENT == 0 {
        return false;
    }
    let vendor = __cpuid(0x4000_0000);
    let name: Vec<u8> = [vendor.ebx, vendor.ecx, vendor.edx].iter().flat_map(|part| part.to_le_bytes()).collect();
    is_guest(&name, __cpuid(0x4000_0003).ebx & CREATE_PARTITIONS != 0)
}

#[cfg(not(target_arch = "x86_64"))]
fn runs_under_hypervisor() -> bool {
    false
}

#[cfg(target_arch = "x86_64")]
fn is_guest(hypervisor: &[u8], creates_partitions: bool) -> bool {
    const GUESTS: [&[u8; 12]; 7] = [
        b"VMwareVMware",
        b"VBoxVBoxVBox",
        b"KVMKVMKVM\0\0\0",
        b"XenVMMXenVMM",
        b"TCGTCGTCGTCG",
        b" lrpepyh  vr",
        b"bhyve bhyve ",
    ];
    (hypervisor == b"Microsoft Hv" && !creates_partitions) || GUESTS.iter().any(|guest| guest.as_slice() == hypervisor)
}

pub(crate) use system::machine_id;

/// The ID of this installation of Windows, whatever [`machine_id`] says.
pub(crate) fn installation_id() -> Option<String> {
    system::installation_id().ok()
}

/// An empty ID would make every such computer the same one.
fn present(id: &str) -> std::io::Result<String> {
    let id = id.trim();
    if id.is_empty() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "the machine ID is empty"));
    }
    Ok(id.to_string())
}

#[cfg(windows)]
mod system {
    use windows::Storage::Streams::DataReader;
    use windows::System::Profile::{SystemIdentification, SystemIdentificationSource};
    use windows_sys::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY, RegGetValueW,
    };

    pub(crate) fn machine_id() -> std::io::Result<String> {
        firmware_id().map_or_else(installation_id, Ok)
    }

    pub(super) fn installation_id() -> std::io::Result<String> {
        super::present(&registry("SOFTWARE\\Microsoft\\Cryptography", "MachineGuid")?)
    }

    /// Windows' system ID when it comes from the security chip or the firmware; one it keeps in
    /// the registry lasts no longer than `MachineGuid`.
    fn firmware_id() -> Option<String> {
        let lasting = || -> windows::core::Result<Option<String>> {
            let info = SystemIdentification::GetSystemIdForPublisher()?;
            if !matches!(info.Source()?, SystemIdentificationSource::Tpm | SystemIdentificationSource::Uefi) {
                return Ok(None);
            }
            let reader = DataReader::FromBuffer(&info.Id()?)?;
            let mut bytes = vec![0u8; reader.UnconsumedBufferLength()? as usize];
            reader.ReadBytes(&mut bytes)?;
            Ok((!bytes.is_empty()).then(|| clavren_protocol::encoding::encode(&bytes)))
        };
        lasting()
            .inspect_err(|error| tracing::warn!(%error, "Windows gave no system ID; using the installation's"))
            .ok()
            .flatten()
    }

    pub(super) fn maker_and_model() -> (String, String) {
        const BIOS: &str = "HARDWARE\\DESCRIPTION\\System\\BIOS";
        let read = |name| registry(BIOS, name).unwrap_or_default();
        (read("SystemManufacturer"), read("SystemProductName"))
    }

    /// A text value under `HKEY_LOCAL_MACHINE`.
    #[allow(unsafe_code)]
    fn registry(key: &str, name: &str) -> std::io::Result<String> {
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (key, name) = (wide(key), wide(name));
        let mut buffer = [0u16; 256];
        let mut bytes = size_of_val(&buffer) as u32;
        // SAFETY: the names are NUL-terminated and outlive the call, as does the buffer, into which
        // it writes at most `bytes` bytes, setting `bytes` to what it wrote.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                key.as_ptr(),
                name.as_ptr(),
                // the 64-bit value also for a 32-bit program, or the two would be different computers
                RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if status != 0 {
            return Err(std::io::Error::from_raw_os_error(status.cast_signed()));
        }
        Ok(String::from_utf16_lossy(&buffer[..bytes as usize / 2]).trim_end_matches('\0').to_string())
    }
}

#[cfg(target_os = "linux")]
mod system {
    pub(crate) fn machine_id() -> std::io::Result<String> {
        super::present(&std::fs::read_to_string("/etc/machine-id")?)
    }

    pub(super) fn installation_id() -> std::io::Result<String> {
        machine_id()
    }

    pub(super) fn maker_and_model() -> (String, String) {
        let read = |name| std::fs::read_to_string(format!("/sys/class/dmi/id/{name}")).unwrap_or_default();
        (read("sys_vendor"), read("product_name"))
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod system {
    pub(crate) fn machine_id() -> std::io::Result<String> {
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "no machine ID on this system"))
    }

    pub(super) fn installation_id() -> std::io::Result<String> {
        machine_id()
    }

    pub(super) fn maker_and_model() -> (String, String) {
        Default::default()
    }
}

#[cfg(test)]
mod tests;
