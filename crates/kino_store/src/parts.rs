//! Data in pieces. Each is a file in `assets/` that is called by the SHA-256 of what is in it, so
//! it never changes, and what is the same is there once.
//!
//! The first byte of the file says how it is written:
//!
//! ```text
//! 0 <bytes>          as they are
//! 1 <word> <bytes>   the first byte of every `word`, then the second of every one and so on.
//!                    What is left over stands at the end. All of it as a raw deflate stream
//! ```

use std::collections::BTreeMap;
use std::fmt;
use std::io::{Read, Write};
use std::ops::Range;
use std::sync::Arc;

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use kino_document::{Hash, Piece};
use sha2::{Digest, Sha256};

use crate::disk::{Disk, Result};
use crate::store::Store;

/// About as many bytes are in a piece. Whoever reads one does not have to know that.
const SIZE: usize = 256 << 10;
/// As many are kept in memory after they were read.
const KEPT: usize = 64 << 20;

/// Where to cut so many bytes into pieces, so that no `item` is torn apart. All pieces but the
/// last one have the same size: what is changed in place changes only the ones it is in.
///
/// # Errors
/// When there is a part of an item at the end.
pub fn cut(bytes: usize, item: u32) -> Result<impl Iterator<Item = Range<usize>>> {
    let item = (item as usize).max(1);
    if !bytes.is_multiple_of(item) {
        return Err(format!("{bytes} bytes are no whole number of {item}"));
    }
    let size = item * (SIZE / item).max(1);
    let all = (0..bytes).step_by(size);
    Ok(all.map(move |from| from..bytes.min(from + size)))
}

pub(crate) fn hash(file: &[u8]) -> Hash {
    Hash(Sha256::digest(file).into())
}

/// The file of a piece.
pub(crate) fn press(bytes: &[u8], word: u8) -> Vec<u8> {
    let (words, rest) = bytes.split_at(bytes.len() - bytes.len() % usize::from(word.max(1)));
    let mut gathered = Vec::with_capacity(bytes.len());
    for at in 0..usize::from(word) {
        gathered.extend(words.iter().skip(at).step_by(word.into()));
    }
    gathered.extend(rest);
    let mut file = DeflateEncoder::new(vec![1, word], Compression::new(1));
    let done = file.write_all(&gathered).and_then(|()| file.finish());
    match done {
        Ok(file) if file.len() <= bytes.len() => file,
        _ => [&[0], bytes].concat(),
    }
}

/// What comes out of the file, if that is `full` bytes. Never makes room for more than there is.
pub(crate) fn open(file: &[u8], full: u32) -> std::result::Result<Vec<u8>, Why> {
    let full = full as usize;
    let bytes = match *file {
        [0, ref bytes @ ..] if bytes.len() == full => bytes.to_vec(),
        [1, word, ref pressed @ ..] if word > 0 => {
            let mut gathered = Vec::new();
            let mut most = DeflateDecoder::new(pressed).take(full as u64 + 1);
            let read = most.read_to_end(&mut gathered);
            if read.ok() != Some(full) {
                return Err(Why::Changed);
            }
            let word = usize::from(word);
            let (words, rest) = gathered.split_at(full - full % word);
            let count = words.len() / word;
            let mut bytes = Vec::with_capacity(full);
            for at in 0..count {
                bytes.extend(words.iter().skip(at).step_by(count));
            }
            bytes.extend(rest);
            bytes
        }
        [] | [0 | 1, ..] => return Err(Why::Changed),
        _ => return Err(Why::Newer),
    };
    Ok(bytes)
}

/// What is in a piece, from what is at its place.
///
/// # Errors
/// When that is something else.
pub fn open_piece(file: Option<&[u8]>, piece: &Piece) -> std::result::Result<Vec<u8>, NoPart> {
    let open = |file: &[u8]| match hash(file) == piece.hash {
        // Nothing is wrong with the file then.
        true => open(file, piece.full).map_err(|why| match (why, file) {
            (Why::Changed, [0, bytes @ ..]) => Why::Length(Some(bytes.len())),
            (Why::Changed, _) => Why::Length(None),
            (why, _) => why,
        }),
        false => Err(Why::Changed),
    };
    let bytes = file.ok_or(Why::Missing).and_then(open);
    let hash = piece.hash;
    bytes.map_err(|why| NoPart { hash, why })
}

