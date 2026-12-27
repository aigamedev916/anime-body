//! Reads the data file, which is just a sequence of named tables.
//!
//! It starts with `BODYGEN1`, then the CRC-32 (u32) of everything from byte 13 on, and the number of tables (u32). Then a 64-byte header per table (name 32 bytes, number kind u32, column count u32, row count u64, offset u64, 8 unused bytes).
//! All numbers are little-endian.

use crate::Error;
use std::collections::HashMap;

const MAGIC: &[u8; 8] = b"BODYGEN1";
const ENTRY: usize = 64;

/// Numbers that a table can hold
pub(crate) trait Number: Copy {
    const KIND: u32;
    const SIZE: usize;
    fn read(bytes: &[u8]) -> Self;
}

macro_rules! number {
    ($($t:ty, $kind:expr);*) => {$(
        impl Number for $t {
            const KIND: u32 = $kind;
            const SIZE: usize = std::mem::size_of::<$t>();
            fn read(bytes: &[u8]) -> Self {
                <$t>::from_le_bytes(bytes.try_into().expect("the caller provides the right length"))
            }
        }
    )*};
}
number!(u8, 0; u32, 1; f32, 2; f64, 3);

struct Entry {
    kind: u32,
    columns: usize,
    rows: usize,
    at: usize,
}

pub(crate) struct Table<'a> {
    bytes: &'a [u8],
    entries: HashMap<String, Entry>,
}

fn broken(what: impl std::fmt::Display) -> Error {
    Error::Data(what.to_string())
}

impl<'a> Table<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.len() < 16 || &bytes[..8] != MAGIC {
            return Err(broken("not body data (wrong magic number)"));
        }
        if crc32(&bytes[12..]) != u32::read(&bytes[8..12]) {
            return Err(broken("truncated or modified"));
        }
        let count = u32::read(&bytes[12..16]) as usize;
        let heads = count
            .checked_mul(ENTRY)
            .and_then(|n| bytes.get(16..16 + n))
            .ok_or_else(|| broken("the headers are truncated"))?;
        let mut entries = HashMap::new();
        for head in heads.chunks_exact(ENTRY) {
            let end = head[..32].iter().position(|&b| b == 0).unwrap_or(32);
            let name = std::str::from_utf8(&head[..end]).map_err(|_| broken("cannot read a table name"))?;
            let whole = |at: usize| {
                let v = u64::from_le_bytes(std::array::from_fn(|k| head[at + k]));
                usize::try_from(v).unwrap_or(usize::MAX)
            };
            let entry = Entry {
                kind: u32::read(&head[32..36]),
                columns: u32::read(&head[36..40]) as usize,
                rows: whole(40),
                at: whole(48),
            };
            entries.insert(name.to_owned(), entry);
        }
        Ok(Table { bytes, entries })
    }

    /// A table with `N` columns. A wrong kind, column count or length is an error
    pub fn rows<T: Number, const N: usize>(&self, name: &str) -> Result<Vec<[T; N]>, Error> {
        let e = self.entries.get(name).ok_or_else(|| broken(format!("{name} is missing")))?;
        if e.kind != T::KIND || e.columns != N {
            return Err(broken(format!("{name} has the wrong shape")));
        }
        let size = e.rows.checked_mul(N * T::SIZE).and_then(|n| n.checked_add(e.at));
        let bytes = size
            .and_then(|end| self.bytes.get(e.at..end))
            .ok_or_else(|| broken(format!("{name} is truncated")))?;
        Ok(bytes
            .chunks_exact(N * T::SIZE)
            .map(|row| std::array::from_fn(|i| T::read(&row[i * T::SIZE..(i + 1) * T::SIZE])))
            .collect())
    }

    /// A table with one column
    pub fn list<T: Number>(&self, name: &str) -> Result<Vec<T>, Error> {
        Ok(self.rows::<T, 1>(name)?.into_iter().map(|[v]| v).collect())
    }

    /// A list of names separated by newlines
    pub fn names(&self, name: &str) -> Result<Vec<String>, Error> {
        let text = String::from_utf8(self.list(name)?).map_err(|_| broken(format!("cannot read {name}")))?;
        if text.contains('\0') {
            return Err(broken(format!("cannot read {name}")));
        }
        Ok(text.split('\n').map(str::to_owned).collect())
    }
}

