use crate::desktop::{Clip, Desktop, storage};
use std::{fs, io};
use windows::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::*,
};

fn protect(bytes: &mut [u8], encrypt: bool) -> io::Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let result = if encrypt {
            CryptProtectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        result.map_err(io::Error::other)?;
        let data = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(data)
    }
}

impl Desktop {
    fn write_pins(&self) -> io::Result<()> {
        if self.verify {
            return Ok(());
        }
        let base = storage().ok_or(io::ErrorKind::NotFound)?;
        let path = base.join("pinned.bin");
        if self.pinned_count == 0 {
            if path.exists() {
                fs::remove_file(path)?;
            }
            return Ok(());
        }
        let mut data = Vec::new();
        for item in &self.clips[..self.pinned_count] {
            let (width, height, bytes) = match item {
                Clip::Text(text) => (0u32, 0u32, text.as_bytes()),
                Clip::Picture(image, _) => (
                    image.width as u32,
                    image.height as u32,
                    image.bytes.as_ref(),
                ),
            };
            for value in [width, height, bytes.len() as u32] {
                data.extend(value.to_le_bytes());
            }
            data.extend(bytes);
        }
        fs::create_dir_all(&base)?;
        let temp = base.join("pinned.tmp");
        fs::write(&temp, protect(&mut data, true)?)?;
        fs::rename(temp, path)
    }

    pub fn read_pins(&mut self) {
        if self.verify {
            return;
        }
        let Some(path) = storage().map(|dir| dir.join("pinned.bin")) else {
            return;
        };
        if !fs::metadata(&path).is_ok_and(|meta| meta.len() <= 26_000_000) {
            return;
        }
        let Ok(data) = fs::read(path).and_then(|mut data| protect(&mut data, false)) else {
            self.notify("Cannot unlock saved copies");
            return;
        };
        let mut bytes = data.as_slice();
        while bytes.len() >= 12 && self.clips.len() < 12 {
            let number =
                |offset| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
            let (width, height, size) = (number(0), number(4), number(8));
            let Some(value) = bytes.get(12..12 + size) else {
                break;
            };
            bytes = &bytes[12 + size..];
            if width == 0 && height == 0 && size <= 8192 {
                if let Ok(text) = std::str::from_utf8(value) {
                    self.clips.push(Clip::Text(text.into()));
                }
            } else if width > 0
                && height > 0
                && width.saturating_mul(height) <= 2_000_000
                && size == width * height * 4
                && let Some(cache) = &self.images
            {
                let image = cache.rgba(width as u32, height as u32, value.to_vec());
                self.clips.push(Clip::Picture(
                    arboard::ImageData {
                        width,
                        height,
                        bytes: value.to_vec().into(),
                    },
                    image,
                ));
            }
        }
        self.pinned_count = self.clips.len();
    }

    pub fn pin_clip(&mut self, index: usize) {
        if index >= self.clips.len() {
            return;
        }
        let old = self.pinned_count;
        let item = self.clips.remove(index);
        let position = if index < old {
            self.pinned_count -= 1;
            self.pinned_count
        } else {
            self.pinned_count += 1;
            0
        };
        self.clips.insert(position, item);
        if self.write_pins().is_err() {
            let item = self.clips.remove(position);
            self.clips.insert(index, item);
            self.pinned_count = old;
            self.notify("Could not update pins");
        }
    }

    pub fn clear_copies(&mut self) {
        self.clip_generation = self.clip_generation.wrapping_add(1);
        self.clips.clear();
        self.pinned_count = 0;
        if self.write_pins().is_err() {
            self.notify("Could not delete saved copies");
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn saved_pin_survives_restart_and_clear() {
        use super::*;
        if std::env::var_os("OPENISLAND_TEST_CHILD").is_none() {
            let folder =
                std::env::temp_dir().join(format!("OpenIsland-test-{}", std::process::id()));
            fs::create_dir(&folder).unwrap();
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .env("OPENISLAND_TEST_CHILD", &folder)
                .env("LOCALAPPDATA", &folder)
                .args([
                    "--exact",
                    "pins::tests::saved_pin_survives_restart_and_clear",
                ])
                .status()
                .unwrap();
            fs::remove_dir(folder.join("OpenIsland")).unwrap();
            fs::remove_dir(folder).unwrap();
            assert!(status.success());
            return;
        }
        assert_eq!(
            std::env::var_os("OPENISLAND_TEST_CHILD"),
            std::env::var_os("LOCALAPPDATA")
        );
        fs::create_dir(storage().unwrap()).unwrap();
        let mut first = Desktop::new();
        first.verify = false;
        first.settings.clipboard_history = true;
        first.persist();
        first.settings.widget_tab = 2;
        first.persist();
        first.clips.push(Clip::Text("Only this pin".into()));
        first.clips.push(Clip::Text("Temporary".into()));
        first.pin_clip(0);
        let path = storage().unwrap().join("pinned.bin");
        assert!(
            !fs::read(&path)
                .unwrap()
                .windows(13)
                .any(|bytes| bytes == b"Only this pin")
        );
        let mut second = Desktop::new();
        second.verify = false;
        second.restore();
        assert!(second.settings.clipboard_history);
        assert_eq!(second.settings.widget_tab, 2);
        fs::remove_file(storage().unwrap().join("preferences.json")).unwrap();
        second.read_pins();
        assert_eq!(second.pinned_count, 1);
        assert_eq!(second.clips.len(), 1);
        assert!(matches!(&second.clips[0],Clip::Text(text) if text=="Only this pin"));
        second.clear_copies();
        assert!(!path.exists());
    }

    #[test]
    fn private_roundtrip() {
        let mut bytes = b"synthetic clipboard entry".to_vec();
        let mut encrypted = super::protect(&mut bytes, true).unwrap();
        assert_ne!(encrypted, bytes);
        assert_eq!(super::protect(&mut encrypted, false).unwrap(), bytes);
    }
}
