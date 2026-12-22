//! `yoibi.pak`: one optional file of extra assets that the game may find beside its own.
//!
//! The container is deliberately simple. A fixed header, a table of named entries and their
//! payloads, all of it except the header masked by a keystream so that the files inside are not
//! simply lying around to be browsed. The mask is not encryption and is not meant to be: the
//! reader below undoes it, and anybody may read this code.
//!
//! ```text
//! offset size  field
//!      0    8  magic "YOIBIPAK"
//!      8    2  version (1), little endian like every number here
//!     10    2  flags (0)
//!     12    4  number of entries
//!     16    4  salt, which seeds every keystream
//!     20    4  length of the table in bytes
//!     24    4  FNV-1a of the unmasked table
//!     28    …  table, masked with stream 0
//!      …    …  payloads, entry i masked with stream i + 1
//! ```
//!
//! A table entry is a name length (one byte), the name (lowercase ASCII letters, digits and
//! `._/-`), then the offset from the start of the payloads, the length and the FNV-1a of the
//! unmasked payload, four bytes each. The kind of an entry follows from its name, for instance
//! `sfx/cannon-01.ogg`, `bed/deck.ogg` or, later, `tex/sky.png`.
//!
//! Damage of any kind is refused with a reason, so that a game without a sound pak and a game
//! with a broken one behave alike.
use std::collections::HashSet;

pub const MAGIC: &[u8; 8] = b"YOIBIPAK";
pub const VERSION: u16 = 1;
const HEADER: usize = 28;
/// Far more than a game needs, far less than would hurt to reserve.
pub const MOST_ENTRIES: usize = 4096;
pub const LONGEST_NAME: usize = 200;
pub const HEAVIEST: usize = 256 << 20;

/// One named file inside a pak.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    offset: usize,
    len: usize,
    sum: u32,
    stream: u32,
}
impl Entry {
    /// Bytes of the unmasked file.
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// A parsed pak that borrows its bytes. Entries are unmasked one at a time with [`Pak::read`].
#[derive(Debug)]
pub struct Pak<'a> {
    payload: &'a [u8],
    salt: u32,
    entries: Vec<Entry>,
}

/// FNV-1a, 32 bits.
pub fn sum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5u32, |h, b| {
        (h ^ *b as u32).wrapping_mul(0x0100_0193)
    })
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// XORs `bytes` with keystream `stream` of `salt`, from its start. Applying it twice gives back
/// the original.
pub fn mask(bytes: &mut [u8], salt: u32, stream: u32) {
    let seed = mix(salt ^ 0x594f_4942 ^ stream.wrapping_mul(0x85eb_ca6b));
    for (n, chunk) in bytes.chunks_mut(4).enumerate() {
        let word = mix(seed.wrapping_add((n as u32).wrapping_mul(0x9e37_79b9))).to_le_bytes();
        for (b, k) in chunk.iter_mut().zip(word) {
            *b ^= k;
        }
    }
}

fn fit_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_NAME
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._/-".contains(&b))
        && !name.starts_with('/')
        && !name
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

