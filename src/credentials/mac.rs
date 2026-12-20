//! One Keychain authorization unlocks this profile's separate encrypted grants.
//! Only the credential worker owns the key. Never persist the login password.

use super::{
    AppDirs, Error, PROFILE_FILE, PathBuf, ProtectedStore, SealedFiles, profile_of,
    recorded_profile,
};
use ring::{aead, rand::SecureRandom};
use std::collections::HashMap;

type Files = SealedFiles<aead::LessSafeKey>;

pub(super) struct Keychain<P> {
    native: P,
    account: String,
    dir: PathBuf,
    // Remember refusals too. Queued reads must not each open a password dialog.
    files: Option<Result<Files, Error>>,
    // The old Keychain items have independent access controls.
    legacy_denials: HashMap<String, Error>,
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
            legacy_denials: HashMap::new(),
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

impl<S: super::Sealer> SealedFiles<S> {
    pub(super) fn write_verified(&self, key: &str, secret: &[u8]) -> Result<(), Error> {
        // A crash or failed verification must leave the previous grant
        // authoritative. Never fall back to a stale item on an authentication
        // failure of a published file.
        let path = self.path(key);
        let pending = path.with_extension("pending");
        let publish = || {
            self.write_at(key, secret, &pending)?;
            if self.read_at(key, &pending)?.as_deref() != Some(secret) {
                return Err(Error::Verification);
            }
            std::fs::rename(&pending, &path).map_err(|_| Error::Filesystem)?;
            // The caller deletes the native item next, so the move must reach
            // the disk first. Windows, where only tests run this, cannot open
            // a directory as a file.
            if cfg!(unix) {
                std::fs::File::open(&self.dir)
                    .and_then(|dir| dir.sync_all())
                    .map_err(|_| Error::Filesystem)?;
            }
            Ok(())
        };
        if let Err(error) = publish() {
            let _ = super::remove_file(&pending);
            return Err(error);
        }

        Ok(())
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
        if let Some(error) = self.legacy_denials.get(key) {
            return Err(*error);
        }
        let bytes = match self.native.read(key) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return Ok(None),
            Err(error) => {
                // macOS also reports a cancelled prompt as a platform failure.
                if matches!(error, Error::Locked | Error::Unavailable) {
                    self.legacy_denials.insert(key.to_owned(), error);
                }
                return Err(error);
            }
        };
        self.write(key, &bytes)?;
        Ok(Some(bytes))
    }

    fn read_after_older_version(&mut self, key: &str) -> Result<Option<Vec<u8>>, Error> {
        // After a downgrade, an older version saves its sign-in to its own
        // item and leaves the file. A moved item is gone, so reading it
        // prompts only when that version saved one.
        if Files::path_in(&self.dir, key)
            .try_exists()
            .map_err(|_| Error::Filesystem)?
            && !self.legacy_denials.contains_key(key)
        {
            match self.native.read(key) {
                Ok(Some(bytes)) => {
                    self.write(key, &bytes)?;
                    return Ok(Some(bytes));
                }
                Ok(None) => {}
                // The file still holds this version's last grant.
                Err(error) => {
                    log::warn!("could not read the grant an older version saved: {error:?}");
                    if matches!(error, Error::Locked | Error::Unavailable) {
                        self.legacy_denials.insert(key.to_owned(), error);
                    }
                }
            }
        }
        self.read(key)
    }

    fn write(&mut self, key: &str, secret: &[u8]) -> Result<(), Error> {
        let files = self.files(true)?;
        files.write_verified(key, secret)?;

        // Every subsequent save retries cleanup. Explicit sign-out still
        // reports deletion failures and retains its revocation marker.
        if let Err(error) = self.native.delete(key) {
            log::warn!("could not remove the previous Keychain item: {error:?}");
        }
        Ok(())
    }

    fn delete(&mut self, key: &str) -> Result<(), Error> {
        // Sign-out must work even when the user denied access to the key.
        let path = Files::path_in(&self.dir, key);
        super::remove_file(&path)
            .and(super::remove_file(&path.with_extension("pending")))
            .and(self.native.delete(key))
    }
}
