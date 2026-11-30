//! A song's cover: the picture embedded in it (an MP3's ID3v2 APIC frame, a FLAC's PICTURE
//! block), or failing that the one beside it in its folder (cover.jpg, folder.png, ...).

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The most of a file read looking for a tag: a cover larger than this is not one to show.
const TAG_MAX: usize = 16 << 20;

/// Names a folder's own cover goes by, without their extension.
const FOLDER_NAMES: [&str; 4] = ["cover", "folder", "front", "album"];

/// The bytes of the picture embedded in the song at `path`, a JPEG or a PNG.
pub fn embedded(path: &Path) -> Option<Vec<u8>> {
    let mut f = File::open(path).ok()?;
    let mut head = [0u8; 10];
    f.read_exact(&mut head).ok()?;
    if &head[..3] == b"ID3" {
        let size = synchsafe(&head[6..10]) as usize;
        if size == 0 || size > TAG_MAX {
            return None;
        }
        let mut tag = vec![0u8; size];
        f.read_exact(&mut tag).ok()?;
        return id3_picture(head[3], head[5], &tag);
    }
    if &head[..4] == b"fLaC" {
        let mut rest = Vec::new();
        f.take(TAG_MAX as u64).read_to_end(&mut rest).ok()?;
        let mut all = head[4..].to_vec();
        all.extend_from_slice(&rest);
        return flac_picture(&all);
    }
    None
}