impl<'a> Pak<'a> {
    /// Checks the header and the table. Payloads are checked when they are read.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, String> {
        const CUT: &str = "the pak is cut short";
        if bytes.len() > HEAVIEST {
            return Err(format!("{} bytes is too large for a pak", bytes.len()));
        }
        if bytes.get(..8) != Some(MAGIC.as_slice()) {
            return Err("not a YOIBI pak".into());
        }
        let head = bytes.get(..HEADER).ok_or(CUT)?;
        let version = u16::from_le_bytes([head[8], head[9]]);
        if version != VERSION {
            return Err(format!("pak version {version}, this game reads {VERSION}"));
        }
        let count = word(head, 12).ok_or(CUT)? as usize;
        let salt = word(head, 16).ok_or(CUT)?;
        let table_len = word(head, 20).ok_or(CUT)? as usize;
        let table_sum = word(head, 24).ok_or(CUT)?;
        if count > MOST_ENTRIES {
            return Err(format!("{count} entries, the limit is {MOST_ENTRIES}"));
        }
        if table_len > count * (1 + LONGEST_NAME + 12) {
            return Err("the pak table is larger than its entries".into());
        }
        let mut table = bytes.get(HEADER..HEADER + table_len).ok_or(CUT)?.to_vec();
        mask(&mut table, salt, 0);
        if sum(&table) != table_sum {
            return Err("the pak table is damaged".into());
        }
        let payload = &bytes[HEADER + table_len..];
        let (mut at, mut entries, mut names) = (0, Vec::with_capacity(count), HashSet::new());
        const BROKEN: &str = "the pak table is broken";
        for stream in 1..=count as u32 {
            let length = *table.get(at).ok_or(BROKEN)? as usize;
            let name = table.get(at + 1..at + 1 + length).ok_or(BROKEN)?;
            let name = std::str::from_utf8(name).map_err(|_| BROKEN)?;
            at += 1 + length;
            let offset = word(&table, at).ok_or(BROKEN)? as usize;
            let len = word(&table, at + 4).ok_or(BROKEN)? as usize;
            let entry_sum = word(&table, at + 8).ok_or(BROKEN)?;
            at += 12;
            if !fit_name(name) {
                return Err(format!("unfit entry name {name:?}"));
            }
            if !names.insert(name) {
                return Err(format!("{name} appears twice"));
            }
            if offset
                .checked_add(len)
                .is_none_or(|end| end > payload.len())
            {
                return Err(format!("{name} lies outside the pak"));
            }
            entries.push(Entry {
                name: name.to_owned(),
                offset,
                len,
                sum: entry_sum,
                stream,
            });
        }
        if at != table.len() {
            return Err(BROKEN.into());
        }
        Ok(Self {
            payload,
            salt,
            entries,
        })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn find(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// Unmasks one entry and checks it.
    pub fn read(&self, entry: &Entry) -> Result<Vec<u8>, String> {
        let mut bytes = self.payload[entry.offset..entry.offset + entry.len].to_vec();
        mask(&mut bytes, self.salt, entry.stream);
        if sum(&bytes) != entry.sum {
            return Err(format!("{} is damaged", entry.name));
        }
        Ok(bytes)
    }
}

/// Writes a pak. The game never needs this; it is here so that the format has one definition that
/// tests can hold the private builder to.
pub fn build(files: &[(&str, &[u8])], salt: u32) -> Result<Vec<u8>, String> {
    if files.len() > MOST_ENTRIES {
        return Err("too many entries".into());
    }
    let (mut table, mut payload) = (Vec::new(), Vec::new());
    let mut names = HashSet::new();
    for (stream, (name, bytes)) in (1u32..).zip(files) {
        if !fit_name(name) || !names.insert(*name) {
            return Err(format!("unfit or repeated name {name:?}"));
        }
        table.push(name.len() as u8);
        table.extend_from_slice(name.as_bytes());
        table.extend((payload.len() as u32).to_le_bytes());
        table.extend((bytes.len() as u32).to_le_bytes());
        table.extend(sum(bytes).to_le_bytes());
        let from = payload.len();
        payload.extend_from_slice(bytes);
        mask(&mut payload[from..], salt, stream);
    }
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend((files.len() as u32).to_le_bytes());
    out.extend(salt.to_le_bytes());
    out.extend((table.len() as u32).to_le_bytes());
    out.extend(sum(&table).to_le_bytes());
    mask(&mut table, salt, 0);
    out.extend(table);
    out.extend(payload);
    if out.len() > HEAVIEST {
        return Err("the pak would be too large".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let ogg = b"OggS\0 pretend vorbis".repeat(40);
        build(
            &[
                ("sfx/cannon-01.ogg", &ogg),
                ("bed/deck.ogg", b"waves"),
                ("tex/sky.png", &[0x89, b'P', b'N', b'G']),
                ("empty", b""),
            ],
            0x1234_5678,
        )
        .unwrap()
    }

    #[test]
    fn what_is_built_is_read_back() {
        let bytes = sample();
        let pak = Pak::parse(&bytes).unwrap();
        let names: Vec<&str> = pak.entries().iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            ["sfx/cannon-01.ogg", "bed/deck.ogg", "tex/sky.png", "empty"]
        );
        let deck = pak.find("bed/deck.ogg").unwrap();
        assert_eq!(pak.read(deck).unwrap(), b"waves");
        assert_eq!(pak.read(pak.find("empty").unwrap()).unwrap(), b"");
        let ogg = pak.read(pak.find("sfx/cannon-01.ogg").unwrap()).unwrap();
        assert!(ogg.starts_with(b"OggS"));
    }

    #[test]
    fn nothing_inside_can_be_read_without_unmasking() {
        let bytes = sample();
        let find = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
        assert!(!find(b"OggS") && !find(b"waves") && !find(b"cannon") && !find(b"PNG"));
    }

    #[test]
    fn damage_anywhere_is_refused() {
        let good = sample();
        for at in 0..good.len() {
            let mut bad = good.clone();
            bad[at] ^= 0x40;
            let pak = Pak::parse(&bad);
            let readable = pak.is_ok_and(|p| p.entries().iter().all(|e| p.read(e).is_ok()));
            // The two flag bytes are reserved and not checked.
            assert!(
                !readable || (10..12).contains(&at),
                "damage at {at} went unnoticed"
            );
        }
        for end in 0..good.len() {
            let pak = Pak::parse(&good[..end]);
            assert!(pak.is_err_and(|e| !e.is_empty()), "{end}");
        }
        assert!(Pak::parse(b"").is_err());
        assert!(
            Pak::parse(b"<!DOCTYPE html>")
                .unwrap_err()
                .contains("not a YOIBI pak")
        );
    }

    #[test]
    fn names_stay_inside_the_pak() {
        for name in ["../x", "/abs", "a//b", "Upper.ogg", "a/./b", "", "sp ace"] {
            assert!(build(&[(name, b"x")], 1).is_err(), "{name}");
        }
        assert!(build(&[("a", b"x"), ("a", b"y")], 1).is_err());
    }

    /// The private builder is written in JavaScript. This is what it wrote for two small files.
    #[test]
    fn the_builder_and_the_reader_agree() {
        let built = build(&[("bed/deck.ogg", b"waves"), ("sfx/x-01.ogg", b"boom")], 7).unwrap();
        let hex: String = built.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, KNOWN);
    }
    const KNOWN: &str = concat!(
        "594f49424950414b01000000020000000700000032000000f40e289a04c306df46c610b144db8c43",
        "f19bf2e1515c176f152af20ad529a0de8e68c3b2c560e60343fb84adcfd1e121d2722667c318ecb0",
        "9f0589462cd782"
    );
}
