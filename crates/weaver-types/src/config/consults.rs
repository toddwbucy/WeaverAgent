//! The judgments of `spu-instruction.consults`, per `weaver-types-Spec`
//! section 2, on the operator's approval of 2026-12-30: the further models a
//! declaration names beside the decoder. Both parsers call them, so the
//! declaration parse and the serving grammar cannot differ.

use super::{
    BASE_MEMBERS, BindingKind, CONSULTS_BOUND, ConfigError, ConfigErrorKind, ConsultInstruction,
    FieldName, SpuInstruction, base_member_shaped, check_tunable_values, sampling_from,
};

const TABLE: &str = "spu-instruction.consults";

fn refused(field: String, kind: ConfigErrorKind) -> ConfigError {
    ConfigError {
        field: Some(FieldName(field)),
        kind,
    }
}

fn bad(field: String) -> ConfigError {
    refused(field, ConfigErrorKind::BadValue)
}

/// 1 to 32 of `a-z`, `0-9` and `-`, beginning with a letter. So a name is a
/// bare TOML key and is safe in a refusal's field.
fn name_admitted(name: &str) -> bool {
    name.len() <= 32
        && name.starts_with(|first: char| first.is_ascii_lowercase())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// What is judged on the source: the names, their count, and each binding's
/// `sha256` and `file-type`, both required. **The names are judged first**,
/// since every later refusal carries one in its field, and a bad name is the
/// operator's own text, which no refusal echoes.
pub(super) fn check_source(spu: &toml::Table) -> Result<(), ConfigError> {
    let Some(consults) = spu.get("consults").and_then(toml::Value::as_table) else {
        return Ok(());
    };
    if consults.len() > CONSULTS_BOUND || !consults.keys().all(|name| name_admitted(name)) {
        return Err(bad(TABLE.to_string()));
    }
    for (name, consult) in consults {
        let Some(binding) = consult
            .as_table()
            .and_then(|consult| consult.get("model-binding"))
            .and_then(toml::Value::as_table)
        else {
            continue;
        };
        for member in BASE_MEMBERS {
            let path = format!("{TABLE}.{name}.model-binding.{member}");
            match binding.get(member) {
                None => return Err(refused(path, ConfigErrorKind::MissingField)),
                Some(value) if !base_member_shaped(member, value) => return Err(bad(path)),
                Some(_) => {}
            }
        }
    }
    Ok(())
}

/// What is judged on the parsed section, the names already admitted.
pub(super) fn check(
    spu: &SpuInstruction,
    binding_kind: Option<&BindingKind>,
) -> Result<(), ConfigError> {
    if spu.consults.is_empty() {
        return Ok(());
    }
    if matches!(binding_kind, Some(BindingKind::Diagnostic)) {
        return Err(bad(TABLE.to_string()));
    }
    for (name, consult) in &spu.consults {
        check_one(&format!("{TABLE}.{name}"), consult)?;
    }
    check_shared_cards(spu)
}

fn check_one(prefix: &str, consult: &ConsultInstruction) -> Result<(), ConfigError> {
    let binding = &consult.model_binding;
    let member = |member: &str| format!("{prefix}.model-binding.{member}");
    if binding.devices.is_empty() {
        return Err(bad(member("devices")));
    }
    if binding.adapter.is_some() {
        return Err(bad(member("adapter")));
    }
    let path = &binding.artifact.0;
    if path.is_empty() || path.chars().any(char::is_control) {
        return Err(bad(member("artifact")));
    }
    check_tunable_values(&consult.tunable_values).map_err(|mut refusal| {
        refusal.field = refusal
            .field
            .map(|field| FieldName(format!("{prefix}.{}", field.0)));
        refusal
    })?;
    // The sampling values are held to the decoder's rule, and at the parse,
    // since no loop reads a consult's yet.
    sampling_from(&consult.tunable_values).map_err(|field| bad(format!("{prefix}.{}", field.0)))?;
    Ok(())
}

/// **A card is shared only after a GGUF with no adapter.** A decoder with an
/// adapter, or not a GGUF by its name, takes more of the card after its load,
/// so the room judged for the second model at its admission would be wrong.
/// The consults load after the decoder in the order of their names, and the
/// same holds of one that loads before another on a card.
fn check_shared_cards(spu: &SpuInstruction) -> Result<(), ConfigError> {
    let decoder = &spu.decoder.model_binding;
    let settled = |artifact: &str| artifact.ends_with(".gguf");
    let mut earlier: Vec<&ConsultInstruction> = Vec::new();
    for (name, consult) in &spu.consults {
        let devices = &consult.model_binding.devices;
        let shares = |other: &[super::DeviceOrdinal]| other.iter().any(|d| devices.contains(d));
        let after_decoder = shares(&decoder.devices)
            && (decoder.adapter.is_some() || !settled(&decoder.artifact.0));
        let after_consult = earlier.iter().any(|first| {
            shares(&first.model_binding.devices) && !settled(&first.model_binding.artifact.0)
        });
        if after_decoder || after_consult {
            return Err(bad(format!("{TABLE}.{name}.model-binding.devices")));
        }
        earlier.push(consult);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
