//! Plays Opus files, which Symphonia can read but not decode.

use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rodio::source::SeekError;
use rodio::{ChannelCount, SampleRate, Source};
use ropus::OpusMSDecoder;
use symphonia::core::codecs::CODEC_TYPE_OPUS;
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::probe::Hint;

use crate::error::{DsotError, Result};

/// Opus always counts in this rate, whatever that of the original was.
const RATE: u32 = 48_000;
const FRAMES_PER_MS: u64 = RATE as u64 / 1000;
/// The longest packet: 120 ms.
const MAX_FRAMES: u16 = 5760;
/// The decoder needs 80 ms after a jump until its output is right.
const PRE_ROLL: u64 = 3840;

pub(super) struct OpusSource {
    format: Box<dyn FormatReader>,
    track: u32,
    decoder: OpusMSDecoder,
    head: Head,
    total: Option<u64>,
    /// Decoded samples, and the next one of them to play.
    buffer: Vec<i16>,
    next: usize,
    /// Everything before is decoded but not played.
    start: u64,
}

/// What the first packet of a file tells.
struct Head {
    channels: ChannelCount,
    /// Frames before the actual start.
    pre_skip: u64,
    gain: f32,
    streams: i32,
    coupled: i32,
    mapping: Vec<u8>,
}

impl Head {
    /// The layout is in section 5.1 of RFC 7845.
    fn parse(data: &[u8]) -> Option<Self> {
        let channels = *data.get(9)?;
        let gain = i16::from_le_bytes([*data.get(16)?, *data.get(17)?]);
        let (streams, coupled, mapping) = match *data.get(18)? {
            0 => (1, channels.checked_sub(1)?, (0..channels).collect()),
            _ => {
                let mapping = data.get(21..21 + usize::from(channels))?;
                (*data.get(19)?, *data.get(20)?, front_first(mapping))
            }
        };
        Some(Self {
            channels: ChannelCount::new(channels.into())?,
            pre_skip: u16::from_le_bytes([*data.get(10)?, *data.get(11)?]).into(),
            gain: 10_f32.powf(f32::from(gain) / 256.0 / 20.0),
            streams: streams.into(),
            coupled: coupled.into(),
            mapping,
        })
    }
}

/// Opus has the center between left and right, but everything else expects
/// those two first.
fn front_first(mapping: &[u8]) -> Vec<u8> {
    let mut mapping = mapping.to_vec();
    if matches!(mapping.len(), 3 | 5..) {
        mapping.swap(1, 2);
    }
    mapping
}

impl OpusSource {
    pub(super) fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(DsotError::io(path))?;
        Self::read(file).map_err(|problem| {
            DsotError::Playback(format!("cannot play this opus file: {problem}"))
        })
    }

    fn read(file: File) -> std::result::Result<Self, String> {
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let options = FormatOptions {
            enable_gapless: true, // cuts off what is too much at the end
            ..Default::default()
        };
        let probe = symphonia::default::get_probe();
        let probed = probe.format(&Hint::new(), stream, &options, &Default::default());
        let format = probed.map_err(|error| error.to_string())?.format;
        let mut tracks = format.tracks().iter();
        let track = tracks.find(|track| track.codec_params.codec == CODEC_TYPE_OPUS);
        let track = track.ok_or("it has no Opus audio")?;
        let head = track.codec_params.extra_data.as_deref();
        let head = head.and_then(Head::parse).ok_or("its header is damaged")?;
        let (streams, coupled) = (head.streams, head.coupled);
        let channels = i32::from(head.channels.get());
        let decoder = OpusMSDecoder::new(RATE as i32, channels, streams, coupled, &head.mapping);
        Ok(Self {
            track: track.id,
            total: track.codec_params.n_frames,
            decoder: decoder.map_err(|_| "its header is damaged")?,
            format,
            buffer: Vec::new(),
            next: 0,
            start: head.pre_skip,
            head,
        })
    }

    /// Decode until there is something to play. `None` at the end.
    fn fill(&mut self) -> Option<()> {
        let channels = usize::from(self.head.channels.get());
        loop {
            let packet = self.format.next_packet().ok()?;
            if packet.track_id() != self.track {
                continue;
            }
            self.buffer.resize(usize::from(MAX_FRAMES) * channels, 0);
            let length = i32::try_from(packet.data.len()).ok()?;
            let data = Some(&*packet.data);
            let max = i32::from(MAX_FRAMES);
            let decoded = self
                .decoder
                .decode(data, length, &mut self.buffer, max, false);
            let Some(frames) = decoded.ok().and_then(|frames| usize::try_from(frames).ok()) else {
                continue; // skip what is damaged
            };
            let end = frames.saturating_sub(packet.trim_end as usize);
            let skipped = usize::try_from(self.start.saturating_sub(packet.ts)).unwrap_or(end);
            self.buffer.truncate(end * channels);
            self.next = skipped * channels;
            if self.next < self.buffer.len() {
                return Some(());
            }
        }
    }

    fn jump(&mut self, position: Duration) -> std::result::Result<(), Error> {
        let millis = u64::try_from(position.as_millis()).unwrap_or(u64::MAX);
        let frames = millis.saturating_mul(FRAMES_PER_MS);
        let target = frames.saturating_add(self.head.pre_skip);
        let target = self.total.map_or(target, |total| target.min(total));
        let to = SeekTo::TimeStamp {
            ts: target.saturating_sub(PRE_ROLL),
            track_id: self.track,
        };
        self.format.seek(SeekMode::Accurate, to)?;
        self.decoder.reset();
        self.start = target;
        self.buffer.clear();
        self.next = 0;
        Ok(())
    }
}

impl Iterator for OpusSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.next >= self.buffer.len() {
            self.fill()?;
        }
        let sample = *self.buffer.get(self.next)?;
        self.next += 1;
        Some(f32::from(sample) / 32768.0 * self.head.gain)
    }
}

impl Source for OpusSource {
    fn current_span_len(&self) -> Option<usize> {
        None // neither channels nor rate ever change
    }

    fn channels(&self) -> ChannelCount {
        self.head.channels
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap_or(SampleRate::MIN)
    }

    fn total_duration(&self) -> Option<Duration> {
        let frames = self.total?.saturating_sub(self.head.pre_skip);
        Some(Duration::from_millis(frames / FRAMES_PER_MS))
    }

    fn try_seek(&mut self, position: Duration) -> std::result::Result<(), SeekError> {
        // Go on with the channel that is next, as the others already played.
        let channel = self.next % usize::from(self.head.channels.get());
        self.jump(position)
            .map_err(|error| SeekError::Other(Arc::new(error)))?;
        for _ in 0..channel {
            self.next();
        }
        Ok(())
    }
}
