/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/12/28 12:11:09.982259
+ Revised: 	2026/12/28 14:23:40.276275
*/

use super::*;

#[cfg(any(windows, target_os = "linux"))]
#[test]
fn this_computer_has_an_id_that_stays_the_same() {
    let id = machine_id().unwrap();
    assert!(id.len() >= 32, "too short to be unique");
    assert_eq!(id, machine_id().unwrap());
    println!("a virtual machine: {}", is_virtual_machine());
}

#[test]
fn an_empty_id_is_refused() {
    assert!(present(" \n").is_err());
}

#[test]
fn virtual_hardware_is_told_from_real() {
    for (maker, model) in [
        ("VMware, Inc.", "VMware20,1"),
        ("innotek GmbH", "VirtualBox"),
        ("QEMU", "Standard PC (Q35 + ICH9, 2009)"),
        ("Microsoft Corporation", "Virtual Machine"),
        ("Amazon EC2", "g4dn.xlarge"),
        ("Google", "Google Compute Engine"),
        ("Parallels Software International Inc.", "Parallels ARM Virtual Machine"),
    ] {
        assert!(is_virtual_hardware(maker, model), "{maker} {model}");
    }
    for (maker, model) in [
        ("Microsoft Corporation", "Surface Laptop 5"),
        ("Google", "Eve"),
        ("ASUSTeK COMPUTER INC.", "ROG STRIX B550-F"),
        ("System manufacturer", "System Product Name"),
        ("", ""),
    ] {
        assert!(!is_virtual_hardware(maker, model), "{maker} {model}");
    }
}

/// Windows 11 runs under its own hypervisor on ordinary computers, which mustn't be refused.
#[cfg(target_arch = "x86_64")]
#[test]
fn windows_under_its_own_hypervisor_is_no_virtual_machine() {
    assert!(!is_guest(b"Microsoft Hv", true));
    assert!(is_guest(b"Microsoft Hv", false));
    assert!(is_guest(b"VMwareVMware", false));
    assert!(!is_guest(b"SomethingNew", false), "unknown ones get the benefit of the doubt");
}
