use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

pub const MAX_FILE: usize = 2 * 1024 * 1024;
pub const MAX_TEXT: usize = 512 * 1024;
pub const MAX_RICH: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 BOM",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16Be => "UTF-16 BE",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Lf,
    CrLf,
    Cr,
}

impl Ending {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::CrLf => "CRLF",
            Self::Cr => "CR",
        }
    }
}

pub fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(invalid("Only ordinary files can be opened."));
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_FILE {
        return Err(invalid("File exceeds the 2 MiB input limit."));
    }
    Ok(bytes)
}

pub fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn decode(bytes: &[u8]) -> io::Result<(String, Encoding, Ending)> {
    let (text, encoding) = if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        let le = bytes[0] == 0xff;
        let bytes = &bytes[2..];
        if bytes.len() % 2 != 0 {
            return Err(invalid("Incomplete UTF-16 code unit."));
        }
        let units: Vec<u16> = bytes.chunks_exact(2).map(|p| {
            if le { u16::from_le_bytes([p[0], p[1]]) } else { u16::from_be_bytes([p[0], p[1]]) }
        }).collect();
        (String::from_utf16(&units).map_err(|_| invalid("Invalid UTF-16 text."))?,
         if le { Encoding::Utf16Le } else { Encoding::Utf16Be })
    } else {
        let bom = bytes.starts_with(&[0xef, 0xbb, 0xbf]);
        let value = if bom { &bytes[3..] } else { bytes };
        (std::str::from_utf8(value).map_err(|_| invalid("Not supported Unicode text. No lossy decoding performed."))?.to_owned(),
         if bom { Encoding::Utf8Bom } else { Encoding::Utf8 })
    };
    if text.len() > MAX_TEXT || text.chars().any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t')) {
        return Err(invalid("Text is too large or contains unsupported binary/control characters."));
    }
    let crlf = text.matches("\r\n").count();
    let cr = text.matches('\r').count() - crlf;
    let lf = text.matches('\n').count() - crlf;
    if [crlf, cr, lf].iter().filter(|&&n| n > 0).count() > 1 {
        return Err(invalid("Mixed line endings are not yet supported; the file has not been changed."));
    }
    let ending = if crlf > 0 { Ending::CrLf } else if cr > 0 { Ending::Cr } else if lf > 0 { Ending::Lf } else { Ending::CrLf };
    Ok((normalize(&text), encoding, ending))
}

pub fn encode(text: &str, encoding: Encoding, ending: Ending) -> io::Result<Vec<u8>> {
    if text.len() > MAX_TEXT || text.contains('\0') {
        return Err(invalid("Text exceeds the size limit or contains a NUL."));
    }
    let text = match ending {
        Ending::Lf => text.to_owned(),
        Ending::CrLf => text.replace('\n', "\r\n"),
        Ending::Cr => text.replace('\n', "\r"),
    };
    let mut bytes = Vec::new();
    match encoding {
        Encoding::Utf8 => bytes.extend(text.bytes()),
        Encoding::Utf8Bom => { bytes.extend([0xef, 0xbb, 0xbf]); bytes.extend(text.bytes()); }
        Encoding::Utf16Le | Encoding::Utf16Be => {
            let le = encoding == Encoding::Utf16Le;
            bytes.extend(if le { [0xff, 0xfe] } else { [0xfe, 0xff] });
            for unit in text.encode_utf16() {
                bytes.extend(if le { unit.to_le_bytes() } else { unit.to_be_bytes() });
            }
        }
    }
    if bytes.len() > MAX_FILE { return Err(invalid("Encoded file exceeds the size limit.")); }
    Ok(bytes)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Write beside destination, flush and atomically rename. Re-check original bytes
/// immediately before replacement; no change is made on a detected conflict.
/// A concurrent writer in the final check/rename interval remains a documented risk.
pub fn save(path: &Path, contents: &[u8], expected: Option<&[u8]>) -> io::Result<()> {
    if contents.len() > MAX_FILE { return Err(invalid("Output exceeds the size limit.")); }
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(invalid("Refusing to replace a link or non-file destination."));
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err(invalid("Refusing to replace a Windows reparse point."));
            }
        }
    }
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(contents)?;
    temp.as_file().sync_all()?;
    match expected {
        Some(original) => {
            if read_file(path)? != original {
                return Err(io::Error::other("File changed on disk. Use Save As to save a separate copy."));
            }
            if fs::metadata(path)?.permissions().readonly() {
                return Err(io::Error::new(io::ErrorKind::PermissionDenied, "File is read-only."));
            }
            temp.as_file().set_permissions(fs::metadata(path)?.permissions())?;
            temp.persist(path).map_err(|e| e.error)?;
        }
        None => {
            temp.persist_noclobber(path).map_err(|e| e.error)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_round_trips() {
        for encoding in [Encoding::Utf8, Encoding::Utf8Bom, Encoding::Utf16Le, Encoding::Utf16Be] {
            for ending in [Ending::Lf, Ending::CrLf, Ending::Cr] {
                let payload = encode("Hello\n日本語 🦊\n", encoding, ending).unwrap();
                assert_eq!(decode(&payload).unwrap(), ("Hello\n日本語 🦊\n".into(), encoding, ending));
            }
        }
    }
    #[test]
    fn rejects_invalid_binary_and_mixed_endings() {
        for bytes in [&[0xff, 0xfe, 1][..], &[0, 1], b"a\r\nb\n", &[0xff, 0xff]] {
            assert!(decode(bytes).is_err());
        }
    }
    #[test]
    fn save_conflict_leaves_original() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("note.txt");
        save(&p, b"old", None).unwrap();
        assert!(save(&p, b"bad", None).is_err());
        assert!(save(&p, b"bad", Some(b"changed")).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"old");
        save(&p, b"new", Some(b"old")).unwrap();
        assert_eq!(fs::read(p).unwrap(), b"new");
    }
    #[test]
    fn read_limit_is_enforced() {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(&vec![0; MAX_FILE + 1]).unwrap();
        assert!(read_file(f.path()).is_err());
    }
}
