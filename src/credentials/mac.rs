//! One Keychain authorization unlocks this profile's separate encrypted grants.
//! Only the credential worker owns the key. Never persist the login password.

use super::{
    AppDirs, Error, PROFILE_FILE, PathBuf, ProtectedStore, SealedFiles, profile_of,
    recorded_profile,
};
use ring::{aead, rand::SecureRandom};

type Files = SealedFiles<aead::LessSafeKey>;

pub(super) struct Keychain<P> {
    native: P,
    account: String,
    dir: PathBuf,
    // Remember refusals too. Queued reads must not each open a password dialog.
    files: Option<Result<Files, Error>>,
}

impl<P: ProtectedStore> Keychain<P> {
    pub(super) fn account(dirs: &AppDirs) -> String {
        let profile =
            recorded_profile(&dirs.state, PROFILE_FILE).unwrap_or_else(|| profile_of(&dirs.state));
        format!("{profile}:encryption-key-v1")
    }

    pub(super) fn new(dirs: &AppDirs, native: P) -> Self {
        Self {
            native,
            account: Self::account(dirs),
            dir: dirs.state.join("credential-storage"),
            files: None,
        }
    }

    fn unlock(&mut self, create: bool) -> Result<Option<Files>, Error> {
        let mut bytes = match self.native.read(&self.account)? {
            Some(bytes) => bytes,
            None if create => {
                let mut bytes = vec![0; aead::AES_256_GCM.key_len()];
                ring::rand::SystemRandom::new()
                    .fill(&mut bytes)
                    .map_err(|_| Error::Unavailable)?;
                self.native.write(&self.account, &bytes)?;
                if self.native.read(&self.account)?.as_ref() != Some(&bytes) {
                    return Err(Error::Verification);
                }
                bytes
            }
            None => return Ok(None),
        };
        let key = aead::UnboundKey::new(&aead::AES_256_GCM, &bytes);
        bytes.fill(0);
        Ok(Some(SealedFiles {
            dir: self.dir.clone(),
            sealer: aead::LessSafeKey::new(key.map_err(|_| Error::Invalid)?),
        }))
    }

    fn files(&mut self, create: bool) -> Result<&mut Files, Error> {
        if self.files.is_none() {
            // A missing key cannot open existing files. A later explicit
            // sign-in can still create a key, unlike a denied Keychain read.
            self.files = self.unlock(create).transpose();
        }
        self.files
            .as_mut()
            .ok_or(Error::Unavailable)?
            .as_mut()
            .map_err(|e| *e)
    }
}

impl<P: ProtectedStore> ProtectedStore for Keychain<P> {
    fn read(&mut self, key: &str) -> Result<Option<Vec<u8>>, Error> {
        if Files::path_in(&self.dir, key)
            .try_exists()
            .map_err(|_| Error::Filesystem)?
        {
            return self.files(false)?.read(key);
        }
        // Older versions saved each grant separately. Move only the requested
        // item and retain the original until the encrypted file reads back.
        if let Some(Err(error)) = self.files {
            return Err(error);
        }
        let bytes = match self.native.read(key) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return Ok(None),
            Err(error) => {
                // macOS also reports a cancelled prompt as a platform failure.
                if matches!(error, Error::Locked | Error::Unavailable) {
                    self.files = Some(Err(error));
                }
                return Err(error);
            }
        };
        self.write(key, &bytes)?;
        Ok(Some(bytes))
    }

    fn write(&mut self, key: &str, secret: &[u8]) -> Result<(), Error> {
        let files = self.files(true)?;
        files.write(key, secret)?;
        if files.read(key)?.as_deref() != Some(secret) {
            return Err(Error::Verification);
        }
        self.native.delete(key)
    }

    fn delete(&mut self, key: &str) -> Result<(), Error> {
        // Sign-out must work even when the user denied access to the key.
        let file = super::remove_file(&Files::path_in(&self.dir, key));
        file.and(self.native.delete(key))
    }
}
