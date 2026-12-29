//! Small valid audio files, generated so no binary fixtures are needed.

use std::path::Path;

use lofty::config::WriteOptions;
use lofty::file::{FileType, TaggedFileExt};
use lofty::tag::{ItemKey, Tag, TagExt, TagType};

/// One tenth of a second of a 16-bit mono tone. The seed makes it unique.
pub fn wav(seed: u16) -> Vec<u8> {
    let samples: Vec<u8> = (0..800_u16)
        .flat_map(|n| n.wrapping_mul(seed.wrapping_add(7)).to_le_bytes())
        .collect();
    let mut bytes = Vec::new();
    let u32_le = |out: &mut Vec<u8>, n: usize| {
        out.extend(u32::try_from(n).unwrap().to_le_bytes());
    };
    bytes.extend(b"RIFF");
    u32_le(&mut bytes, 36 + samples.len());
    bytes.extend(b"WAVEfmt ");
    u32_le(&mut bytes, 16);
    bytes.extend([1, 0, 1, 0]); // PCM, mono
    u32_le(&mut bytes, 8000);
    u32_le(&mut bytes, 16000);
    bytes.extend([2, 0, 16, 0]); // block size, bits per sample
    bytes.extend(b"data");
    u32_le(&mut bytes, samples.len());
    bytes.extend(samples);
    bytes
}

/// Silent MPEG-1 layer III frames at 128 kbps and 44.1 kHz.
pub fn mp3(frames: usize) -> Vec<u8> {
    let mut frame = vec![0; 417];
    frame[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
    frame.repeat(frames)
}

/// A FLAC header declaring one second of 44.1 kHz stereo audio.
pub fn flac(seed: u8) -> Vec<u8> {
    let mut bytes = b"fLaC".to_vec();
    bytes.extend([0x80, 0, 0, 34]); // last block, STREAMINFO
    bytes.extend([0x10, 0, 0x10, 0, 0, 0, 0, 0, 0, 0]); // block and frame sizes
    let packed: u64 = (44_100 << 44) | (1 << 41) | (15 << 36) | 44_100;
    bytes.extend(packed.to_be_bytes());
    bytes.extend([seed; 16]); // MD5 of the samples
    bytes
}

/// Write `content` to `path` and add tags.
pub fn write(path: &Path, content: &[u8], tags: &[(ItemKey, &str)]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
    if tags.is_empty() {
        return;
    }
    let kind = lofty::read_from_path(path).unwrap().file_type();
    let mut tag = Tag::new(match kind {
        FileType::Flac => TagType::VorbisComments,
        _ => TagType::Id3v2,
    });
    for (key, value) in tags {
        assert!(tag.insert_text(*key, value.to_string()), "{key:?}");
    }
    tag.save_to_path(path, WriteOptions::default()).unwrap();
}

/// A tagged track of the album "Trust" by Low.
pub fn write_track(path: &Path, seed: u16, number: &str, title: &str) {
    let tags = [
        (ItemKey::TrackTitle, title),
        (ItemKey::TrackArtist, "Low"),
        (ItemKey::AlbumTitle, "Trust"),
        (ItemKey::TrackNumber, number),
    ];
    write(path, &wav(seed), &tags);
}
