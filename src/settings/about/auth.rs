//! LoadOwl-x64.update = 64-byte P1363 signature followed by signed UTF-8 lines.
//! No URLs, paths, options or commands are accepted from release metadata.
use super::updates::version;
use windows::Win32::Security::Cryptography::*;

pub(super) const MAX_METADATA: usize = 512;
pub(super) const MAX_SETUP: usize = 32 * 1024 * 1024;
pub(super) type Hash = [u8; 32];

pub(super) fn sha(bytes: &[u8]) -> Option<Hash> {
    let mut digest = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut digest) }
        .ok()
        .ok()?;
    Some(digest)
}

fn hex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if !s.is_ascii() || s.len() != 2 * N {
        return None;
    }
    let mut result = [0; N];
    for (i, b) in result.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(result)
}

pub(super) fn public_key() -> Option<[u8; 64]> {
    hex(option_env!("LOADOWL_UPDATE_PUBLIC_KEY")?)
}

pub(super) struct Manifest {
    pub size: usize,
    pub installer: Hash,
    pub app: Hash,
}

pub(super) fn verify(bytes: &[u8], tag: &str, key: &[u8; 64]) -> Option<Manifest> {
    if bytes.len() > MAX_METADATA
        || !version(tag)?
            .cmp_precedence(&version(env!("CARGO_PKG_VERSION"))?)
            .is_gt()
    {
        return None;
    }
    let (sig, body) = bytes.split_at_checked(64)?;
    let hash = sha(body)?;
    let mut blob = [0u8; 72];
    blob[..4].copy_from_slice(&BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob[4..8].copy_from_slice(&32u32.to_le_bytes());
    blob[8..].copy_from_slice(key);
    unsafe {
        let mut handle = BCRYPT_KEY_HANDLE::default();
        BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            &mut handle,
            &blob,
            0,
        )
        .ok()
        .ok()?;
        let status = BCryptVerifySignature(handle, None, &hash, sig, BCRYPT_FLAGS(0));
        let _ = BCryptDestroyKey(handle);
        status.ok().ok()?;
    }
    let mut lines = std::str::from_utf8(body).ok()?.lines();
    if lines.next()? != "LoadOwl/windows-x64/1" || lines.next()? != tag {
        return None;
    }
    let size = lines.next()?.parse().ok()?;
    let installer = hex(lines.next()?)?;
    let app = hex(lines.next()?)?;
    if lines.next().is_some() || !(1..=MAX_SETUP).contains(&size) {
        return None;
    }
    Some(Manifest {
        size,
        installer,
        app,
    })
}

impl Manifest {
    pub fn matches(&self, bytes: &[u8]) -> bool {
        bytes.len() == self.size && sha(bytes) == Some(self.installer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_invalid_envelopes() {
        assert_eq!(
            sha(b"abc"),
            hex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        for len in [0, 63, 64, 80, 513] {
            assert!(verify(&vec![0; len], "v99.0.0", &[0; 64]).is_none());
        }
        assert!(verify(&[1; 128], "v0.0.1", &[1; 64]).is_none());
    }
}
