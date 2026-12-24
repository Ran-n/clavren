// -----------------------------------------------------------------------------
//+ Authors: 	Ran# <ran.hash@proton.me>
//+ Created: 	2026/11/22 00:10:51.927181
//+ Revised: 	2026/11/22 00:10:51.927181
// -----------------------------------------------------------------------------

//! The two hashes of a release file, taken in one pass: BLAKE3 (the `.b3` file and the signed
//! statement) and BLAKE2b-512 (what minisign's prehashed signature covers).

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use blake2::{Blake2b512, Digest};

const CHUNK: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hashes {
    /// Lowercase hex.
    pub blake3: String,
    pub blake2b: [u8; 64],
}

pub fn of_reader(mut reader: impl Read) -> io::Result<Hashes> {
    let mut blake3 = blake3::Hasher::new();
    let mut blake2b = Blake2b512::new();
    let mut buffer = vec![0u8; CHUNK];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        blake3.update(&buffer[..read]);
        blake2b.update(&buffer[..read]);
    }
    let mut wide = [0u8; 64];
    wide.copy_from_slice(&blake2b.finalize());
    Ok(Hashes { blake3: blake3.finalize().to_hex().to_string(), blake2b: wide })
}

pub fn of_file(path: &Path) -> io::Result<Hashes> {
    of_reader(File::open(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference values of the empty input, so neither hash can change unnoticed.
    #[test]
    fn match_the_reference_vectors() {
        let hashes = of_reader(&b""[..]).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(hashes.blake3, "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262");
        assert_eq!(
            crate::hex::encode(&hashes.blake2b),
            "786a02f742015903c6c6fd852552d272912f4740e15847618a86e217f71f5419\
             d25e1031afee585313896444934eb04b903a685b1448b755d56f701afe9be2ce"
        );
    }

    #[test]
    fn chunks_dont_change_the_result() {
        let data = vec![7u8; CHUNK * 2 + 5];
        let whole = of_reader(&data[..]).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(whole.blake3, blake3::hash(&data).to_hex().to_string());
    }
}