/// Whether all the numbers in `list` are less than `end`
pub(crate) fn below<const N: usize>(what: &str, list: &[[u32; N]], end: usize) -> Result<(), Error> {
    match list.iter().flatten().any(|&i| i as usize >= end) {
        true => Err(broken(format!("{what} index is out of range"))),
        false => Ok(()),
    }
}

/// Turns boundaries `starts` (first is 0, last is `end`, never decreasing) into ranges
pub(crate) fn ranges(what: &str, starts: &[u32], count: usize, end: usize) -> Result<Vec<std::ops::Range<usize>>, Error> {
    let ok = starts.len() == count + 1
        && starts[0] == 0
        && starts[count] as usize == end
        && starts.windows(2).all(|w| w[0] <= w[1]);
    if !ok {
        return Err(broken(format!("{what} boundaries do not match")));
    }
    Ok(starts.windows(2).map(|w| w[0] as usize..w[1] as usize).collect())
}

/// The same CRC-32 as zip and others. Advances 8 bytes at a time
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    let mut eights = bytes.chunks_exact(8);
    for b in &mut eights {
        let first = crc ^ u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let b = [first as u8, (first >> 8) as u8, (first >> 16) as u8, (first >> 24) as u8, b[4], b[5], b[6], b[7]];
        crc = (0..8).fold(0, |c, k| c ^ CRC[7 - k][b[k] as usize]);
    }
    for &b in eights.remainder() {
        crc = CRC[0][(crc as u8 ^ b) as usize] ^ (crc >> 8);
    }
    !crc
}

/// `CRC[k][b]` is the CRC of the byte `b` followed by `k` zeros
static CRC: [[u32; 256]; 8] = {
    let mut t = [[0; 256]; 8];
    let mut i = 0;
    while i < 8 * 256 {
        let (k, b) = (i / 256, i % 256);
        let mut c = if k == 0 { b as u32 } else { t[k - 1][b] };
        let mut bit = 0;
        while bit < 8 {
            c = if c & 1 == 1 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            bit += 1;
        }
        t[k][b] = c;
        i += 1;
    }
    t
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A data file holding only one table
    fn file(name: &str, columns: u32, rows: u64, body: &[u8]) -> Vec<u8> {
        let mut rest = [&1u32.to_le_bytes(), name.as_bytes(), &vec![0; 32 - name.len()]].concat();
        rest.extend([1u32.to_le_bytes(), columns.to_le_bytes()].concat());
        rest.extend([rows, 16 + 64, 0].map(u64::to_le_bytes).concat());
        rest.extend(body);
        [&MAGIC[..], &crc32(&rest).to_le_bytes(), &rest].concat()
    }

    #[test]
    fn crc32_is_the_one_of_zip() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn reads_what_is_written() {
        let bytes = file("t", 2, 2, &[1u32, 2, 3, 4].map(u32::to_le_bytes).concat());
        let table = Table::open(&bytes).unwrap();
        assert_eq!(table.rows::<u32, 2>("t").unwrap(), [[1, 2], [3, 4]]);
        assert!(table.rows::<u32, 1>("t").is_err() && table.rows::<f32, 2>("t").is_err() && table.rows::<u32, 2>("u").is_err());
    }

    #[test]
    fn broken_files_are_errors() {
        let good = file("t", 2, 2, &[1u32, 2, 3, 4].map(u32::to_le_bytes).concat());
        for end in 0..good.len() {
            assert!(Table::open(&good[..end]).is_err(), "{end}");
        }
        for at in 0..good.len() {
            let mut bad = good.clone();
            bad[at] ^= 1;
            assert!(Table::open(&bad).is_err(), "{at}");
        }
        // Even with a matching CRC, a header with more rows than the contents is an error
        for rows in [3, u64::MAX, u64::MAX / 8] {
            let bytes = file("t", 2, rows, &[0; 16]);
            assert!(Table::open(&bytes).unwrap().rows::<u32, 2>("t").is_err());
        }
    }
}
