//! Sound files piece by piece: Ogg Vorbis, MP3 and WAV. The length is known before the first sample is decoded, so a whole
//! track (up to 130 MB of samples) never has to lie in memory twice.
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// File types for own music, lower case.
pub const FORMATS: [&str; 3] = ["ogg", "mp3", "wav"];
/// Longer tracks are cut.
const MAX_SECONDS: u64 = 360;
/// Samples in one piece, a multiple of the possible channel counts.
pub const PIECE: usize = 16384;

type Input = BufReader<File>;
enum Source { Ogg(Box<lewton::inside_ogg::OggStreamReader<Input>>), Mp3(Box<nanomp3::Reader<Input, f32>>), Wav(Input, Coding) }
/// `left`: samples of all channels that are still to come. `spare`: decoded ones that did not fit into the last piece.
pub struct Reader { pub channels: u32, pub rate: u32, pub frames: u64, left: usize, spare: Vec<f32>, source: Source }

/// The extension of a file, lower case.
pub fn format(path: &Path) -> String { path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }

impl Reader {
    pub fn open(path: &Path) -> Result<Reader, String> {
        let mut file = BufReader::with_capacity(1 << 16, File::open(path).map_err(text)?);
        let (channels, rate, frames, source) = match format(path).as_str() {
            "wav" => { let w = wav(&mut file)?; (w.channels, w.rate, w.bytes / (w.coding.bytes() as u64 * w.channels.max(1) as u64), Source::Wav(file, w.coding)) }
            "mp3" => {
                let r = nanomp3::Reader::new(file).map_err(text)?;
                let (channels, rate) = (r.channels().map_or(0, |c| c.num() as u32), r.sample_rate());
                check(channels, rate)?;
                // Kept from the C# version, whose decoder broke below that.
                if rate < 32000 { return Err("MP3 below 32 kHz".into()); }
                (channels, rate, r.total_samples().unwrap_or(0), Source::Mp3(Box::new(r)))
            }
            _ => {
                let frames = ogg_frames(&mut file)?;
                let r = lewton::inside_ogg::OggStreamReader::new(file).map_err(text)?;
                (r.ident_hdr.audio_channels as u32, r.ident_hdr.audio_sample_rate, frames, Source::Ogg(Box::new(r)))
            }
        };
        check(channels, rate)?;
        let frames = frames.min(MAX_SECONDS * rate as u64);
        if frames < rate as u64 / 2 { return Err("too short".into()); }
        Ok(Reader { channels, rate, frames, left: frames as usize * channels as usize, spare: Vec::new(), source })
    }
    /// The next samples of all channels in turn, at most `PIECE`. Empty at the end.
    pub fn piece(&mut self) -> Result<Vec<f32>, String> {
        let want = self.left.min(PIECE);
        let mut out = std::mem::take(&mut self.spare);
        out.reserve(want.saturating_sub(out.len()));
        while out.len() < want {
            let at = out.len();
            match &mut self.source {
                Source::Ogg(r) => match r.read_dec_packet_generic::<lewton::samples::InterleavedSamples<f32>>().map_err(text)? {
                    Some(p) if p.channel_count as u32 == self.channels => out.extend(p.samples),
                    Some(_) => return Err("unsupported".into()),
                    None => break,
                },
                Source::Mp3(r) => {
                    out.resize(want, 0.0);
                    let n = r.read(&mut out[at..]).map_err(text)?;
                    out.truncate(at + n);
                    if n == 0 { break; }
                }
                Source::Wav(r, coding) => {
                    let mut raw = vec![0; (want - at) * coding.bytes()];
                    r.read_exact(&mut raw).map_err(text)?;
                    out.extend(raw.chunks_exact(coding.bytes()).map(|b| coding.sample(b)));
                }
            }
        }
        if out.len() > want { self.spare = out.split_off(want); }
        out.truncate(out.len() - out.len() % self.channels as usize);
        self.left -= out.len();
        if out.is_empty() { self.left = 0; }
        Ok(out)
    }
}
fn text(e: impl std::fmt::Display) -> String { e.to_string() }
fn check(channels: u32, rate: u32) -> Result<(), String> { if (1..=2).contains(&channels) && (8000..=48000).contains(&rate) { Ok(()) } else { Err("unsupported".into()) } }

