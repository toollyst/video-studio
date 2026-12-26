//! The text of a shader without what only people read. All of it goes to whoever opens the page.

/// Reads a file with WGSL while the program is built, and leaves out its comments and the spaces
/// before its lines. Every line stays where it was, so a card that finds a mistake in one names
/// the line of the file.
#[macro_export]
macro_rules! wgsl {
    ($file:literal) => {{
        const TEXT: &str = include_str!($file);
        const BARE: [u8; $crate::bare::<0>(TEXT).1] = $crate::bare(TEXT).0;
        const { $crate::as_text(&BARE) }
    }};
}

/// The first `N` letters of what is left, and how many there are in all.
#[doc(hidden)]
#[must_use]
pub const fn bare<const N: usize>(text: &str) -> ([u8; N], usize) {
    let text = text.as_bytes();
    let (mut out, mut count, mut at) = ([0; N], 0, 0);
    let mut begins = true;
    while at < text.len() {
        let next = if at + 1 < text.len() { text[at + 1] } else { 0 };
        assert!(
            !(text[at] == b'/' && next == b'*'),
            "a comment in a shader begins with //"
        );
        if text[at] == b'/' && next == b'/' {
            while at < text.len() && text[at] != b'\n' {
                at += 1;
            }
            continue;
        }
        begins = text[at] == b'\n' || (begins && text[at] == b' ');
        if !begins || text[at] == b'\n' {
            if count < N {
                out[count] = text[at];
            }
            count += 1;
        }
        at += 1;
    }
    (out, count)
}

#[doc(hidden)]
#[must_use]
pub const fn as_text(bare: &[u8]) -> &str {
    let text = str::from_utf8(bare);
    assert!(text.is_ok(), "a shader is a text");
    match text {
        Ok(text) => text,
        Err(_) => "",
    }
}
