//! Speex, a codec for voices that Opus replaced.

use decoder::{Packets, Stream};
use oxideav_speex::{SpeexHeader, SpeexStreamDecoder};

pub struct Speex {
    decoder: SpeexStreamDecoder,
    is_stereo: bool,
}

decoder::play_packets!(Speex);

impl Packets for Speex {
    fn open(header: &[u8]) -> Result<(Self, Stream), String> {
        let header = SpeexHeader::parse(header).map_err(|e| e.to_string())?;
        let decoder = SpeexStreamDecoder::for_header(&header).map_err(|e| e.to_string())?;
        let is_stereo = header.nb_channels == 2;
        let packet = decoder.frame_samples() * header.frames_per_packet.clamp(1, 64) as usize;
        let stream = Stream {
            // Usually the rate of the decoder, but the file has the last word.
            rate: match header.rate {
                0 => decoder.output_rate_hz(),
                rate => rate,
            },
            channels: 1 + u32::from(is_stereo),
            headers: 1 + header.extra_headers.min(16),
            packet: packet as u32,
        };
        Ok((Self { decoder, is_stereo }, stream))
    }

    fn decode(&mut self, packet: &[u8], block: &mut Vec<f32>) {
        let samples = if self.is_stereo {
            self.decoder.decode_packet_stereo_i16(packet)
        } else {
            self.decoder.decode_packet_pcm_i16(packet)
        };
        let samples = samples.unwrap_or_default();
        block.extend(samples.iter().map(|&s| f32::from(s) / 32768.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of a sine wave at 440 Hz, in stereo.
    const SINE: &[u8] = include_bytes!("../../fixtures/sine.spx");

    /// The packets of an Ogg file: none goes on in another page here.
    fn packets(mut data: &[u8]) -> Vec<Vec<u8>> {
        let mut packets = vec![Vec::new()];
        while data.starts_with(b"OggS") {
            let count = usize::from(data[26]);
            let (lengths, mut body) = data[27..].split_at(count);
            for &length in lengths {
                let (segment, rest) = body.split_at(length.into());
                packets.last_mut().unwrap().extend_from_slice(segment);
                body = rest;
                if length < 255 {
                    packets.push(Vec::new());
                }
            }
            data = body;
        }
        packets.pop();
        packets
    }

    #[test]
    fn decodes_packets() {
        let packets = packets(SINE);
        let (mut speex, stream) = Speex::open(&packets[0]).unwrap();
        assert_eq!(stream.channels, 2);
        let mut samples = Vec::new();
        for packet in &packets[1 + stream.headers as usize..] {
            let before = samples.len();
            speex.decode(packet, &mut samples);
            assert_eq!(samples.len() - before, 2 * stream.packet as usize);
        }
        let peak = samples.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
        assert!((0.05..0.3).contains(&peak), "{peak}");
        let mut nothing = Vec::new();
        speex.decode(&[], &mut nothing);
        assert!(nothing.len() <= 2 * stream.packet as usize);
    }

    #[test]
    fn refuses_other_headers() {
        assert!(Speex::open(b"OpusHead").is_err());
        assert!(Speex::open(&packets(SINE)[0][..40]).is_err());
    }
}