/// The last page of an Ogg stream says how many samples there are per channel.
fn ogg_frames(file: &mut (impl Read + Seek)) -> Result<u64, String> {
    let size = file.seek(SeekFrom::End(0)).map_err(text)?;
    file.seek(SeekFrom::Start(size.saturating_sub(1 << 16))).map_err(text)?;
    let mut end = Vec::new();
    file.read_to_end(&mut end).map_err(text)?;
    file.seek(SeekFrom::Start(0)).map_err(text)?;
    last_position(&end).ok_or_else(|| "not an Ogg file".into())
}
fn last_position(data: &[u8]) -> Option<u64> {
    // u64::MAX: no packet ends on that page
    data.windows(14).rev().filter(|w| w.starts_with(b"OggS\0")).map(|w| u64::from_le_bytes(w[6..14].try_into().unwrap())).find(|p| *p != u64::MAX)
}

/// How a sample is written in a WAV file.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Coding { U8, I16, I24, I32, F32, F64 }
impl Coding {
    fn bytes(self) -> usize { match self { Coding::U8 => 1, Coding::I16 => 2, Coding::I24 => 3, Coding::I32 | Coding::F32 => 4, Coding::F64 => 8 } }
    fn sample(self, b: &[u8]) -> f32 {
        match self {
            Coding::U8 => (b[0] as f32 - 128.0) / 128.0,
            Coding::I16 => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
            Coding::I24 => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8388608.0,
            Coding::I32 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2147483648.0,
            Coding::F32 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            Coding::F64 => f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f32,
        }
    }
}
struct Wav { channels: u32, rate: u32, coding: Coding, bytes: u64 }
/// Reads up to the first sample.
fn wav(r: &mut (impl Read + Seek)) -> Result<Wav, String> {
    let size = r.seek(SeekFrom::End(0)).map_err(text)?;
    r.seek(SeekFrom::Start(0)).map_err(text)?;
    let mut head = [0; 12];
    if r.read_exact(&mut head).is_err() || &head[..4] != b"RIFF" || &head[8..] != b"WAVE" { return Err("not a wav".into()); }
    let (mut format, mut bits, mut channels, mut rate) = (0u16, 0u16, 0u32, 0u32);
    let mut at = 12;
    while at + 8 <= size {
        let mut chunk = [0; 8];
        r.read_exact(&mut chunk).map_err(text)?;
        let length = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
        at += 8;
        if &chunk[..4] == b"fmt " {
            let mut f = [0; 26];
            let n = length.min(26) as usize;
            r.read_exact(&mut f[..n]).map_err(text)?;
            let two = |i: usize| u16::from_le_bytes([f[i], f[i + 1]]);
            (format, channels, bits) = (two(0), two(2) as u32, two(14));
            rate = u32::from_le_bytes([f[4], f[5], f[6], f[7]]);
            // WAVE_FORMAT_EXTENSIBLE: the real format stands in the GUID behind it
            if format == 0xFFFE && length >= 26 { format = two(24); }
        } else if &chunk[..4] == b"data" {
            check(channels, rate)?;
            let coding = match (format, bits) {
                (1, 8) => Coding::U8, (1, 16) => Coding::I16, (1, 24) => Coding::I24, (1, 32) => Coding::I32, (3, 32) => Coding::F32, (3, 64) => Coding::F64,
                _ => return Err(format!("unsupported wav ({format}/{bits} bit)")),
            };
            return Ok(Wav { channels, rate, coding, bytes: length.min(size - at) });
        }
        // chunks are padded to an even length
        at += length + (length & 1);
        r.seek(SeekFrom::Start(at)).map_err(text)?;
    }
    Err("no audio data".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn file(format: u16, bits: u16, channels: u16, extra: &[u8], data: &[u8]) -> Vec<u8> {
        let mut f = Vec::new();
        f.extend(format.to_le_bytes());
        f.extend(channels.to_le_bytes());
        f.extend(8000u32.to_le_bytes());
        f.extend(0u32.to_le_bytes());
        f.extend(0u16.to_le_bytes());
        f.extend(bits.to_le_bytes());
        f.extend(extra);
        let mut o = b"RIFF\0\0\0\0WAVEodd \x03\0\0\0abc\0fmt ".to_vec();
        o.extend((f.len() as u32).to_le_bytes());
        o.extend(f);
        o.extend(b"data");
        o.extend((data.len() as u32).to_le_bytes());
        o.extend(data);
        o
    }
    fn open(f: Vec<u8>) -> Result<Wav, String> { wav(&mut Cursor::new(f)) }

    #[test]
    fn wav_header() {
        let mut c = Cursor::new(file(1, 16, 2, &[], &[1, 2, 3, 4]));
        let w = wav(&mut c).unwrap();
        assert_eq!((w.channels, w.rate, w.coding, w.bytes), (2, 8000, Coding::I16, 4));
        let mut rest = Vec::new();
        c.read_to_end(&mut rest).unwrap();
        assert_eq!(rest, [1, 2, 3, 4]);
        // extensible: size, valid bits, speakers, then the GUID that starts with the format
        let guid = [22, 0, 32, 0, 0, 0, 0, 0, 3, 0, 0, 0];
        assert_eq!(open(file(0xFFFE, 32, 1, &guid, &[0; 8])).unwrap().coding, Coding::F32);
        // the header promises more than there is
        let mut cut = file(1, 8, 1, &[], &[0; 100]);
        cut.truncate(cut.len() - 60);
        assert_eq!(open(cut).unwrap().bytes, 40);
        assert_eq!(open(b"RIFX00000000".to_vec()).err().unwrap(), "not a wav");
        assert_eq!(open(file(2, 4, 1, &[], &[])).err().unwrap(), "unsupported wav (2/4 bit)");
        assert_eq!(open(file(1, 16, 6, &[], &[])).err().unwrap(), "unsupported");
        assert_eq!(open(b"RIFF0000WAVE".to_vec()).err().unwrap(), "no audio data");
    }
    #[test]
    fn wav_samples() {
        assert_eq!(Coding::U8.sample(&[0]), -1.0);
        assert_eq!(Coding::I16.sample(&[0, 0x40]), 0.5);
        assert_eq!(Coding::I24.sample(&[0, 0, 0x80]), -1.0);
        assert_eq!(Coding::I24.sample(&[0, 0, 0x40]), 0.5);
        assert_eq!(Coding::I32.sample(&[0, 0, 0, 0xC0]), -0.5);
        assert_eq!(Coding::F64.sample(&0.25f64.to_le_bytes()), 0.25);
    }
    #[test]
    fn ogg_length() {
        let page = |position: u64| { let mut p = b"OggS\0\x04".to_vec(); p.extend(position.to_le_bytes()); p.extend([0; 13]); p };
        let data = [page(7), page(48000), page(u64::MAX), vec![1, 2]].concat();
        assert_eq!(last_position(&data), Some(48000));
        assert_eq!(last_position(b"nothing"), None);
    }
    /// Pieces of a real file from the mod come to the length that its header says.
    #[test]
    fn reads_everything() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ff_res/uts_vipdeath.ogg");
        let mut r = Reader::open(&path).unwrap();
        let mut all = Vec::new();
        loop { let p = r.piece().unwrap(); if p.is_empty() { break; } assert!(p.len() <= PIECE); all.extend(p); }
        assert_eq!(all.len() as u64, r.frames * r.channels as u64);
        assert_eq!(all, kit::sound::ogg(&std::fs::read(&path).unwrap()).unwrap().samples);
    }
}