/// A piece that cannot be read. All others still can.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoPart {
    /// Which one.
    pub hash: Hash,
    /// Why.
    pub why: Why,
}

/// Why a piece cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// It has no file.
    Missing,
    /// Something else is in the file than there was.
    Changed,
    /// The file is as it was, but not as many bytes come out of it as the record says. So many
    /// do, where that is easy to know.
    Length(Option<usize>),
    /// A newer version wrote it in another way.
    Newer,
    /// The disk did not do it.
    Disk(String),
}

impl fmt::Display for NoPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.hash.path();
        match &self.why {
            Why::Missing => write!(f, "{path} is missing"),
            Why::Changed => write!(f, "what is in {path} is not what it was"),
            Why::Length(_) => write!(f, "{path} is whole, but its \"full\" is wrong"),
            Why::Newer => write!(f, "a newer version wrote {path}"),
            Why::Disk(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for NoPart {}

/// The pieces that were read last. They are only copies of what is on the disk.
#[derive(Debug, Default)]
pub struct Parts {
    /// Each with when somebody asked for it.
    all: BTreeMap<Hash, (u64, Arc<[u8]>)>,
    /// The other way round, the oldest first.
    turns: BTreeMap<u64, Hash>,
    asked: u64,
    bytes: usize,
}

impl Parts {
    /// What is in a piece. Whatever comes from the disk is compared with its name.
    ///
    /// # Errors
    /// When it is not there as it was written.
    pub fn get(
        &mut self,
        disk: &impl Disk,
        piece: &Piece,
    ) -> std::result::Result<Arc<[u8]>, NoPart> {
        let hash = piece.hash;
        self.asked += 1;
        let bytes = match self.all.remove(&hash) {
            Some((asked, bytes)) => {
                self.turns.remove(&asked);
                bytes
            }
            None => {
                let file = disk.read(&hash.path());
                let file = file.map_err(|why| {
                    let why = Why::Disk(why);
                    NoPart { hash, why }
                })?;
                let bytes: Arc<[u8]> = open_piece(file.as_deref(), piece)?.into();
                self.bytes += bytes.len();
                bytes
            }
        };
        self.all.insert(hash, (self.asked, bytes.clone()));
        self.turns.insert(self.asked, hash);
        while self.bytes > KEPT
            && let Some((_, oldest)) = self.turns.pop_first()
        {
            let gone = self.all.remove(&oldest);
            self.bytes -= gone.map_or(0, |(_, bytes)| bytes.len());
        }
        Ok(bytes)
    }
}

impl<D: Disk> Store<D> {
    /// Keeps pieces, each as a file. When this comes back, the disk has them, and only then a
    /// command may say that they are a part of something. `item` and `word` are those of the
    /// data. Whoever has very much brings it a few pieces at a time.
    ///
    /// # Errors
    /// When the disk does not take them, or nothing may be written there. The project is as safe
    /// as before, and goes on.
    pub fn put_parts(&mut self, item: u32, word: u8, parts: &[&[u8]]) -> Result<Vec<Piece>> {
        self.may_write()?;
        let mut paths = Vec::new();
        let mut pieces = Vec::new();
        for bytes in parts {
            let full = u32::try_from(bytes.len()).ok();
            let full = full.filter(|full| *full > 0 && full.is_multiple_of(item.max(1)));
            let full = full.ok_or_else(|| {
                let len = bytes.len();
                format!("{len} bytes are no piece of something that has {item} each")
            })?;
            let file = press(bytes, word.max(1));
            let hash = hash(&file);
            let path = hash.path();
            if self.disk().read(&path)?.as_ref() != Some(&file) {
                self.put(&path, &file)?;
            }
            pieces.push(Piece {
                hash,
                bytes: file.len() as u32,
                full,
                ..Piece::default()
            });
            paths.push(path);
        }
        // Also of those that were there: maybe the power went before the disk had their names.
        self.put_names(paths.iter())?;
        Ok(pieces)
    }
}
