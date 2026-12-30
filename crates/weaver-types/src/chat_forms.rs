//! **The chat forms this agent was tested with**, per `weaver-types-Spec`
//! section 4.6 and the template identity amendment TID-2.
//!
//! A model file names its kind and carries its chat form, the program that
//! writes a conversation as the model learned to read it. Files of one kind
//! carry different forms, and a model spoken to in another form answers badly
//! with nothing to say why. So the form decides, by the SHA-256 of its text as
//! the file carries it: a form that is not listed here, or that is listed as
//! differing, is refused by name.
//!
//! The SPU reads this list at the load and admin at `check-model`. Neither
//! links the other, so the one list stands on the floor.

/// How far a form was tested against what the SPU writes for its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tested {
    /// The SPU writes the form's own characters, and a model of this form has
    /// answered on a card.
    OnACard,
    /// The SPU writes the form's own characters. No model of it has run.
    Compared,
    /// The SPU writes other characters than the form does.
    Differs,
}

impl Tested {
    /// **Whether a model of this form is served.** The one place that says so.
    pub const fn serves(self) -> bool {
        match self {
            Tested::OnACard | Tested::Compared => true,
            Tested::Differs => false,
        }
    }
}

/// One form of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatForm {
    /// The kind, as the SPU's registry spells it.
    pub kind: &'static str,
    /// Which of the kind's registry rows writes it, empty where it has one.
    pub row: &'static str,
    /// The lowercase hexadecimal SHA-256 of the form's text.
    pub sha256: &'static str,
    pub tested: Tested,
    /// The model the text was read from.
    pub source: &'static str,
}

const fn form(
    kind: &'static str,
    row: &'static str,
    sha256: &'static str,
    tested: Tested,
    source: &'static str,
) -> ChatForm {
    ChatForm {
        kind,
        row,
        sha256,
        tested,
        source,
    }
}

use Tested::{Compared, Differs, OnACard};

