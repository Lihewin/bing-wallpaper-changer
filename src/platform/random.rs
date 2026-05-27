//! 基于 `BCryptGenRandom` 的安全随机抽样。

use crate::error::{AppError, Result};
use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};

pub fn fill_random(buf: &mut [u8]) -> Result<()> {
    unsafe {
        BCryptGenRandom(None, buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG)
            .ok()
            .map_err(|e| AppError::msg(format!("BCryptGenRandom: {e}")))?;
    }
    Ok(())
}

pub fn gen_range(max: usize) -> Result<usize> {
    if max == 0 {
        return Ok(0);
    }
    let mut bytes = [0u8; 8];
    fill_random(&mut bytes)?;
    Ok(u64::from_le_bytes(bytes) as usize % max)
}

pub fn choose<T: Clone>(slice: &[T]) -> Result<Option<T>> {
    if slice.is_empty() {
        return Ok(None);
    }
    Ok(Some(slice[gen_range(slice.len())?].clone()))
}

pub fn shuffle<T>(slice: &mut [T]) -> Result<()> {
    for i in (1..slice.len()).rev() {
        let j = gen_range(i + 1)?;
        slice.swap(i, j);
    }
    Ok(())
}

pub fn choose_multiple<T: Clone>(slice: &[T], count: usize) -> Result<Vec<T>> {
    let mut indices: Vec<usize> = (0..slice.len()).collect();
    shuffle(&mut indices)?;
    Ok(indices
        .into_iter()
        .take(count.min(slice.len()))
        .map(|i| slice[i].clone())
        .collect())
}
