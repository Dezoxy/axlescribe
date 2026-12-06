use std::process::ExitCode;

#[cfg(any(target_os = "macos", test))]
mod descriptor {
    const EXPECTED_VENDOR: u16 = 0x0483;
    const EXPECTED_PRODUCT: u16 = 0xa0cb;

    fn describe(bytes: &[u8; 18]) -> Result<String, String> {
        let vendor = u16::from_le_bytes([bytes[8], bytes[9]]);
        let product = u16::from_le_bytes([bytes[10], bytes[11]]);
        if bytes[0] != 18
            || bytes[1] != 1
            || vendor != EXPECTED_VENDOR
            || product != EXPECTED_PRODUCT
        {
            return Err("invalid or unexpected USB device descriptor".into());
        }

        let revision = u16::from_le_bytes([bytes[12], bytes[13]]);
        let configurations = bytes[17];
        Ok(format!(
            "USB vendor ID: 0x{vendor:04x}\n\
             USB product ID: 0x{product:04x}\n\
             USB bcdDevice: 0x{revision:04x}\n\
             USB configurations: {configurations}"
        ))
    }

    pub(super) fn probe_result(
        result: i32,
        native_status: i32,
        bytes: &[u8; 18],
    ) -> Result<String, String> {
        match result {
            0 => describe(bytes),
            1 => Err("no matching USB device was found".into()),
            2 => Err("multiple matching USB devices were found".into()),
            3 => Err(format!(
                "macOS USB descriptor request failed ({native_status:#010x})"
            )),
            4 => Err("truncated or invalid USB device descriptor".into()),
            _ => Err(format!("unexpected USB probe result ({result})")),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::probe_result;

        const DEVICE: [u8; 18] = [
            18, 1, 0x00, 0x02, 0, 0, 0, 64, 0x83, 0x04, 0xcb, 0xa0, 0x02, 0x01, 0, 0, 0, 1,
        ];

        #[test]
        fn formats_only_the_requested_descriptor_fields() {
            assert_eq!(
                probe_result(0, 0, &DEVICE).unwrap(),
                "USB vendor ID: 0x0483\nUSB product ID: 0xa0cb\nUSB bcdDevice: 0x0102\nUSB configurations: 1"
            );
        }

        #[test]
        fn reports_native_probe_failures() {
            for (status, message) in [
                (1, "no matching USB device was found"),
                (2, "multiple matching USB devices were found"),
                (3, "macOS USB descriptor request failed (0xe00002c5)"),
                (4, "truncated or invalid USB device descriptor"),
                (5, "unexpected USB probe result (5)"),
            ] {
                assert_eq!(
                    probe_result(status, 0xe00002c5_u32 as i32, &[0; 18]).unwrap_err(),
                    message,
                );
            }
        }

        #[test]
        fn rejects_wrong_length_type_vendor_or_product() {
            for index in [0, 1, 8, 10] {
                let mut bytes = DEVICE;
                bytes[index] = 0;
                assert!(probe_result(0, 0, &bytes).is_err(), "byte index {index}");
            }
        }
    }
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn axlescribe_hex_descriptor(out: *mut u8, native_status: *mut i32) -> i32;
}

#[cfg(target_os = "macos")]
fn probe() -> Result<String, String> {
    let mut bytes = [0; 18];
    let mut native_status = 0;
    // The native function writes at most 18 bytes and one i32 to these valid, distinct buffers.
    let result = unsafe { axlescribe_hex_descriptor(bytes.as_mut_ptr(), &mut native_status) };
    descriptor::probe_result(result, native_status, &bytes)
}

#[cfg(not(target_os = "macos"))]
fn probe() -> Result<String, String> {
    Err("probe-hex-usb is supported only on macOS".into())
}

pub(crate) fn run() -> ExitCode {
    match probe() {
        Ok(description) => {
            println!("{description}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("axlescribe: {error}");
            ExitCode::FAILURE
        }
    }
}
