// What another program finds in our films. The tests of more than one crate use this.

use std::path::Path;
use std::process::Command;

/// What `ffmpeg` or `ffprobe` says about a film. Without them the tests that need them are
/// skipped, unless `KINO_FFMPEG` is `required`.
pub fn ask(program: &str, film: &Path, args: &str) -> Option<Vec<u8>> {
    let mut command = Command::new(program);
    command.args(["-v", "error", "-i"]).arg(film);
    let out = match command.args(args.split_whitespace()).output() {
        Ok(out) => out,
        Err(e) => {
            let needed = std::env::var_os("KINO_FFMPEG").is_some_and(|is| is == "required");
            assert!(!needed, "{program}: {e}");
            eprintln!("skipped, there is no {program}");
            return None;
        }
    };
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && said.is_empty(), "{said}");
    Some(out.stdout)
}

/// Every picture of a film, with red, green and blue in one byte each.
pub fn pictures(film: &Path, [width, height]: [usize; 2]) -> Option<Vec<Vec<u8>>> {
    let args = "-vf scale=in_color_matrix=bt709:in_range=tv,format=rgb24 \
                -fps_mode passthrough -f rawvideo -";
    let all = ask("ffmpeg", film, args)?;
    let pictures = all.chunks(width * height * 3);
    Some(pictures.map(<[u8]>::to_vec).collect())
}
