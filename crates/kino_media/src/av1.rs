use rav1e::prelude::*;

use crate::yuv::from_rgba;
use crate::{Encoder, Piece, Source};

/// AV1, calculated by the processor. The same pictures give the same bytes, however many cores
/// there are.
#[derive(Default)]
pub struct Av1 {
    film: Option<Film>,
    description: Vec<u8>,
}

struct Film {
    context: Context<u8>,
    size: (u32, u32),
    next: u64,
}

impl Encoder for Av1 {
    fn start(&mut self, width: u32, height: u32, rate: (u32, u32)) -> Result<(), String> {
        if width % 2 == 1 || height % 2 == 1 {
            return Err(format!("the size has to be even, not {width}x{height}"));
        }
        let (frames, seconds) = (u64::from(rate.0), u64::from(rate.1));
        // Every two seconds, so that a player can jump. More is not allowed.
        let two_seconds = (2 * frames).div_ceil(seconds.max(1));
        let key = two_seconds.min(i32::MAX as u64 / 3);
        let mut speed = SpeedSettings::from_preset(10);
        // Both of them would keep a dozen pictures in memory.
        speed.rdo_lookahead_frames = 1;
        speed.scene_detection_mode = SceneDetectionSpeed::None;
        // The rate also says how small the tiles have to be. At one that nobody can play they
        // would be too small.
        let time_base = match frames > 240 * seconds {
            true => Rational::new(1, 240),
            false => Rational::new(seconds, frames),
        };
        let large = u64::from(width) * u64::from(height) >= 1280 * 720;
        let config = EncoderConfig {
            width: width as usize,
            height: height as usize,
            time_base,
            bit_depth: 8,
            chroma_sampling: ChromaSampling::Cs420,
            pixel_range: PixelRange::Limited,
            // The same as `Color::SRGB`.
            color_description: Some(ColorDescription {
                color_primaries: ColorPrimaries::BT709,
                transfer_characteristics: TransferCharacteristics::SRGB,
                matrix_coefficients: MatrixCoefficients::BT709,
            }),
            low_latency: true,
            quantizer: 60,
            bitrate: 0,
            min_key_frame_interval: key,
            max_key_frame_interval: key,
            // Not by the number of cores: they change the bytes.
            tiles: if large { 4 } else { 1 },
            speed_settings: speed,
            ..EncoderConfig::default()
        };
        let context = Config::new().with_encoder_config(config).new_context();
        let context: Context<u8> = context.map_err(|e| e.to_string())?;
        self.description = context.container_sequence_header();
        self.film = Some(Film {
            context,
            size: (width, height),
            next: 0,
        });
        Ok(())
    }

    fn push(&mut self, picture: Source<'_>, number: u64) -> Result<Vec<Piece>, String> {
        let film = self.film.as_mut().ok_or("no film was started")?;
        let Source::Memory {
            width,
            height,
            rgba,
        } = picture;
        let bytes = u64::from(width) * u64::from(height) * 4;
        if (width, height) != film.size || rgba.len() as u64 != bytes {
            let (w, h) = film.size;
            return Err(format!("every picture of this film has to be {w}x{h}"));
        }
        if number != film.next {
            return Err(format!("picture {} comes next, not {number}", film.next));
        }
        film.next += 1;
        let width = width as usize;
        let yuv = from_rgba(width, rgba);
        let mut frame = film.context.new_frame();
        frame.planes[0].copy_from_raw_u8(&yuv.y, width, 1);
        frame.planes[1].copy_from_raw_u8(&yuv.cb, width / 2, 1);
        frame.planes[2].copy_from_raw_u8(&yuv.cr, width / 2, 1);
        film.context.send_frame(frame).map_err(|e| e.to_string())?;
        self.ready()
    }

    fn finish(&mut self) -> Result<Vec<Piece>, String> {
        let film = self.film.as_mut().ok_or("no film was started")?;
        film.context.flush();
        let pieces = self.ready()?;
        self.film = None;
        Ok(pieces)
    }

    fn description(&self) -> Vec<u8> {
        self.description.clone()
    }
}

impl Av1 {
    fn ready(&mut self) -> Result<Vec<Piece>, String> {
        let mut pieces = Vec::new();
        let Some(film) = &mut self.film else {
            return Ok(pieces);
        };
        loop {
            let packet = match film.context.receive_packet() {
                Ok(packet) => packet,
                Err(EncoderStatus::Encoded) => continue,
                Err(EncoderStatus::NeedMoreData | EncoderStatus::LimitReached) => break,
                Err(e) => return Err(e.to_string()),
            };
            // In a file the pieces are apart, so the mark between them is left out.
            let data = packet.data.strip_prefix(&[0x12, 0]).unwrap_or(&packet.data);
            if packet.input_frameno == 0 {
                self.description.extend(sequence_header(data));
            }
            pieces.push(Piece {
                number: packet.input_frameno,
                key: packet.frame_type == FrameType::KEY,
                data: data.to_vec(),
            });
        }
        Ok(pieces)
    }
}

/// The first unit of a film that begins with a key frame: a head, how long it is, and the rest.
fn sequence_header(data: &[u8]) -> &[u8] {
    match data {
        // It is always a few bytes long, so its length is one byte.
        [0x0a, length @ 0..=0x7f, ..] => data.get(..2 + usize::from(*length)).unwrap_or(&[]),
        _ => &[],
    }
}