/// **The list. A new form is one line**, with a rendering of it in the SPU's
/// `tests/fixtures/chat_forms/` where it is served. The kind `llama` has a
/// third row, Llama 3's, and no form of it was tested.
#[rustfmt::skip]
pub const CHAT_FORMS: &[ChatForm] = &[
    form("granite", "", "f0ba43f79b3cabca5e5a7584c77aec92f49feae45cdf7779c87d9fc54cd90258", OnACard, "ibm-granite/granite-4.2-30b-GGUF at b9528693, and the unquantized model"),
    form("granite", "", "fed2756d2d24e127b951dcf139d0b03ab7db8ef23a456128ebc9c2db4901d476", Differs, "ibm-granite/granite-4.1-8b-GGUF at 865b82c2"),
    form("granite", "", "9524df67b77a7b25a2dfee898f75b316a157eb9d855b51e32aeac79d7c8a83ce", Differs, "ibm-granite/granite-4.0-micro-GGUF at 55cded3d"),
    form("granite", "", "8a58e18acd9ca00a43a285fe6ba3760efbda06b5ab7fb57875bfacd72957ed5e", Differs, "ibm-granite/granite-3.3-2b-instruct-GGUF at 7cdf86cc"),
    form("qwen2", "", "d5495a1e5db0611132a97e46a65dbb64a642a499421228b9c8b93229097fa9a4", OnACard, "Qwen/Qwen2.5-1.5B-Instruct-GGUF at 91cad511, one form for every size of 2.5"),
    form("qwen2", "", "cd8e9439f0570856fd70470bf8889ebd8b5d1107207f67a5efb46e342330527f", OnACard, "Qwen/Qwen2.5-7B-Instruct, the unquantized models of 2.5"),
    form("qwen3", "", "5da44855ab7e0641774d5ed0ff0b4f89671d01df7d316e54d06557a962211cb4", OnACard, "a Qwen3-8B in bf16"),
    form("qwen3", "", "57f1fd00f0013a2be96aa79b857391f27e23df5b5f847072b524c897e24d0361", Compared, "Qwen/Qwen3-0.6B-GGUF at 23749fef, one form for every size of 3"),
    form("qwen3", "", "a55ee1b1660128b7098723e0abcd92caa0788061051c62d51cbe87d9cf1974d8", Compared, "Qwen/Qwen3-8B, the unquantized models of 3"),
    form("qwen3", "", "87a2728cb8dc9fe424d624542f6060ec05a1d285ebbec578bb078900e33396b5", Compared, "a Huihui-Qwen3-8B-abliterated-v2 in bf16"),
    form("qwen3moe", "", "57f1fd00f0013a2be96aa79b857391f27e23df5b5f847072b524c897e24d0361", Compared, "Qwen/Qwen3-30B-A3B-GGUF"),
    form("qwen3moe", "", "5a38bfa05833266240066aedc497decc9b00cc0d3e3b8cceea98cf530196ab06", Compared, "Qwen/Qwen3-Coder-30B-A3B-Instruct, without its form of a tool call"),
    form("llama", "chatml", "872be49dbb638044ad01b60388f48d469ff2980e5f0dccdc22ec907db54d0788", OnACard, "HuggingFaceTB/SmolLM2-360M-Instruct-GGUF"),
    form("llama", "inst", "a126eea7996a0ac9540b2fc7fb4af1dad975d3b388c194c713921f2b4205aa19", Differs, "a Mistral-Small-3.2-24B-Instruct-2506"),
    form("llama", "inst", "d990bccdaaa20611e261434bf60bce767b03d8ee1f1d9b5cd0742b1cc96066b9", Differs, "bartowski/mistralai_Mistral-Small-3.2-24B-Instruct-2506-GGUF"),
    form("phi3", "tag", "febf589225c9728ab791f52e8897d7607a823d45368f0a4c92fa68997b40cce9", Compared, "bartowski/microsoft_Phi-4-mini-instruct-GGUF"),
    form("phi3", "tag", "46bcd040271c497ee454c7ff577615abf2853ba2971b472e417468ac2bf47f52", Compared, "unsloth/Phi-4-mini-instruct-GGUF"),
    form("phi3", "separator", "fe4120415a3858b873955c92ce3a103a95bc97c2cb00b72e62659aaf0f891ee5", Compared, "microsoft/phi-4-gguf"),
    form("nemotron_h_moe", "", "ab7813c3abdd9cb655905a410728b26c7884eca45ddfab8d9f931553485a7862", Compared, "a Nemotron-3-Nano-30B-A3B"),
    form("nemotron_h_moe", "", "b3043677cd5fc67fbe753fb974b947e4c7789664e85cfccdb2b644cfd19b9c4a", Compared, "unsloth/Nemotron-3-Nano-30B-A3B-GGUF"),
    form("nemotron_h_moe", "", "174391c306dcfb075b593e0d17e7410c48b92360543f70664a116c505984f129", Compared, "a Nemotron cascade in q8_0"),
    form("qwen35", "", "7f0e529032c25183bcd66c7f238da2d377f43be754a94e2725a58c4e16d2ed67", Differs, "unsloth/Qwen3.5-9B-GGUF"),
    form("qwen35", "", "e84f32a23fdda27689f868aa4a1a5621f41133e51a48d7f3efcbea2839574259", Differs, "a Qwen3.6-40B"),
    form("qwen35moe", "", "55d4931433fe502b794226ee7f4d206a6bdd436ac9f80eb7d8ebb4c639f9ea0c", Differs, "unsloth/Qwen3.6-35B-A3B-GGUF"),
    form("qwen35moe", "", "18989ae02817a66c64d733544eca55249822a32765846b255fc824b8514aa24f", Differs, "a Qwen-AgentWorld-35B-A3B in q8_0"),
    form("gemma4", "", "845f1ee48e39fc942fe190da9df6a1c5db229e17a96ea08966ad1c9274e73d1b", Differs, "unsloth/gemma-4-26B-A4B-it-GGUF"),
    form("gemma4", "", "ae53464bf3be25802b3a5b37def7fd89667067d7577049b3b2d74c4d8de4c6d4", Differs, "ggml-org/gemma-4-26B-A4B-it-GGUF"),
    form("gemma4", "", "0a2c8073c878ab1da004bee933a998606537bbb62016310352c7285c3f01c5b5", Differs, "ggml-org/gemma-4-E4B-it-GGUF"),
    form("gemma4", "", "85a08664d16d8f3be4416c92427b3ac10df1024ac566cc0b4bc3bab409393f98", Differs, "a gemma-4-31b-it in q8_0"),
    form("gemma4", "", "36e3a42e5cf14cd0020e72d92e1fdd9970f59b82170e421f0cbe1bb42bead3f0", Differs, "a gemma-4-12B-it in q8_0"),
    form("gemma4", "", "94899c0f917d93f6fe81c95744d1e8ddab2d21d39228d2e4aec1fb2a25bff413", Differs, "a gemma-4-26B-A4B-it in q8_0"),
    form("gemma4", "", "33204f1acb5bd0002713e16a593847f24ceeafe711ed88bda2a352dc996a3373", Differs, "a gemma-4-E4B-it in q8_0"),
    form("mistral3", "", "adb1c45376c8a8a1b7e0063ce87b26c8b9376fd4f0f3cb584ddbba7e66f81d2f", Differs, "unsloth/Devstral-Small-2-24B-Instruct-2512-GGUF"),
    form("mistral3", "", "d28d7df94f0fd7e8d0075a22c473333d6e7dd2bc4c36c83e8b975300a0fb94bc", Differs, "mistralai/Ministral-3-3B-Instruct-2512-GGUF"),
    form("mistral3", "", "749c9389522945c616d66276cda637639fe83ed4c865eb5bb6dcff7bc7fa34c1", Differs, "mistralai/Ministral-3-8B-Instruct-2512-GGUF"),
    form("mistral3", "", "6cc0f8c0cfbafcfd8b146d60e947a1b2511ace4db907b0a73f6a474d04bdca9b", Differs, "a Ministral-3-14B-Instruct-2512"),
    form("gpt-oss", "", "a4c9919cbbd4acdd51ccffe22da049264b1b73e59055fa58811a99efbd7c8146", Differs, "ggml-org/gpt-oss-20b-GGUF"),
    form("gpt-oss", "", "70da0d2348e40aaf8dad05f04a316835fd10547bd7e3392ce337e4c79ba91c01", Differs, "unsloth/gpt-oss-20b-GGUF"),
];

