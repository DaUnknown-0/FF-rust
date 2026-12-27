//! Ogg Vorbis to samples.
pub struct Pcm { pub samples: Vec<f32>, pub channels: u8, pub rate: u32 }
pub fn ogg(data: &[u8]) -> Result<Pcm, String> {
    let mut r = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(data)).map_err(|e| e.to_string())?;
    let (channels, rate) = (r.ident_hdr.audio_channels, r.ident_hdr.audio_sample_rate);
    let mut samples = Vec::new();
    while let Some(p) = r.read_dec_packet_generic::<lewton::samples::InterleavedSamples<f32>>().map_err(|e| e.to_string())? { samples.extend(p.samples); }
    // The last page says where the sound really ends.
    if let Some(end) = r.get_last_absgp() { samples.truncate((end as usize).saturating_mul(channels as usize)); }
    Ok(Pcm { samples, channels, rate })
}
