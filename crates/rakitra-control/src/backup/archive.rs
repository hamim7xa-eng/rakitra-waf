// SPDX-License-Identifier: AGPL-3.0-only
//! An encrypted file that holds other files.
//!
//! `RKWAFBK1`, the salt, the cost of the key and the start of the nonces, followed by parts that
//! are each encrypted with AES-256-GCM. The number of a part and whether it is the last one are in
//! its nonce, so parts cannot be left out, moved or cut off without it being noticed. What is
//! encrypted is gzip, of entries with a name, a length and the content.

use std::io::{self, Read, Write};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use openssl::pkcs5::scrypt;
use openssl::symm::{Cipher, decrypt_aead, encrypt_aead};

const MAGIC: &[u8; 8] = b"RKWAFBK1";
const SALT: usize = 16;
const PREFIX: usize = 7;
const HEADER: usize = MAGIC.len() + SALT + 1 + PREFIX;
const TAG: usize = 16;
const PART: usize = 64 * 1024;
/// Cost of deriving the key from the passphrase, as a power of two.
const COST: u8 = 15;

const DAMAGED: &str = "wrong passphrase, or the backup file is damaged";

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn key(passphrase: &str, salt: &[u8], cost: u8) -> io::Result<[u8; 32]> {
    // A file cannot ask for more memory than this program would use itself.
    if !(10..=17).contains(&cost) {
        return Err(invalid("unrecognized backup file"));
    }
    let mut key = [0; 32];
    scrypt(
        passphrase.as_bytes(),
        salt,
        1 << cost,
        8,
        1,
        256 * 1024 * 1024,
        &mut key,
    )
    .map_err(io::Error::other)?;
    Ok(key)
}

fn nonce(header: &[u8; HEADER], number: u32, last: bool) -> [u8; 12] {
    let mut nonce = [0; 12];
    nonce[..PREFIX].copy_from_slice(&header[HEADER - PREFIX..]);
    nonce[PREFIX..11].copy_from_slice(&number.to_be_bytes());
    nonce[11] = u8::from(last);
    nonce
}

struct Sealer<W: Write> {
    out: W,
    key: [u8; 32],
    header: [u8; HEADER],
    number: u32,
    waiting: Vec<u8>,
}

impl<W: Write> Sealer<W> {
    fn new(mut out: W, passphrase: &str) -> io::Result<Self> {
        let mut header = [0; HEADER];
        header[..MAGIC.len()].copy_from_slice(MAGIC);
        getrandom::fill(&mut header[MAGIC.len()..]).map_err(io::Error::other)?;
        header[MAGIC.len() + SALT] = COST;
        let key = key(passphrase, &header[MAGIC.len()..MAGIC.len() + SALT], COST)?;
        out.write_all(&header)?;
        Ok(Self {
            out,
            key,
            header,
            number: 0,
            waiting: Vec::new(),
        })
    }

    fn part(&mut self, length: usize, last: bool) -> io::Result<()> {
        let mut tag = [0; TAG];
        let encrypted = encrypt_aead(
            Cipher::aes_256_gcm(),
            &self.key,
            Some(&nonce(&self.header, self.number, last)),
            &self.header,
            &self.waiting[..length],
            &mut tag,
        )
        .map_err(io::Error::other)?;
        let length_field = u32::try_from(encrypted.len()).map_err(io::Error::other)?;
        self.out.write_all(&[u8::from(last)])?;
        self.out.write_all(&length_field.to_be_bytes())?;
        self.out.write_all(&encrypted)?;
        self.out.write_all(&tag)?;
        self.number = self
            .number
            .checked_add(1)
            .ok_or_else(|| io::Error::other("the backup is too large"))?;
        self.waiting.drain(..length);
        Ok(())
    }

    fn finish(mut self) -> io::Result<W> {
        self.part(self.waiting.len(), true)?;
        Ok(self.out)
    }
}

impl<W: Write> Write for Sealer<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.waiting.extend_from_slice(bytes);
        while self.waiting.len() > PART {
            self.part(PART, false)?;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Opener<R: Read> {
    input: R,
    key: [u8; 32],
    header: [u8; HEADER],
    number: u32,
    ready: Vec<u8>,
    used: usize,
    finished: bool,
}

impl<R: Read> Opener<R> {
    fn new(mut input: R, passphrase: &str) -> io::Result<Self> {
        let mut header = [0; HEADER];
        input
            .read_exact(&mut header)
            .map_err(|_| invalid("this is not a Rakitra WAF backup file"))?;
        if !header.starts_with(MAGIC) {
            return Err(invalid("this is not a Rakitra WAF backup file"));
        }
        let salt = &header[MAGIC.len()..MAGIC.len() + SALT];
        let key = key(passphrase, salt, header[MAGIC.len() + SALT])?;
        Ok(Self {
            input,
            key,
            header,
            number: 0,
            ready: Vec::new(),
            used: 0,
            finished: false,
        })
    }

    fn next_part(&mut self) -> io::Result<()> {
        let cut = |_| invalid("the backup file is truncated");
        let mut start = [0; 5];
        self.input.read_exact(&mut start).map_err(cut)?;
        let [last, a, b, c, d] = start;
        let length = u32::from_be_bytes([a, b, c, d]) as usize;
        if last > 1 || length > PART {
            return Err(invalid(DAMAGED));
        }
        let mut encrypted = vec![0; length];
        let mut tag = [0; TAG];
        self.input.read_exact(&mut encrypted).map_err(cut)?;
        self.input.read_exact(&mut tag).map_err(cut)?;
        self.ready = decrypt_aead(
            Cipher::aes_256_gcm(),
            &self.key,
            Some(&nonce(&self.header, self.number, last == 1)),
            &self.header,
            &encrypted,
            &tag,
        )
        .map_err(|_| invalid(DAMAGED))?;
        self.used = 0;
        self.number += 1;
        self.finished = last == 1;
        Ok(())
    }
}

impl<R: Read> Read for Opener<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.used == self.ready.len() {
            if self.finished {
                return Ok(0);
            }
            self.next_part()?;
        }
        let length = out.len().min(self.ready.len() - self.used);
        out[..length].copy_from_slice(&self.ready[self.used..self.used + length]);
        self.used += length;
        Ok(length)
    }
}