/// **The served form of this kind with this sum**, or none. The kind is
/// matched as [`same_key`] folds it.
pub fn served_form(kind: &str, sha256: &str) -> Option<&'static ChatForm> {
    CHAT_FORMS
        .iter()
        .find(|form| form.tested.serves() && form.sha256 == sha256 && same_key(form.kind, kind))
}

/// Whether a byte is a separator the family key does not read.
///
/// **The rule of the key lives here and in [`key_byte_folded`], once.** The two
/// containers do not spell one architecture alike: GGUF writes `qwen35moe` and
/// `gpt-oss` where a safetensors `config.json` writes `qwen3_5_moe` and
/// `gpt_oss`, so the separators are what the spellings differ by and the key
/// drops them, per `weaver-spu-Spec` section 5.
const fn key_byte_ignored(byte: u8) -> bool {
    matches!(byte, b'_' | b'-' | b'.')
}

/// A byte folded to the family key's case. ASCII letters fold to lower case
/// and every other byte stands as written.
const fn key_byte_folded(byte: u8) -> u8 {
    byte.to_ascii_lowercase()
}

/// The next byte of `text` from `at` that the key reads, folded, with the
/// index after it. `None` once the text is spent.
pub const fn next_key_byte(text: &[u8], mut at: usize) -> Option<(u8, usize)> {
    while at < text.len() {
        let byte = text[at];
        at += 1;
        if !key_byte_ignored(byte) {
            return Some((key_byte_folded(byte), at));
        }
    }
    None
}

/// **Whether two spellings name one family key**, in a const context, per
/// `weaver-spu-Spec` section 5.
///
/// Both sides pass through the same fold before they meet, so the registry's
/// spelling stays whatever container it was measured against and the artifact's
/// spelling stays whatever its header declared. What is compared is the key and
/// what is refused by is the spelling: a miss names the string the header
/// carried, not the fold of it.
pub const fn same_key(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let (mut at_left, mut at_right) = (0, 0);
    loop {
        match (next_key_byte(left, at_left), next_key_byte(right, at_right)) {
            (None, None) => return true,
            (Some((l, next_left)), Some((r, next_right))) => {
                if l != r {
                    return false;
                }
                at_left = next_left;
                at_right = next_right;
            }
            _ => return false,
        }
    }
}

const fn same_text(left: &str, right: &str) -> bool {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len() != right.len() {
        return false;
    }
    let mut at = 0;
    while at < left.len() {
        if left[at] != right[at] {
            return false;
        }
        at += 1;
    }
    true
}

/// Whether every sum is sixty-four lowercase hexadecimal characters.
pub const fn sums_well_formed(list: &[ChatForm]) -> bool {
    let mut i = 0;
    while i < list.len() {
        let sum = list[i].sha256.as_bytes();
        if sum.len() != 64 {
            return false;
        }
        let mut at = 0;
        while at < sum.len() {
            if !matches!(sum[at], b'0'..=b'9' | b'a'..=b'f') {
                return false;
            }
            at += 1;
        }
        i += 1;
    }
    true
}

/// Whether a sum stands once at most under one kind, so the list's order
/// chooses nothing. One sum under two kinds is allowed.
pub const fn sums_unique_per_kind(list: &[ChatForm]) -> bool {
    let mut i = 0;
    while i < list.len() {
        let mut j = i + 1;
        while j < list.len() {
            if same_key(list[i].kind, list[j].kind) && same_text(list[i].sha256, list[j].sha256) {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

const _: () = assert!(sums_well_formed(CHAT_FORMS), "a listed sum is no SHA-256");
const _: () = assert!(
    sums_unique_per_kind(CHAT_FORMS),
    "a sum is listed twice under one kind"
);

#[cfg(test)]
mod tests;
