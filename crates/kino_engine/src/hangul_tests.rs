use super::*;

fn found(typed: &str, text: &str) -> Option<(Fits, Range<usize>)> {
    Sought::of(typed)?.find(&Plain::of(text))
}

/// The page finds commands in the same way, see `packages/editor/tests/hangul.test.ts`.
#[test]
fn what_is_typed_is_found_as_on_the_page() {
    let table = include_str!("../../../tests/values/hangul.txt");
    let lines = table.lines().filter(|line| !line.starts_with('#'));
    let mut count = 0;
    for line in lines {
        let [typed, text, at] = line.splitn(3, " |").collect::<Vec<_>>()[..] else {
            panic!("{line}");
        };
        let at = at.trim().split_once(' ');
        let at = at.map(|(from, to)| from.parse().unwrap()..to.parse().unwrap());
        assert_eq!(found(typed, text.trim()).map(|(_, at)| at), at, "{line}");
        count += 1;
    }
    assert!(count > 25);
}

/// The parts of each syllable for themselves, as a Mac writes the names of files.
fn taken_apart(text: &str) -> String {
    let part = |from: u32, at: u32| char::from_u32(from + at);
    let apart = |letter: char| match syllable(letter) {
        None => vec![Some(letter)],
        Some(at) => vec![
            part(0x1100, at / SAME_INITIAL),
            part(0x1161, at % SAME_INITIAL / SAME_VOWEL),
            part(0x11a7, at % SAME_VOWEL).filter(|_| at % SAME_VOWEL > 0),
        ],
    };
    text.chars().flat_map(apart).flatten().collect()
}

/// What a keyboard has written after each key of this word.
fn while_typed(word: &str) -> Vec<String> {
    let mut all = Vec::new();
    let mut before = String::new();
    for letter in word.chars() {
        let at = syllable(letter).unwrap();
        let below = at % SAME_VOWEL;
        let is = FINALS[below as usize];
        let pair = PAIRS.iter().find(|(pair, ..)| *pair == is);
        let first = pair.and_then(|(_, first, _)| FINALS.iter().position(|is| is == first));
        all.push(format!(
            "{before}{}",
            INITIALS[(at / SAME_INITIAL) as usize]
        ));
        for below in [Some(0), first.map(|at| at as u32), Some(below)]
            .into_iter()
            .flatten()
        {
            let is = char::from_u32(GA + at - at % SAME_VOWEL + below).unwrap();
            all.push(format!("{before}{is}"));
        }
        before.push(letter);
    }
    all
}

#[test]
fn two_hundred_words_are_found_however_they_are_typed() {
    let words: Vec<&str> = include_str!("../../../tests/values/words.txt")
        .split_whitespace()
        .collect();
    assert_eq!(words.len(), 200);
    let initials = |word: &str| -> String {
        let of = |letter| INITIALS[(syllable(letter).unwrap() / SAME_INITIAL) as usize];
        word.chars().map(of).collect()
    };
    for (n, word) in words.iter().enumerate() {
        let other = words[(n * 7 + 3) % words.len()];
        let longer = format!("{other} {word} {n}");
        let begins = other.chars().count() + 1;
        let long = word.chars().count();
        let there = |typed: &str| {
            for text in [*word, &longer, &taken_apart(word), &taken_apart(&longer)] {
                assert!(found(typed, text).is_some(), "{typed} in {text}");
                assert!(
                    found(&taken_apart(typed), text).is_some(),
                    "{typed} in {text}"
                );
            }
        };
        there(&initials(word));
        // A part of it from every letter on, and one consonant alone for the rest.
        for from in 0..long {
            let rest: String = word.chars().skip(from).collect();
            there(&rest);
            there(&initials(&rest));
            let first: String = word.chars().take(from).collect();
            there(&(first + &initials(&rest)));
        }
        for typed in while_typed(word) {
            let of: Vec<char> = typed.chars().collect();
            // One that is pulled over from the next syllable is looked for in the table above.
            there(&typed);
            assert!(!of.is_empty());
        }
        assert_eq!(found(word, word), Some((Fits::All, 0..long)), "{word}");
        if !other.contains(word) {
            let at = found(word, &longer);
            assert_eq!(at, Some((Fits::Word, begins..begins + long)), "{longer}");
        }
        // A syllable that nobody typed is not there.
        assert_eq!(found(&format!("{word}뷁"), &longer), None);
    }
}

#[test]
fn what_fits_better_comes_first() {
    let how = |typed, text| found(typed, text).map(|(how, _)| how);
    assert_eq!(how("자동차", "자동차"), Some(Fits::All));
    assert_eq!(how("자동", "자동차"), Some(Fits::First));
    assert_eq!(how("자동", "빨간 자동차"), Some(Fits::Word));
    assert_eq!(how("ㅈㄷㅊ", "자동차"), Some(Fits::Consonants));
    assert_eq!(how("동차", "자동차"), Some(Fits::Inside));
    assert_eq!(how("ㅈㄷㅊ", "빨간 자동차"), Some(Fits::Inside));
    // The word counts, and not the place before it where it is as well.
    assert_eq!(how("box", "xbox box"), Some(Fits::Word));
    assert!(Sought::of(" \n").is_none());
}
