//! The files that everybody who reads Opus is measured with are too large to be here.

use super::*;

/// `KINO_OPUS=<folder> cargo test --release -p kino_audio the_files_of_the_rules -- --ignored`
/// writes what is read out of each `testvector*.bit` of <https://opus-codec.org/testvectors/>
/// beside it, for the program that compares it.
#[test]
#[ignore = "needs the files of the rules"]
fn the_files_of_the_rules() {
    let folder = std::env::var("KINO_OPUS").unwrap();
    for i in 1..=12 {
        let file = std::fs::read(format!("{folder}/testvector{i:02}.bit")).unwrap();
        for channels in [2, 1] {
            let mut opus = Opus::new(Head {
                channels,
                skip: 0,
                louder: 0,
                sounds: 1,
                pairs: channels - 1,
                places: vec![0, 1],
            });
            let (mut rest, mut all) = (&file[..], Vec::new());
            while let Some((head, after)) = rest.split_first_chunk::<8>() {
                let len = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
                let (packet, after) = after.split_at(len);
                rest = after;
                let mut to = vec![0.0; count(packet) * channels];
                opus.next(packet, &mut to);
                all.extend(to.iter().flat_map(|x| {
                    let x = (x * 32768.0).round_ties_even().clamp(-32768.0, 32767.0);
                    (x as i16).to_le_bytes()
                }));
            }
            let name = if channels == 1 { "m" } else { "" };
            std::fs::write(format!("{folder}/ours{i:02}{name}.pcm"), all).unwrap();
        }
    }
}
