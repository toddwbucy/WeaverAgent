use super::*;
use crate::family::Rendered;

const FRAME: [&str; 2] = ["<|turn|>", "<|end|>"];

/// Markers that overlap, nest and share openings beside a family's own two.
const TANGLED: [&str; 8] = [
    "<|turn|>", "<|end|>", "<|en", "<a>", "x<a>y", "a><b", "<b>", "[/",
];

fn vocabulary(markers: &[&str]) -> MarkerTexts {
    MarkerTexts::new(markers.iter().map(|marker| marker.to_string()))
}

/// A small engine with llama.cpp's order: the longest marker is found in the
/// whole text before a shorter one, whichever stands first. Other text is one
/// token a character, but for a few pairs that are one token together, so a
/// cut in the wrong place shows.
fn engine(markers: &[&str], text: &str) -> Vec<TokenId> {
    const PAIRS: [&str; 7] = ["<|", "|>", "\n\n", " a", "<a", "en", "<<"];
    let longest = markers
        .iter()
        .enumerate()
        .filter_map(|(id, marker)| Some((marker.len(), id, text.find(marker)?)))
        .max_by_key(|(length, id, _)| (*length, *id));
    if let Some((length, id, at)) = longest {
        let mut tokens = engine(markers, &text[..at]);
        tokens.push(TokenId(5_000_000 + id as u32));
        tokens.extend(engine(markers, &text[at + length..]));
        return tokens;
    }
    let mut tokens = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let pair = PAIRS.iter().position(|pair| rest.starts_with(pair));
        let (id, width) = match pair {
            Some(pair) => (4_000_000 + pair, 2),
            None => (first as usize, first.len_utf8()),
        };
        tokens.push(TokenId(id as u32));
        rest = &rest[width..];
    }
    tokens
}

/// The tokens a run feeds for a render, and records.
fn served(markers: &[&str], rendered: &Rendered) -> Vec<TokenId> {
    let pieces = rendered.pieces(&vocabulary(markers));
    pieces.iter().flat_map(|p| engine(markers, p)).collect()
}

fn recovered(markers: &[&str], text: &str, recorded: &[TokenId]) -> Option<Vec<TokenId>> {
    recover(text, &vocabulary(markers), recorded, |_, piece| {
        Some(engine(markers, piece))
    })
}

/// **A record whose outside text spells a marker gives its recorded tokens
/// again**, per `weaver-spu-Spec` section 4.6: the marker plain, the same one
/// real beside it, touching text and repeated, and the model's own copies.
///
/// Perturbation: try no cut inside a spelling and every case fails.
#[test]
fn a_plain_marker_is_found_beside_the_same_marker_real() {
    let [turn, end] = FRAME;
    for body in [
        end.to_string(),
        format!("a{end}b {turn}\n\n{end}{end}"),
        format!("{turn}{end}").repeat(200),
    ] {
        let mut rendered = Rendered::own(format!("{turn}user\n"));
        rendered.push_outside(&body);
        rendered.push_own(&format!("{end}{turn}{body}{end}"));
        rendered.push_outside(&body);
        rendered.push_own(end);
        let recorded = served(&FRAME, &rendered);
        assert_ne!(recorded, engine(&FRAME, rendered.text()), "{body:?}");
        assert_eq!(
            recovered(&FRAME, rendered.text(), &recorded),
            Some(recorded),
            "{body:?}"
        );
    }
}

/// **Every mixture of the renderer's text and outside text is read back**,
/// over markers that overlap, nest and open alike, with spellings that open in
/// one kind of text and end in the other.
///
/// Perturbation: try only the cut after a spelling's first character, or never
/// pass a spelling over, and a mixture here is lost each time.
#[test]
fn every_mixture_of_own_and_outside_text_is_read_back() {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut roll = |sides: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 20) as usize % sides
    };
    let mut plain = 0;
    for _ in 0..20_000 {
        let mut rendered = Rendered::default();
        for _ in 0..1 + roll(5) {
            let mut text = String::new();
            for _ in 0..roll(6) {
                let marker = TANGLED[roll(TANGLED.len())];
                let inside = roll(marker.len());
                text.push_str(match roll(5) {
                    0 | 1 => marker,
                    2 => &marker[..inside],
                    3 => &marker[inside..],
                    _ => ["a", " ", "\n", "\n\n", "<", "|>", "\u{e9}"][roll(7)],
                });
            }
            if roll(2) == 0 {
                rendered.push_own(&text);
            } else {
                rendered.push_outside(&text);
            }
        }
        let recorded = served(&TANGLED, &rendered);
        plain += usize::from(recorded != engine(&TANGLED, rendered.text()));
        assert_eq!(
            recovered(&TANGLED, rendered.text(), &recorded).as_ref(),
            Some(&recorded),
            "{rendered:?}"
        );
    }
    assert!(plain > 10_000, "{plain} mixtures held a plain marker");
}

