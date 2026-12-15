use windows::core::PCWSTR;
use windows::Win32::Graphics::Printing::{
    EnumPrintersW, PRINTER_ENUM_CONNECTIONS, PRINTER_ENUM_LOCAL, PRINTER_INFO_4W,
};

pub const VIRTUAL_PRINTER_NAME: &str = "Reverse Print";

pub fn is_virtual_printer_name(name: &str) -> bool {
    name.trim().eq_ignore_ascii_case(VIRTUAL_PRINTER_NAME)
}

pub fn list_target_printers() -> Vec<String> {
    let flags = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
    let mut needed: u32 = 0;
    let mut returned: u32 = 0;

    unsafe {
        let _ = EnumPrintersW(flags, PCWSTR::null(), 4, None, &mut needed, &mut returned);
    }
    if needed == 0 {
        return Vec::new();
    }

    let mut buffer = vec![0u8; needed as usize];
    let ok = unsafe {
        EnumPrintersW(
            flags,
            PCWSTR::null(),
            4,
            Some(buffer.as_mut_slice()),
            &mut needed,
            &mut returned,
        )
    };
    if ok.is_err() || returned == 0 {
        return Vec::new();
    }

    let infos = unsafe {
        std::slice::from_raw_parts(buffer.as_ptr() as *const PRINTER_INFO_4W, returned as usize)
    };

    let mut result = Vec::with_capacity(returned as usize);
    for info in infos {
        if !info.pPrinterName.is_null() {
            let name = unsafe { info.pPrinterName.to_string() }.unwrap_or_default();
            let trimmed = name.trim();
            if !trimmed.is_empty() && !is_virtual_printer_name(trimmed) {
                result.push(trimmed.to_string());
            }
        }
    }
    result.sort_by_key(|a| a.to_lowercase());
    result.dedup();
    result
}
