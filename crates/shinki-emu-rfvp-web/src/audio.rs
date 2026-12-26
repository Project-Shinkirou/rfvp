// SPDX-License-Identifier: MPL-2.0
use lewton::inside_ogg::OggStreamReader;
use rfvp::host_api::*;
use std::{io::Cursor, sync::Arc};
type Reader = OggStreamReader<Cursor<Arc<[u8]>>>;
struct Decoder {
    data: Arc<[u8]>,
    reader: Reader,
    packet: Vec<i16>,
    pos: usize,
}
struct Vorbis;
impl SoftAudioVorbis for Vorbis {
    type Decoder = Decoder;
    fn open(&mut self, bytes: &[u8]) -> RfvpResult<(Decoder, AudioStreamDesc)> {
        let data: Arc<[u8]> = bytes.into();
        let reader = Reader::new(Cursor::new(data.clone())).map_err(|_| RfvpError::InvalidData)?;
        let desc = AudioStreamDesc {
            sample_rate: reader.ident_hdr.audio_sample_rate,
            channels: reader.ident_hdr.audio_channels as u16,
            sample_format: AudioSampleFormat::I16,
        };
        Ok((
            Decoder {
                data,
                reader,
                packet: Vec::new(),
                pos: 0,
            },
            desc,
        ))
    }
    fn decode_interleaved_i16(&mut self, d: &mut Decoder, out: &mut [i16]) -> RfvpResult<usize> {
        let mut total = 0;
        while total < out.len() {
            if d.pos == d.packet.len() {
                let Some(packet) = d
                    .reader
                    .read_dec_packet_itl()
                    .map_err(|_| RfvpError::InvalidData)?
                else {
                    break;
                };
                d.packet = packet;
                d.pos = 0;
            }
            let n = (out.len() - total).min(d.packet.len() - d.pos);
            out[total..total + n].copy_from_slice(&d.packet[d.pos..d.pos + n]);
            total += n;
            d.pos += n;
        }
        Ok(total)
    }
    fn seek_start(&mut self, d: &mut Decoder) -> RfvpResult<()> {
        d.reader = Reader::new(Cursor::new(d.data.clone())).map_err(|_| RfvpError::InvalidData)?;
        d.pos = 0;
        d.packet.clear();
        Ok(())
    }
    fn close(&mut self, _: Decoder) {}
}
pub struct Audio {
    mixer: SoftAudioMixer<Vorbis>,
    samples: [i16; 512],
    pos: usize,
}
impl Audio {
    pub fn new() -> Self {
        Self {
            mixer: SoftAudioMixer::new(
                Vorbis,
                SoftAudioConfig {
                    mix_frames: 256,
                    ..Default::default()
                },
            ),
            samples: [0; 512],
            pos: 512,
        }
    }
    pub fn pull(&mut self, out: &mut [f32]) -> RfvpResult<()> {
        for s in out {
            if self.pos == self.samples.len() {
                self.mixer.mix_next(&mut self.samples)?;
                self.pos = 0
            }
            *s = self.samples[self.pos] as f32 / 32768.;
            self.pos += 1;
        }
        Ok(())
    }
}

// Delegate to the shared mixer as in platform/switch/host/src/audio.rs.
impl RfvpAudio for Audio {
    fn load_encoded(
        &mut self,
        id: AudioStreamId,
        kind: EncodedAudioKind,
        bytes: &[u8],
    ) -> RfvpResult<()> {
        self.mixer.load_encoded(id, kind, bytes)
    }

    fn create_stream(&mut self, id: AudioStreamId, desc: AudioStreamDesc) -> RfvpResult<()> {
        self.mixer.create_stream(id, desc)
    }

    fn submit_i16(&mut self, id: AudioStreamId, samples: &[i16]) -> RfvpResult<()> {
        self.mixer.submit_i16(id, samples)
    }

    fn submit_f32(&mut self, id: AudioStreamId, samples: &[f32]) -> RfvpResult<()> {
        self.mixer.submit_f32(id, samples)
    }

    fn play(&mut self, id: AudioStreamId, params: AudioParams, fade_in_ms: u32) -> RfvpResult<()> {
        self.mixer.play(id, params, fade_in_ms)
    }

    fn stop(&mut self, id: AudioStreamId, fade_ms: u32) -> RfvpResult<()> {
        self.mixer.stop(id, fade_ms)
    }

    fn pause(&mut self, id: AudioStreamId) -> RfvpResult<()> {
        self.mixer.pause(id)
    }

    fn resume(&mut self, id: AudioStreamId) -> RfvpResult<()> {
        self.mixer.resume(id)
    }

    fn set_params(&mut self, id: AudioStreamId, params: AudioParams) -> RfvpResult<()> {
        self.mixer.set_params(id, params)
    }

    fn set_master_volume(&mut self, volume: f32) -> RfvpResult<()> {
        self.mixer.set_master_volume(volume)
    }

    fn destroy_stream(&mut self, id: AudioStreamId) {
        self.mixer.destroy_stream(id);
    }

    /// Mixing happens when the runtime asks for audio (`render`), at the device's pace.
    fn tick(&mut self, _delta_us: u64) -> RfvpResult<()> {
        Ok(())
    }
}