/// **Identifiers no reading gives are never answered**, one outside every
/// vocabulary, a list one short and an empty list among them, so what is
/// appended is never the record's word alone.
///
/// Perturbation: answer the recorded list where the walk ends, whatever the
/// pieces give, and drop the piece comparison, and this fails.
#[test]
fn identifiers_no_reading_gives_are_not_answered() {
    let mut rendered = Rendered::own("<|turn|>");
    rendered.push_outside("a<|end|>b");
    rendered.push_own("<|end|>");
    let text = rendered.text();
    let recorded = served(&FRAME, &rendered);
    assert_eq!(recovered(&FRAME, text, &recorded).as_ref(), Some(&recorded));
    for at in 0..recorded.len() {
        let mut foreign = recorded.clone();
        foreign[at] = TokenId(u32::MAX);
        assert_eq!(recovered(&FRAME, text, &foreign), None, "{at}");
        assert_eq!(recovered(&FRAME, text, &recorded[..at]), None, "{at}");
    }
    let mut longer = recorded.clone();
    longer.push(TokenId(97));
    assert_eq!(recovered(&FRAME, text, &longer), None);
    assert_eq!(recovered(&FRAME, "", &[]), Some(Vec::new()));
}

/// **The work is bounded, whatever the record holds.** A walk that never turns
/// back asks three times for a marker at most and hands the engine each byte
/// three times at most. A run of a marker that overlaps itself has more
/// readings than can be tried, and the walk stops at its allowance.
///
/// Perturbation: take either allowance away and the engine here counts past
/// it and fails.
#[test]
fn the_work_is_bounded() {
    let count = 3_000;
    let mut rendered = Rendered::own("<|turn|>");
    rendered.push_outside(&"<|end|> ".repeat(count));
    rendered.push_own("<|end|>");
    let recorded = served(&FRAME, &rendered);
    let measure = |markers: &[&str], text: &str, recorded: &[TokenId]| {
        let (mut calls, mut bytes) = (0, 0);
        // One call for each distinct marker is beside the allowance.
        let once: usize = markers.iter().map(|marker| marker.len()).sum();
        let most = CALLS_AT_LEAST + CALLS_PER_IDENTIFIER * recorded.len() + markers.len();
        let most_bytes = BYTES_AT_LEAST + BYTES_PER_BYTE * text.len() + once;
        let answer = recover(text, &vocabulary(markers), recorded, |_, piece| {
            calls += 1;
            bytes += piece.len();
            assert!(calls <= most, "{calls} calls");
            assert!(bytes <= most_bytes, "{bytes} bytes");
            Some(engine(markers, piece))
        });
        (answer, calls, bytes)
    };
    let (answer, calls, bytes) = measure(&FRAME, rendered.text(), &recorded);
    assert_eq!(answer.as_ref(), Some(&recorded));
    assert!(calls <= 3 * count + 10, "{calls}");
    assert!(bytes <= 3 * rendered.text().len(), "{bytes}");

    let mut foreign = recorded.clone();
    let last = foreign.len() - 1;
    foreign[last] = TokenId(u32::MAX);
    assert_eq!(measure(&FRAME, rendered.text(), &foreign).0, None);

    let run = "::".repeat(400);
    let mut foreign = vec![TokenId(58); 799];
    foreign.push(TokenId(u32::MAX));
    assert_eq!(measure(&["::"], &run, &foreign).0, None);
    let long = "::x".to_string() + &"y".repeat(40_000);
    let long = long.repeat(2);
    let foreign = vec![TokenId(58); 400_000];
    assert_eq!(measure(&["::", "yy"], &long, &foreign).0, None);
}

/// **Parting a text changes no token**, and no part but one that cannot be
/// parted holds more markers than asked for.
///
/// Perturbation: part at a marker another spelling overlaps, from before it or
/// from inside it, and the tokens differ.
#[test]
fn stretches_part_a_text_where_the_engine_does() {
    let text = "u<|turn|>a<|end|>\n\nx<a>yx<a><b> <|end|><|turn|>[/<<a><b>x<a>y<a>".repeat(3);
    let markers = vocabulary(&TANGLED);
    let whole = engine(&TANGLED, &text);
    for most in 1..12 {
        let parts = stretches(&text, &markers, most);
        assert!(parts.len() > 1);
        assert_eq!(parts.concat(), text);
        let tokens: Vec<TokenId> = parts
            .iter()
            .flat_map(|part| engine(&TANGLED, part))
            .collect();
        assert_eq!(tokens, whole, "{most}");
    }
    let plain = "<|end|>".repeat(50);
    let parts = stretches(&plain, &vocabulary(&FRAME), 8);
    assert_eq!(parts.len(), 7);
    assert_eq!(stretches("", &markers, 8), [""]);
}