/// Writes entries into a new encrypted file.
pub struct Writer<W: Write>(GzEncoder<Sealer<W>>);

impl<W: Write> Writer<W> {
    pub fn new(out: W, passphrase: &str) -> io::Result<Self> {
        let sealer = Sealer::new(out, passphrase)?;
        Ok(Self(GzEncoder::new(sealer, Compression::fast())))
    }

    /// `content` has to give exactly `length` bytes.
    pub fn add(&mut self, name: &str, length: u64, content: impl Read) -> io::Result<()> {
        let name_length = u16::try_from(name.len()).map_err(io::Error::other)?;
        self.0.write_all(&name_length.to_be_bytes())?;
        self.0.write_all(name.as_bytes())?;
        self.0.write_all(&length.to_be_bytes())?;
        if io::copy(&mut content.take(length), &mut self.0)? != length {
            return Err(io::Error::other(format!(
                "{name} changed while it was being read"
            )));
        }
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<W> {
        self.0.write_all(&0u16.to_be_bytes())?;
        self.0.finish()?.finish()
    }
}

/// Reads the entries of an encrypted file.
pub struct Reader<R: Read>(GzDecoder<Opener<R>>);

impl<R: Read> Reader<R> {
    pub fn new(input: R, passphrase: &str) -> io::Result<Self> {
        Ok(Self(GzDecoder::new(Opener::new(input, passphrase)?)))
    }

    /// Passes the name and content of the next entry to `take`. `None` at the end.
    pub fn next<T>(
        &mut self,
        take: impl FnOnce(&str, &mut dyn Read) -> io::Result<T>,
    ) -> io::Result<Option<T>> {
        let mut length = [0; 2];
        self.0.read_exact(&mut length)?;
        let length = u16::from_be_bytes(length);
        if length == 0 {
            // Also notices when something was cut off after it.
            let mut rest = [0; 1];
            return match self.0.read(&mut rest)? {
                0 => Ok(None),
                _ => Err(invalid(DAMAGED)),
            };
        }
        let mut name = vec![0; usize::from(length)];
        self.0.read_exact(&mut name)?;
        let name = String::from_utf8(name).map_err(|_| invalid(DAMAGED))?;
        let mut length = [0; 8];
        self.0.read_exact(&mut length)?;
        let length = u64::from_be_bytes(length);
        let mut content = (&mut self.0).take(length);
        let taken = take(&name, &mut content)?;
        io::copy(&mut content, &mut io::sink())?;
        if content.limit() != 0 {
            return Err(invalid("the backup file is truncated"));
        }
        Ok(Some(taken))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(passphrase: &str, content: &[u8]) -> Vec<u8> {
        let mut writer = Writer::new(Vec::new(), passphrase).unwrap();
        writer.add("data", content.len() as u64, content).unwrap();
        writer.add("empty", 0, io::empty()).unwrap();
        writer.finish().unwrap()
    }

    fn read(file: &[u8], passphrase: &str) -> io::Result<Vec<(String, Vec<u8>)>> {
        let mut reader = Reader::new(file, passphrase)?;
        let mut found = Vec::new();
        while let Some(entry) = reader.next(|name, content| {
            let mut bytes = Vec::new();
            content.read_to_end(&mut bytes)?;
            Ok((name.to_owned(), bytes))
        })? {
            found.push(entry);
        }
        Ok(found)
    }

    #[test]
    fn gives_back_what_was_put_in_only_with_the_passphrase() {
        // Does not compress, so it takes several parts.
        let mut content = vec![0; 3 * PART + 7];
        getrandom::fill(&mut content).unwrap();
        let file = written("a long passphrase", &content);
        let found = read(&file, "a long passphrase").unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], ("data".into(), content));
        assert!(read(&file, "another passphrase").is_err());
        assert!(!file.windows(4).any(|part| part == b"data"));
    }

    #[test]
    fn notices_changes_and_missing_ends() {
        let mut content = vec![0; 2 * PART];
        getrandom::fill(&mut content).unwrap();
        let file = written("a long passphrase", &content);
        for at in [MAGIC.len() + 2, HEADER + 100, file.len() - 1] {
            let mut changed = file.clone();
            changed[at] ^= 1;
            assert!(read(&changed, "a long passphrase").is_err(), "{at}");
        }
        for length in [HEADER, HEADER + 5 + PART + TAG, file.len() - 1] {
            assert!(read(&file[..length], "a long passphrase").is_err());
        }
    }
}
