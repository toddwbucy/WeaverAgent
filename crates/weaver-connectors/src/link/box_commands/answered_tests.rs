//! Which of the server's answers ends which setup ask.

use super::*;

/// **Each ask takes its own answer alone**: `describe` (which cannot have
/// acted) takes `described`, `report` takes `accepted`, and the other is a
/// fault. Perturbation: take either frame for either ask, and it is `done`.
#[test]
fn an_ask_takes_its_own_answer_alone() {
    let described = || ToClient::Described {
        described: Box::new(crate::link::frames::Described {
            agent: "karl".to_owned(),
            agent_id: "ag-0000000000000000".to_owned(),
            replacement: false,
            models: None,
            bytes: 0,
            laying: None,
            ssh_keys: Vec::new(),
        }),
    };
    let ended = |answer: ToClient, may_have_acted: bool| {
        let mut p = Printer::new("admin-con setup", Vec::new(), Vec::new());
        answered(&mut p, "server", Asked::Answer(answer), may_have_acted)
    };
    assert_eq!(ended(described(), false), Status::Done);
    assert_eq!(ended(ToClient::Accepted, true), Status::Done);
    assert_eq!(
        ended(ToClient::Accepted, false),
        Status::Fault,
        "`accepted` answered `describe`"
    );
    assert_eq!(
        ended(described(), true),
        Status::Fault,
        "`described` answered `report`"
    );
}