/// The cover beside the songs in `folder`: cover.jpg, folder.png and the like, whatever case.
pub fn beside(folder: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(folder).ok()?;
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            let ext = p
                .extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            FOLDER_NAMES.contains(&stem.as_str()) && matches!(ext.as_str(), "jpg" | "jpeg" | "png")
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

fn synchsafe(b: &[u8]) -> u32 {
    b.iter().fold(0, |n, &x| (n << 7) | u32::from(x & 0x7f))
}

/// The front cover of an ID3v2 tag of `version` (2, 3 or 4), else its first picture.
fn id3_picture(version: u8, flags: u8, tag: &[u8]) -> Option<Vec<u8>> {
    // a whole tag unsynchronised (v2.2, v2.3) has a 0 after every 0xFF to take out
    let owned;
    let tag = if flags & 0x80 != 0 && version < 4 {
        owned = unsynchronise(tag);
        &owned[..]
    } else {
        tag
    };
    let mut at = 0;
    // an extended header, skipped
    if flags & 0x40 != 0 && version >= 3 && tag.len() >= 4 {
        let n = if version == 4 {
            synchsafe(&tag[..4]) as usize
        } else {
            u32::from_be_bytes([tag[0], tag[1], tag[2], tag[3]]) as usize + 4
        };
        at = n.min(tag.len());
    }
    let (id_len, head_len) = if version == 2 { (3, 6) } else { (4, 10) };
    let mut first = None;
    while at + head_len <= tag.len() {
        let id = &tag[at..at + id_len];
        if id[0] == 0 {
            break;
        }
        let size = match version {
            2 => u32::from_be_bytes([0, tag[at + 3], tag[at + 4], tag[at + 5]]) as usize,
            3 => u32::from_be_bytes([tag[at + 4], tag[at + 5], tag[at + 6], tag[at + 7]]) as usize,
            _ => synchsafe(&tag[at + 4..at + 8]) as usize,
        };
        let body_at = at + head_len;
        let Some(body) = tag.get(body_at..body_at + size) else {
            break;
        };
        let picture = match (version, id) {
            (2, b"PIC") => pic_body(body),
            (3 | 4, b"APIC") => apic_body(body),
            _ => None,
        };
        if let Some((kind, data)) = picture {
            if kind == 3 {
                return Some(data);
            }
            first.get_or_insert(data);
        }
        at = body_at + size;
    }
    first
}

fn unsynchronise(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    let mut last = 0u8;
    for &x in b {
        if !(last == 0xff && x == 0) {
            out.push(x);
        }
        last = x;
    }
    out
}

/// The length of a text in `encoding` up to its end, and that end's own length.
fn text_end(encoding: u8, b: &[u8]) -> Option<usize> {
    if encoding == 1 || encoding == 2 {
        let mut i = 0;
        while i + 1 < b.len() {
            if b[i] == 0 && b[i + 1] == 0 {
                return Some(i + 2);
            }
            i += 2;
        }
        None
    } else {
        b.iter().position(|&x| x == 0).map(|i| i + 1)
    }
}

/// An APIC frame's picture type and data: encoding, MIME type, type, description, data.
fn apic_body(b: &[u8]) -> Option<(u8, Vec<u8>)> {
    let encoding = *b.first()?;
    let mime_end = 1 + b.get(1..)?.iter().position(|&x| x == 0)? + 1;
    let kind = *b.get(mime_end)?;
    let desc = b.get(mime_end + 1..)?;
    let data = desc.get(text_end(encoding, desc)?..)?;
    picture(data).map(|d| (kind, d))
}

/// A v2.2 PIC frame's: encoding, a three letter format, type, description, data.
fn pic_body(b: &[u8]) -> Option<(u8, Vec<u8>)> {
    let encoding = *b.first()?;
    let kind = *b.get(4)?;
    let desc = b.get(5..)?;
    let data = desc.get(text_end(encoding, desc)?..)?;
    picture(data).map(|d| (kind, d))
}

/// `data` if it is a JPEG or a PNG.
fn picture(data: &[u8]) -> Option<Vec<u8>> {
    (data.starts_with(&[0xff, 0xd8]) || data.starts_with(b"\x89PNG")).then(|| data.to_vec())
}

/// The front cover among a FLAC's metadata blocks (after "fLaC"), else its first picture.
fn flac_picture(b: &[u8]) -> Option<Vec<u8>> {
    let mut at = 0;
    let mut first = None;
    while at + 4 <= b.len() {
        let last = b[at] & 0x80 != 0;
        let kind = b[at] & 0x7f;
        let len = u32::from_be_bytes([0, b[at + 1], b[at + 2], b[at + 3]]) as usize;
        let body = b.get(at + 4..at + 4 + len)?;
        if kind == 6 {
            let word = |o: usize| -> Option<usize> {
                Some(u32::from_be_bytes(body.get(o..o + 4)?.try_into().ok()?) as usize)
            };
            let pic_type = word(0)?;
            let mime = word(4)?;
            let desc = word(8 + mime)?;
            let data_len = word(8 + mime + 4 + desc + 16)?;
            let data_at = 8 + mime + 4 + desc + 20;
            if let Some(data) = body.get(data_at..data_at + data_len).and_then(picture) {
                if pic_type == 3 {
                    return Some(data);
                }
                first.get_or_insert(data);
            }
        }
        if last {
            break;
        }
        at += 4 + len;
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    const JPEG: &[u8] = &[0xff, 0xd8, 0xff, 0xe0, 1, 2, 3];

    fn apic(kind: u8, data: &[u8]) -> Vec<u8> {
        let mut body = vec![0u8];
        body.extend_from_slice(b"image/jpeg\0");
        body.push(kind);
        body.extend_from_slice(b"cover\0");
        body.extend_from_slice(data);
        let mut f = b"APIC".to_vec();
        f.extend_from_slice(&(body.len() as u32).to_be_bytes());
        f.extend_from_slice(&[0, 0]);
        f.extend_from_slice(&body);
        f
    }

    fn id3v23(frames: &[Vec<u8>]) -> Vec<u8> {
        let tag: Vec<u8> = frames.concat();
        let n = tag.len() as u32;
        let mut out = b"ID3\x03\x00\x00".to_vec();
        out.extend_from_slice(&[
            (n >> 21) as u8 & 0x7f,
            (n >> 14) as u8 & 0x7f,
            (n >> 7) as u8 & 0x7f,
            n as u8 & 0x7f,
        ]);
        out.extend_from_slice(&tag);
        out.extend_from_slice(&[0xff, 0xfb, 0x90, 0x00]);
        out
    }

    #[test]
    fn the_front_cover_is_taken_before_any_other_picture() {
        let d = tempfile::tempdir().unwrap();
        let song = d.path().join("1.mp3");
        let back = [0xff, 0xd8, 9, 9];
        std::fs::write(&song, id3v23(&[apic(4, &back), apic(3, JPEG)])).unwrap();
        assert_eq!(embedded(&song).as_deref(), Some(JPEG));
    }

    #[test]
    fn a_song_without_a_picture_has_none_and_the_folders_own_is_found() {
        let d = tempfile::tempdir().unwrap();
        let song = d.path().join("1.mp3");
        std::fs::write(&song, id3v23(&[])).unwrap();
        assert_eq!(embedded(&song), None);
        std::fs::write(d.path().join("Cover.JPG"), JPEG).unwrap();
        assert_eq!(beside(d.path()), Some(d.path().join("Cover.JPG")));
    }
}
