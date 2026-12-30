use super::*;

const SUM: &str = "872be49dbb638044ad01b60388f48d469ff2980e5f0dccdc22ec907db54d0788";

/// **The kind is matched by its fold and the form by its whole sum.**
///
/// Perturbation: compare the kinds as written and the first assertion fails;
/// compare a prefix of the sum and the third does.
#[test]
fn a_form_is_served_under_its_own_kind_alone() {
    assert!(served_form("LLaMA", SUM).is_some_and(|form| form.row == "chatml"));
    assert!(served_form("qwen2", SUM).is_none());
    assert!(served_form("llama", &SUM[..63]).is_none());
    assert!(served_form("llama", crate::FORM_ABSENT).is_none());
}

/// **A form that differs is listed and not served.**
///
/// Perturbation: let `serves` answer true for `Differs` and this fails.
#[test]
fn a_differing_form_is_known_and_not_served() {
    let differing: Vec<_> = CHAT_FORMS
        .iter()
        .filter(|form| form.tested == Tested::Differs)
        .collect();
    assert!(!differing.is_empty());
    for form in differing {
        assert!(served_form(form.kind, form.sha256).is_none());
    }
}

/// **The two pins see what they pin**, beside the compile-time assertions.
///
/// Perturbation: answer true in either and its assertion fails.
#[test]
fn a_bad_sum_and_a_double_line_are_seen() {
    let line = CHAT_FORMS[0];
    let short = ChatForm {
        sha256: &SUM[..63],
        ..line
    };
    let capital = ChatForm {
        sha256: "872BE49DBB638044ad01b60388f48d469ff2980e5f0dccdc22ec907db54d0788",
        ..line
    };
    assert!(!sums_well_formed(&[short]));
    assert!(!sums_well_formed(&[capital]));
    assert!(!sums_unique_per_kind(&[line, line]));
    let other = ChatForm {
        kind: "another",
        ..line
    };
    assert!(sums_unique_per_kind(&[line, other]));
}
