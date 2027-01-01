/// **A file's truncation and padding reach no text**: read back, a text longer
/// than the file's limit keeps every token and a shorter one gains none.
/// Perturbations: keep the truncation, or the padding, and a case fails.
#[test]
fn a_files_own_limit_cuts_no_text_and_fills_none() {
    use tokenizers::models::wordlevel::WordLevel;
    let vocab = [("[UNK]".to_string(), 0), ("a".to_string(), 1)];
    let model = WordLevel::builder()
        .vocab(vocab.into_iter().collect())
        .unk_token("[UNK]".into())
        .build()
        .expect("the vocabulary builds");
    let mut written = tokenizers::Tokenizer::new(model);
    written.with_pre_tokenizer(Some(tokenizers::pre_tokenizers::whitespace::Whitespace {}));
    written
        .with_truncation(Some(tokenizers::TruncationParams {
            max_length: 3,
            ..Default::default()
        }))
        .expect("the truncation is set");
    written.with_padding(Some(tokenizers::PaddingParams {
        strategy: tokenizers::PaddingStrategy::Fixed(3),
        ..Default::default()
    }));
    let path =
        std::env::temp_dir().join(format!("weaver-spu-tokenizer-{}.json", std::process::id()));
    written.save(&path, false).expect("the file writes");
    let plain = tokenizers::Tokenizer::from_file(&path);
    let whole = super::whole(&path);
    let _ = std::fs::remove_file(&path);
    let count = |tokenizer: &tokenizers::Tokenizer, text: &str| {
        tokenizer
            .encode(text, false)
            .expect("the text encodes")
            .get_ids()
            .len()
    };
    let plain = plain.expect("the file reads");
    assert_eq!(
        (count(&plain, "a a a a a"), count(&plain, "a")),
        (3, 3),
        "the file cuts and fills"
    );
    let whole = whole.expect("the file reads");
    assert_eq!((count(&whole, "a a a a a"), count(&whole, "a")), (5, 1));
}
