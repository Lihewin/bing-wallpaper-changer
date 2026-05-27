//! 注册表读写薄封装：`HKEY` 自动 close、UTF-16 字符串值。

use crate::error::{AppError, Result};
use windows::core::PCWSTR;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ,
};

pub struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl RegKey {
    pub fn open(hkey: HKEY, subkey: &str) -> Result<Self> {
        let subkey_wide = to_wide(subkey);
        let mut result = HKEY::default();
        unsafe {
            RegOpenKeyExW(
                hkey,
                PCWSTR(subkey_wide.as_ptr()),
                0,
                KEY_SET_VALUE,
                &mut result,
            )
            .ok()
            .map_err(|e| AppError::msg(format!("RegOpenKeyExW: {e}")))?;
        }
        Ok(Self(result))
    }

    pub fn create(hkey: HKEY, subkey: &str) -> Result<Self> {
        let subkey_wide = to_wide(subkey);
        let mut result = HKEY::default();
        unsafe {
            RegCreateKeyExW(
                hkey,
                PCWSTR(subkey_wide.as_ptr()),
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut result,
                None,
            )
            .ok()
            .map_err(|e| AppError::msg(format!("RegCreateKeyExW: {e}")))?;
        }
        Ok(Self(result))
    }

    pub fn set_string(&self, name: &str, value: &str) -> Result<()> {
        let name_wide = to_wide(name);
        let value_wide = to_wide(value);
        let byte_len = (value_wide.len() * 2) as u32;
        unsafe {
            RegSetValueExW(
                self.0,
                PCWSTR(name_wide.as_ptr()),
                0,
                REG_SZ,
                Some(std::slice::from_raw_parts(
                    value_wide.as_ptr() as *const u8,
                    byte_len as usize,
                )),
            )
            .ok()
            .map_err(|e| AppError::msg(format!("RegSetValueExW: {e}")))?;
        }
        Ok(())
    }

    pub fn set_u32(&self, name: &str, value: u32) -> Result<()> {
        let name_wide = to_wide(name);
        let bytes = value.to_le_bytes();
        unsafe {
            RegSetValueExW(
                self.0,
                PCWSTR(name_wide.as_ptr()),
                0,
                REG_DWORD,
                Some(&bytes),
            )
            .ok()
            .map_err(|e| AppError::msg(format!("RegSetValueExW: {e}")))?;
        }
        Ok(())
    }

    pub fn delete_value(&self, name: &str) -> Result<()> {
        let name_wide = to_wide(name);
        unsafe {
            RegDeleteValueW(self.0, PCWSTR(name_wide.as_ptr()))
                .ok()
                .map_err(|e| AppError::msg(format!("RegDeleteValueW: {e}")))?;
        }
        Ok(())
    }
}
