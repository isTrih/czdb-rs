use aes::cipher::{generic_array::GenericArray, BlockDecrypt, KeyInit};
use aes::Aes128;
use base64::{engine::general_purpose, Engine as _};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum DecryptError {
    #[error("Base64 decode error")]
    Base64Error(#[from] base64::DecodeError),
    #[error("Invalid key length")]
    InvalidKeyLength,
    #[error("Decryption error")]
    DecryptionError,
}

pub fn decrypt_aes_ecb(key: &str, data: &[u8]) -> Result<Vec<u8>, DecryptError> {
    let key_bytes = general_purpose::STANDARD.decode(key)?;

    if key_bytes.len() != 16 {
        return Err(DecryptError::InvalidKeyLength);
    }

    if data.is_empty() || !data.len().is_multiple_of(16) {
        return Err(DecryptError::DecryptionError);
    }
    let key = GenericArray::from_slice(&key_bytes);
    let cipher = Aes128::new(key);

    let mut decrypted_data = data.to_vec();

    for chunk in decrypted_data.as_chunks_mut::<16>().0 {
        cipher.decrypt_block(GenericArray::from_mut_slice(chunk));
    }

    // Remove padding (PKCS#7)
    if let Some(&pad_len) = decrypted_data.last() {
        let pad_len = pad_len as usize;
        if pad_len > 0 && pad_len <= 16 && pad_len <= decrypted_data.len() {
            // Verify padding bytes
            let len = decrypted_data.len();
            let valid_padding = decrypted_data[len - pad_len..]
                .iter()
                .all(|&b| b == pad_len as u8);
            if valid_padding {
                decrypted_data.truncate(len - pad_len);
            }
        }
    }

    Ok(decrypted_data)
}

pub fn decrypt_xor(key: &str, data: &mut [u8]) -> Result<(), DecryptError> {
    let key_bytes = general_purpose::STANDARD.decode(key)?;
    if key_bytes.len() != 16 {
        return Err(DecryptError::InvalidKeyLength);
    }

    for (i, byte) in data.iter_mut().enumerate() {
        *byte ^= key_bytes[i % 16];
    }

    Ok(())
}
