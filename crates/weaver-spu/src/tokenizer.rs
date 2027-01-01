//! An artifact's tokenizer file, read for the texts this crate counts itself.

/// Read `path`, **with its truncation and its padding taken off**. A
/// `tokenizer.json` may carry both, as a model's training run left them, and
/// the library then cuts or fills every text in silence, ahead of this crate's
/// own count: a text past the bound would be served in part and never refused.
pub(crate) fn whole(path: &std::path::Path) -> tokenizers::Result<tokenizers::Tokenizer> {
    let mut tokenizer = tokenizers::Tokenizer::from_file(path)?;
    tokenizer.with_truncation(None)?;
    tokenizer.with_padding(None);
    Ok(tokenizer)
}

#[cfg(test)]
mod tests;
