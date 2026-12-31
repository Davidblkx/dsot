//! Audio files, made without any file in the repository.

use ropus::{OPUS_APPLICATION_AUDIO, OpusEncoder};

/// Mono, 8000 Hz and 16 bits per sample, at half of the possible loudness.
pub fn wav(seconds: u32) -> Vec<u8> {
    let size = seconds * 16_000;
    let mut bytes = b"RIFF".to_vec();
    bytes.extend((36 + size).to_le_bytes());
    bytes.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    bytes.extend(8000_u32.to_le_bytes());
    bytes.extend(16_000_u32.to_le_bytes());
    bytes.extend(b"\x02\0\x10\0data");
    bytes.extend(size.to_le_bytes());
    for n in 0..size / 2 {
        let sample: i16 = if n / 8 % 2 == 0 { 16_384 } else { -16_384 };
        bytes.extend(sample.to_le_bytes());
    }
    bytes
}

/// A page of an Ogg file with one packet.
fn ogg_page(packet: &[u8], flags: u8, position: u64, number: u32) -> Vec<u8> {
    let mut page = b"OggS\0".to_vec();
    page.push(flags);
    page.extend(position.to_le_bytes());
    page.extend([1, 0, 0, 0]); // stream
    page.extend(number.to_le_bytes());
    page.extend([0; 4]); // checksum
    let full = packet.len() / 255;
    page.push(u8::try_from(full + 1).unwrap());
    page.extend(vec![255; full]);
    page.push(u8::try_from(packet.len() % 255).unwrap());
    page.extend(packet);
    let mut sum = 0_u32;
    for byte in &page {
        sum ^= u32::from(*byte) << 24;
        for _ in 0..8 {
            let carry = sum >> 31;
            sum = (sum << 1) ^ (carry * 0x04C1_1DB7);
        }
    }
    page[22..26].copy_from_slice(&sum.to_le_bytes());
    page
}

/// Two seconds of stereo: a tone, then silence. 312 frames come before.
pub fn opus() -> Vec<u8> {
    let mut encoder = OpusEncoder::new(48_000, 2, OPUS_APPLICATION_AUDIO).unwrap();
    let mut file = ogg_page(b"OpusHead\x01\x02\x38\x01\x80\xbb\0\0\0\0\0", 2, 0, 0);
    file.extend(ogg_page(b"OpusTags\0\0\0\0\0\0\0\0", 0, 0, 1));
    for n in 0..101_u32 {
        let samples = (0..1920_u32).map(|i| match (n * 960 + i / 2) / 24 % 2 {
            _ if n >= 50 => 0,
            0 => 8000_i16,
            _ => -8000,
        });
        let samples: Vec<i16> = samples.collect();
        let mut packet = vec![0; 4000];
        let size = encoder.encode(&samples, 960, &mut packet, 4000).unwrap();
        packet.truncate(usize::try_from(size).unwrap());
        let (flags, end) = if n == 100 {
            (4, 96_312)
        } else {
            (0, (n + 1) * 960)
        };
        file.extend(ogg_page(&packet, flags, end.into(), n + 2));
    }
    file
}
