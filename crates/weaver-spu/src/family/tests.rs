use super::*;

/// A render's text, which is what the record carries. Which of its bytes are
/// outside text is `rendered/tests.rs`'s to read.
fn render_each(family: &dyn Family, messages: &[Message]) -> Result<String, RenderRefusal> {
    super::render_each(family, messages).map(Rendered::into_text)
}

fn render_template(template: &str, role: &str, message: &str) -> String {
    super::render_template(template, role, &Rendered::own(message)).into_text()
}

/// **A family the binary does not carry is refused, and the refusal names
/// the family.** What this test reads is the name, not the load's outcome,
/// so a refusal arriving on some other ground does not satisfy it.
///
/// Perturbation: make `lookup` fall back to `REGISTRY[0]` on a miss and
/// this test fails, because the lookup then succeeds and no refusal is
/// produced at all. Watched under exactly that substitution.
#[test]
fn an_uncarried_family_refuses_by_name() {
    let absent = FamilyName("not-a-family-this-binary-carries".into());
    let outcome = lookup(&absent);
    // Read as a pattern rather than by equality: [`Declaration`] carries a
    // function pointer and so cannot answer `==` meaningfully. The claim is
    // unchanged, and a lookup that fell back to a nearest match returns
    // `Ok` and fails this the same way.
    assert!(
        matches!(&outcome, Err(FamilyRefusal::UnknownFamily(named)) if named == &absent),
        "the refusal carries the family the header named, got {:?}",
        outcome.as_ref().map(|declaration| declaration.family)
    );
}

/// **The two containers' spellings of one architecture select one entry**,
/// per Spec section 5 and #212's table of 2026-08-21. Each pair is the
/// safetensors `model_type` beside the GGUF `general.architecture`, and the
/// `qwen3_5` pair is the one this workshop's own library adds to the table:
/// five Qwen3.5 exports declare it against the registry's `qwen35`.
///
/// The two selections are compared by address, because the claim is that
/// one row is reached, not that two rows agree about their fields.
///
/// Perturbation: put `declaration.family == name.0` back in `lookup` and
/// every safetensors spelling here refuses as `UnknownFamily`, which is the
/// admission refusal #212 found. Watched under exactly that reversion.
#[test]
fn one_architecture_selects_one_entry_under_either_containers_spelling() {
    let pairs = [
        ("qwen3_5_moe", "qwen35moe"),
        ("qwen3_moe", "qwen3moe"),
        ("qwen3_5", "qwen35"),
        ("gpt_oss", "gpt-oss"),
        ("nemotron_h_moe", "nemotron_h_moe"),
    ];
    for (safetensors, gguf) in pairs {
        let by_safetensors = lookup(&FamilyName(safetensors.into()))
            .unwrap_or_else(|refusal| panic!("{safetensors} refused: {refusal:?}"));
        let by_gguf = lookup(&FamilyName(gguf.into()))
            .unwrap_or_else(|refusal| panic!("{gguf} refused: {refusal:?}"));
        assert!(
            std::ptr::eq(by_safetensors, by_gguf),
            "{safetensors} and {gguf} reached two rows, {} and {}",
            by_safetensors.family,
            by_gguf.family
        );
        assert!(
            same_key(safetensors, gguf),
            "{safetensors} and {gguf} are one key by the const comparison too"
        );
    }
}

/// **A spelling difference that is a different family is not the fold's
/// to bridge.** Safetensors Mistral exports declare `mistral` and the
/// registry carries `mistral3`, and the two are two names for two things,
/// so `mistral` refuses naming itself while `mistral3` selects, per Spec
/// section 5. The registry question that leaves open is #212's, not this
/// test's.
///
/// Perturbation: widen the fold to drop ASCII digits as well. Both compile
/// pins stop the build first, the registry's own qwen keys folding
/// together and sharing markers, and with both pins removed `mistral`
/// reaches the `mistral3` row and this test fails on the first assertion.
/// Watched under exactly that pair.
#[test]
fn a_different_family_spelled_differently_is_not_bridged() {
    let mistral = FamilyName("mistral".into());
    let outcome = lookup(&mistral);
    assert!(
        matches!(&outcome, Err(FamilyRefusal::UnknownFamily(named)) if named == &mistral),
        "mistral is not carried and the refusal names it, got {:?}",
        outcome.as_ref().map(|declaration| declaration.family)
    );
    assert_eq!(
        lookup(&FamilyName("mistral3".into()))
            .expect("the registry carries mistral3")
            .family,
        "mistral3"
    );
    assert!(!same_key("mistral", "mistral3"));
}

/// **No two registry spellings fold to one key**, per Spec section 5,
/// read at runtime beside the compile-time pin that says the same. Two
/// rows spelled alike are a contested architecture and pass, so what is
/// asserted is that agreement under the fold implies agreement in
/// spelling. The table of expected keys is written out so that a reader
/// can check each registry spelling against its fold by eye, and so that
/// a row entering under a new spelling has to be recorded here.
///
/// Perturbation: add a row spelled `qwen3_moe` beside `qwen3moe` and the
/// build stops on `spellings_do_not_collapse` before this runs. Remove
/// that pin and this test fails on the pair instead, which is why both
/// stand. Watched under the added row with the pin removed.
#[test]
fn no_two_registry_spellings_fold_to_one_key() {
    let expected = [
        ("llama", "llama"),
        ("qwen2", "qwen2"),
        ("qwen3", "qwen3"),
        ("qwen3moe", "qwen3moe"),
        ("qwen35", "qwen35"),
        ("qwen35moe", "qwen35moe"),
        ("gemma4", "gemma4"),
        ("nemotron_h_moe", "nemotronhmoe"),
        ("mistral3", "mistral3"),
        ("phi3", "phi3"),
        ("gpt-oss", "gptoss"),
        ("granite", "granite"),
    ];
    for row in REGISTRY {
        let folded = normalised_key(row.family);
        let recorded = expected
            .iter()
            .find(|(spelled, _)| *spelled == row.family)
            .unwrap_or_else(|| panic!("{} is a spelling this table does not record", row.family));
        assert_eq!(
            folded, recorded.1,
            "{} folds otherwise than recorded",
            row.family
        );
    }
    for (i, left) in REGISTRY.iter().enumerate() {
        for right in &REGISTRY[i + 1..] {
            if same_key(left.family, right.family) {
                assert_eq!(
                    left.family, right.family,
                    "two spellings fold to one key, so the table carries one \
                     architecture under two names"
                );
            }
            assert_eq!(
                same_key(left.family, right.family),
                normalised_key(left.family) == normalised_key(right.family),
                "the const comparison and the string fold disagree on {} and {}",
                left.family,
                right.family
            );
        }
    }
}

/// **The fold is lower case with `_`, `-`, and `.` dropped, and nothing
/// else.** Digits stand, other punctuation stands, and a non-ASCII byte
/// passes through unfolded, so the rule is exactly the one Spec section 5
/// states rather than a looser one that happens to pass the pairs above.
///
/// Perturbation: fold `/` as a separator too, which no registry key
/// carries and so no compile pin sees, and the fourth assertion fails.
/// Watched under exactly that widening.
#[test]
fn the_fold_drops_three_separators_and_folds_ascii_case_only() {
    assert_eq!(normalised_key("Qwen3_5-MoE.x"), "qwen35moex");
    assert_eq!(normalised_key("GPT_OSS"), "gptoss");
    assert_eq!(normalised_key("__-.-__"), "");
    assert_eq!(normalised_key("a/b"), "a/b");
    assert_eq!(normalised_key("caf\u{e9}"), "caf\u{e9}");
    assert!(same_key("Qwen3_5-MoE", "qwen35moe"));
    assert!(!same_key("qwen35moe", "qwen35"));
    assert!(!same_key("qwen35", "qwen35moe"));
}

/// **The width is judged by membership rather than against a bound.**
///
/// Perturbation: change `shards_across` to `width <= max(shard_widths)` and
/// this test still passes on the registry's contiguous sets, which is why
/// the non-contiguous case is asserted here as well as pinned by the
/// module doctest. Under that change the sparse assertion below fails.
#[test]
fn a_width_outside_the_declared_set_refuses() {
    // Judged against an entry, because `llama` is a contested
    // architecture and naming it alone reaches no single declaration.
    let entry = lookup(&FamilyName("qwen2".into())).expect("the registry carries qwen2");
    assert_eq!(judge_width(entry, 1), Ok(()));
    assert_eq!(judge_width(entry, 2), Ok(()));
    assert!(matches!(
        judge_width(entry, 3),
        Err(FamilyRefusal::WidthNotDeclared { requested: 3, .. })
    ));

    // The membership property, on a set no maximum describes.
    const SPARSE: Declaration = Declaration {
        family: "sparse",
        row: "",
        shard_widths: &[1, 4],
        template: "{message}",
        generation_opener: "",
        renderer: qwen2::renderer,
        selecting_markers: qwen2::RENDERED_MARKERS,
        flush: FlushMechanism::TruncateToPosition,
        taps_readout: true,
        taps_column: false,
    };
    assert!(SPARSE.shards_across(1));
    assert!(!SPARSE.shards_across(2), "a bound would admit this");
    assert!(!SPARSE.shards_across(3), "a bound would admit this");
    assert!(SPARSE.shards_across(4));
}

/// **An emission that opens a call marker and names nothing the parser can
/// recover answers with that fact rather than with a clean turn.**
///
/// The fixture is a rendered string against each family module, so this
/// reads the parse's own answer and reaches neither a model nor a device,
/// per Spec section 10. Every family is exercised, because the claim is
/// about each family's parser and one passing says nothing about the rest.
///
/// What it reads is two things and both matter: that the unrecovered fact
/// is reported, and that the fragment did **not** also arrive as assistant
/// text. The second is the half a collapse into the text path would break
/// while the first went on looking fine.
///
/// Perturbation: in `scan`, replace the refused fragment's push of
/// `Content::Unrecovered` with `Content::Text(written.to_string())` and this
/// test fails, because the fragment then arrives as ordinary assistant text.
/// Watched under exactly that collapse (#31).
#[test]
fn an_unrecoverable_call_is_reported_rather_than_read_as_prose() {
    let cases: Vec<(&str, Box<dyn Family>, String)> = vec![
        (
            "qwen2",
            Box::new(qwen2::Qwen2),
            format!(
                "here you go{}not json at all{}",
                qwen2::CALL_OPEN,
                qwen2::CALL_CLOSE
            ),
        ),
        (
            "llama",
            Box::new(llama::Llama),
            format!(
                "here you go{}not json at all{}",
                llama::CALL_OPEN,
                llama::CALL_CLOSE
            ),
        ),
        (
            "gpt-oss",
            Box::new(gpt_oss::GptOss),
            format!(
                "here you go{}no recipient here{}",
                gpt_oss::CALL_OPEN,
                gpt_oss::TURN_END
            ),
        ),
    ];

    for (name, family, emission) in cases {
        let parsed = family.parse(&emission, None);

        assert!(
            parsed.has_unrecovered_call(),
            "{name}: the attempted call is its own reported fact"
        );

        let text = parsed.text();
        assert!(
            !text.contains("not json at all") && !text.contains("no recipient here"),
            "{name}: the fragment must not arrive as assistant text, got {text:?}"
        );
        assert!(
            text.contains("here you go"),
            "{name}: the prose before the marker is still text, got {text:?}"
        );

        // The verbatim emission survives whatever the parse concluded,
        // because the contract has both reaching the record.
        assert_eq!(parsed.verbatim, emission, "{name}: the verbatim is kept");
    }
}

/// **Qwen3 is carried, and it is served by the qwen2 module.**
///
/// The architecture is its own, so without an entry the lookup refuses
/// `UnknownFamily("qwen3")` before any device call, correctly and
/// uselessly. What this guards is the entry existing: the marker probe of
/// `tests/markers.rs` verifies the vocabularies agree, and needs the `gguf`
/// feature to do it, so this side of the claim is asserted where every
/// build can see it.
/// **The qwen2 renderer speaks both halves of the tool bracket.** An
/// assistant message carrying a recovered call renders it back inside
/// `<tool_call>` tags with the name-and-arguments object, and a tool
/// result renders as a `user` turn wrapping its content in
/// `<tool_response>` tags - the two forms the family's tuning expects,
/// asserted against the module's own marker constants so a drift in
/// either is a drift this test names.
#[test]
fn qwen2_renders_the_tool_bracket() {
    let assistant = Message {
        role: Role::Assistant,
        content: vec![
            ContentBlock::Text {
                text: "checking".to_string(),
            },
            ContentBlock::ToolCall(weaver_traits::ToolCall {
                name: "calculator".to_string(),
                arguments: r#"{"expression":"2^10"}"#.to_string(),
            }),
        ],
    };
    let rendered = qwen2::renderer()
        .render_delta(&assistant)
        .map(Rendered::into_text)
        .expect("the call renders");
    assert!(
        rendered.contains(qwen2::CALL_OPEN) && rendered.contains(qwen2::CALL_CLOSE),
        "the call wears its tags: {rendered}"
    );
    assert!(
        rendered.contains(r#""name":"calculator""#),
        "the name crosses: {rendered}"
    );
    assert!(
        rendered.contains(r#""arguments":{"expression":"2^10"}"#),
        "the arguments render as the object the model spoke: {rendered}"
    );
    assert!(rendered.contains("checking"), "the text stays: {rendered}");

    let result = Message {
        role: Role::ToolResult,
        content: vec![ContentBlock::ToolResult(weaver_traits::ToolResultBlock {
            content: "1024".to_string(),
        })],
    };
    let rendered = qwen2::renderer()
        .render_delta(&result)
        .map(Rendered::into_text)
        .expect("the result renders");
    assert!(
        rendered.starts_with("<|im_start|>user\n"),
        "a tool response rides a user turn: {rendered}"
    );
    assert!(
        rendered.contains(qwen2::RESPONSE_OPEN)
            && rendered.contains("1024")
            && rendered.contains(qwen2::RESPONSE_CLOSE),
        "the response wears its tags: {rendered}"
    );

    let misplaced = Message {
        role: Role::Assistant,
        content: vec![ContentBlock::ToolResult(weaver_traits::ToolResultBlock {
            content: "1024".to_string(),
        })],
    };
    assert!(
        qwen2::renderer()
            .render_delta(&misplaced)
            .map(Rendered::into_text)
            .is_err(),
        "a result in the wrong role refuses"
    );
}

/// **Qwen3.5 and its sparse sibling are carried, and served by the qwen2
/// module.** Each declares its own architecture, so without an entry the
/// lookup refuses `UnknownFamily` before any device call, correctly and
/// uselessly. What this guards is the entries existing.
///
/// The claim they rest on, that the marker vocabularies agree, is
/// measured by `tests/markers.rs` against a tokenizer of each rather than
/// inherited from qwen2 or from each other.
#[test]
fn the_qwen_family_keys_resolve_through_the_qwen2_module() {
    for family in ["qwen3moe", "qwen35", "qwen35moe"] {
        let declaration =
            lookup(&FamilyName(family.into())).unwrap_or_else(|_| panic!("{family} is carried"));
        assert_eq!(declaration.template, qwen2::TEMPLATE, "{family}");
        assert_eq!(
            declaration.generation_opener,
            qwen2::GENERATION_OPENER,
            "{family}"
        );
    }
}

/// **gemma4 is carried, and it resolves to its own module rather than to
/// another family's constants.**
///
/// Without an entry the lookup refuses `UnknownFamily("gemma4")` before any
/// device call, correctly and uselessly. What this guards is the entry
/// existing and citing the right module: the template and the opener are
/// gemma4's own, and the renderer the declaration hands out is the one that
/// knows the word `model`.
///
/// The marker vocabulary it rests on is measured by `tests/markers.rs`
/// against a gemma4 tokenizer, which needs the `gguf` feature, so this side
/// of the claim is asserted where every build can see it.
#[test]
fn gemma4_resolves_to_its_own_module() {
    let declaration = lookup(&FamilyName("gemma4".into())).expect("gemma4 is carried");
    assert_eq!(declaration.template, gemma4::TEMPLATE);
    assert_eq!(declaration.generation_opener, gemma4::GENERATION_OPENER);
    assert!(
        declaration
            .generation_opener
            .contains(gemma4::CHANNEL_CLOSE),
        "the opener carries the closed thought channel the artifact's own \
         template emits with thinking off"
    );

    // The renderer is this family's, which is what carries the role map and
    // the preamble. Read through a rendering rather than by comparing
    // pointers, a function pointer's address answering nothing.
    let rendered = (declaration.renderer)()
        .render_identity(&[said(Role::Assistant, "hi")])
        .expect("gemma4 renders");
    assert!(
        rendered.starts_with("<bos><|turn>model\n"),
        "the declaration hands out gemma4's own renderer, got {rendered:?}"
    );
}

/// **A family can carry the speaker in the turn's shape rather than in a
/// word, and mistral3 is the first that does.**
///
/// The user's text is wrapped and the model's is bare, so the two roles
/// render to structurally different strings from the same content. Both
/// halves are read, because a renderer that wrapped everything or wrapped
/// nothing would satisfy either assertion alone.
///
/// Perturbation: render the assistant through the user's arm and the
/// second assertion fails, the model's turn arriving inside an instruction
/// block the model was trained to read as the user speaking.
#[test]
fn a_family_may_carry_the_role_in_the_turns_shape() {
    let user = render_each(mistral3::renderer(), &[said(Role::User, "ping")])
        .expect("mistral3 renders a user turn");
    assert_eq!(user, "[INST]ping[/INST]", "the user's text is wrapped");

    let assistant = render_each(mistral3::renderer(), &[said(Role::Assistant, "pong")])
        .expect("mistral3 renders an assistant turn");
    assert_eq!(
        assistant, "pong</s>",
        "the model's text is bare and closed by the turn's end"
    );
}

/// **An empty generation opener is a declaration, not an omission.**
///
/// Every other carried family appends an opener so the generation completes
/// the assistant's turn rather than electing a speaker. mistral3 appends
/// nothing because `[/INST]` already did both, and reading the two together
/// is what says so: the delta ends at the marker that opens the model's
/// turn.
///
/// Perturbation: give the entry qwen2's opener and the second assertion
/// fails, a ChatML turn header landing after an instruction block.
#[test]
fn the_mistral3_delta_ends_at_the_marker_that_opens_the_model_turn() {
    let declaration = lookup(&FamilyName("mistral3".into())).expect("mistral3 is carried");
    let delta = render_each(mistral3::renderer(), &[said(Role::User, "ping")])
        .expect("mistral3 renders a delta");

    assert!(
        delta.ends_with(mistral3::TURN_CLOSE),
        "the delta closes with the marker that opens the model's turn, got {delta:?}"
    );
    assert_eq!(
        declaration.generation_opener, "",
        "so nothing is appended after it"
    );

    // And the prefix carries the preamble the turns do not repeat, the
    // same joint gemma4 needed for a different reason.
    let prefix = mistral3::renderer()
        .render_identity(&[said(Role::User, "ping")])
        .expect("mistral3 renders a prefix");
    assert_eq!(prefix, "<s>[INST]ping[/INST]");
    assert!(!delta.contains(mistral3::BOS), "and a delta does not");
}

/// **One module, one trait object, and three different flushes across the
/// rows it serves.**
///
/// Five architecture keys cite the qwen2 module, and what they share is a
/// rendering, not a mechanism: qwen2, qwen3 and qwen3moe truncate, and qwen35
/// and qwen35moe re-establish because they are hybrid, as `nemotron_h_moe`
/// does from a module of its own. **This is why the flush is read from
/// the row rather than from the renderer**, and why `permits_truncation`
/// could not stay on the trait: `Qwen2::declaration()` answers for qwen2
/// whichever key was admitted, and here that answer is wrong for two of
/// the five.
///
/// **The sparse siblings are the pair worth reading twice.** `qwen3moe`
/// truncates and `qwen35moe` does not, though both are Qwen mixtures of
/// experts citing one module, because sparsity is not what decides this
/// and the recurrent layers are.
///
/// Perturbation: read the flush through `qwen2::renderer().declaration()`
/// instead of through `lookup` and every non-qwen2 assertion below fails.
#[test]
fn one_module_serves_keys_whose_flush_mechanisms_differ() {
    let flush_of = |family: &str| {
        lookup(&FamilyName(family.into()))
            .unwrap_or_else(|_| panic!("{family} is carried"))
            .flush
    };

    for truncating in ["qwen2", "qwen3", "qwen3moe"] {
        assert_eq!(
            flush_of(truncating),
            FlushMechanism::TruncateToPosition,
            "{truncating} rolls back by position"
        );
        assert!(
            lookup(&FamilyName(truncating.into()))
                .unwrap()
                .permits_truncation(),
            "{truncating}"
        );
    }

    for reestablishing in ["qwen35", "qwen35moe", "nemotron_h_moe"] {
        assert_eq!(
            flush_of(reestablishing),
            FlushMechanism::ReestablishAndReprefill,
            "{reestablishing} carries recurrent state and cannot be partially erased"
        );
        assert!(
            !lookup(&FamilyName(reestablishing.into()))
                .unwrap()
                .permits_truncation(),
            "{reestablishing}"
        );
    }

    // These five render through the one module, which is the half that makes
    // the differing flush interesting rather than incidental.
    for shared in ["qwen2", "qwen3", "qwen3moe", "qwen35", "qwen35moe"] {
        assert_eq!(
            lookup(&FamilyName(shared.into())).unwrap().template,
            qwen2::TEMPLATE,
            "{shared} renders qwen2's scaffolding"
        );
    }
}

/// **One architecture, two formats, and the role tag is the marker.**
///
/// The phi3 pair is the second contested architecture and the first where
/// the role substitutes into the marker itself, so the tag renderer's
/// output carries `<|user|>` as a built token rather than a role word
/// between markers. Both formats are read so the disjointness the
/// registry's selection rests on is a rendered fact rather than a table
/// comment.
///
/// Perturbation: render `PhiSep` through `TAG_TEMPLATE` and the second
/// assertion fails, the separator format then rendering tags. Watched
/// under exactly that.
#[test]
fn the_phi_formats_render_disjoint_markers_from_one_architecture() {
    let turn = [said(Role::User, "hi")];

    let tag = render_each(phi::tag_renderer(), &turn).expect("the tag format renders");
    assert_eq!(tag, "<|user|>hi<|end|>");

    let sep = render_each(phi::sep_renderer(), &turn).expect("the sep format renders");
    assert_eq!(sep, "<|im_start|>user<|im_sep|>hi<|im_end|>");

    // The disjointness selection rests on: no marker of one format
    // appears in the other's rendering.
    for marker in phi::TAG_RENDERED_MARKERS {
        assert!(
            !sep.contains(marker),
            "{marker} leaked into the sep rendering"
        );
    }
    for marker in phi::SEP_RENDERED_MARKERS {
        assert!(
            !tag.contains(marker),
            "{marker} leaked into the tag rendering"
        );
    }

    // And the tool role refuses under both, neither template carrying a
    // tool turn.
    let tool = [said(Role::ToolResult, "42")];
    assert!(render_each(phi::tag_renderer(), &tool).is_err());
    assert!(render_each(phi::sep_renderer(), &tool).is_err());
}

/// **Each phi row is reachable by its markers and answers its own
/// declaration**, which is what keeps `Family::declaration` truthful on
/// the first module whose architecture a by-name lookup refuses.
#[test]
fn the_phi_rows_select_by_their_own_marker_sets() {
    let name = FamilyName("phi3".into());
    assert!(
        matches!(lookup(&name), Err(FamilyRefusal::ArchitectureContested(_))),
        "phi3 is contested, so the by-name door refuses"
    );

    let tag = phi::tag_renderer().declaration();
    assert_eq!(tag.template, phi::TAG_TEMPLATE);
    assert_eq!(tag.generation_opener, phi::TAG_GENERATION_OPENER);

    let sep = phi::sep_renderer().declaration();
    assert_eq!(sep.template, phi::SEP_TEMPLATE);
    assert_eq!(sep.generation_opener, phi::SEP_GENERATION_OPENER);
}

#[test]
fn qwen3_resolves_through_the_qwen2_module() {
    let declaration = lookup(&FamilyName("qwen3".into())).expect("qwen3 is carried");
    assert_eq!(
        declaration.template,
        qwen2::TEMPLATE,
        "the two keys share one module's template rather than a copy of it"
    );
}

/// The families that serve a conversation, **derived from `REGISTRY`
/// rather than listed here**.
///
/// A hand-written list makes the loop-roles test below assert only what
/// its author remembered: a new registry row pointing at a module with no
/// `System` arm would compile, pass, and fail on the operator's box, which
/// is the failure that test exists to prevent. Deriving it means the row
/// carries the family into the test by existing.
///
/// Deduped on the renderer's function pointer, several rows selecting one
/// module by different artifact names, and labelled by the first row that
/// reaches each. The classifier needs no exclusion: `modernbert` renders
/// no conversation and is in no registry row.
fn conversational_families() -> Vec<(String, &'static dyn Family)> {
    let mut seen: Vec<*const dyn Family> = Vec::new();
    let mut out: Vec<(String, &'static dyn Family)> = Vec::new();
    for (at, row) in REGISTRY.iter().enumerate() {
        // **Identity is the trait object, not the function pointer.**
        // Identical-code folding can merge two `renderer()` bodies that
        // compile to the same instructions, which would silently drop a
        // family from this watch - the failure deriving from `REGISTRY`
        // exists to prevent, and one the length guard below cannot see.
        // `ptr::eq` on a wide pointer compares the data address and the
        // vtable both, so it is exact.
        let renderer: *const dyn Family = (row.renderer)();
        if seen.iter().any(|seen| std::ptr::eq(*seen, renderer)) {
            continue;
        }
        seen.push(renderer);
        // **Labelled with the row and not the family name alone**, two
        // rows declaring `llama` while reaching different renderers:
        // mistral artifacts carry `general.architecture = llama` and are
        // told apart by their markers. A failure reading `llama` against
        // a `[INST]` rendering sends a reader to the wrong module.
        out.push((
            format!("{} (registry row {at})", row.family),
            (row.renderer)(),
        ));
    }
    out
}

/// One text message, for the rendering tests below.
fn said(role: Role, text: &str) -> Message {
    Message {
        role,
        content: vec![ContentBlock::Text {
            text: text.to_string(),
        }],
    }
}

/// **The fold carries a seated prefix into a template that names no
/// system turn**, per the operator's ruling of 2026-08-28. Before it,
/// `role: system` refused at `render_identity` on gemma4 and mistral3
/// while `role: user` refused at the parse, which left those families no
/// usable identity prefix at all.
///
/// **The perturbation is the merge and no longer the refusal.** Until the
/// delta path gained its `System` arm, dropping the fold made
/// `render_each` answer `MalformedForFamily` and that was the watch. The
/// arm made a bare `System` renderable, so the fold stopped being what
/// prevents a refusal and became only what merges: one turn carrying both
/// texts against two turns carrying one each. The old sentence stood
/// while the property it named had moved, which is why a perturbation
/// wants re-watching whenever an act makes a refusing path succeed.
///
/// Perturbation: make the `(Role::User, Some(prefix))` arm push the two
/// messages separately rather than joining them, and this fails on the
/// merged text. Watched under exactly that change.
///
/// **This test's watch is the helper's own and not the wiring's**, since
/// it calls the fold directly and no `render_identity` sits in its path.
/// The family test below is where replacing the call is watched. Writing
/// one sentence for both was the same error this round corrected: a
/// perturbation naming a path the test does not take.
///
/// conforms: spu-system-folds-where-the-template-has-no-system-turn
#[test]
fn a_leading_system_message_folds_into_the_first_user_turn() {
    let folded = fold_system_into_first_user(&[
        said(Role::System, "You are Karl."),
        said(Role::User, "hello"),
    ])
    .expect("renderable");
    assert_eq!(folded.len(), 1, "two messages became one user turn");
    assert_eq!(folded[0].role, Role::User);
    assert_eq!(
        text_content(&folded[0]).expect("text").text(),
        "You are Karl.\n\nhello"
    );
}

/// **The two families that name no system turn now carry a seated
/// prefix**, which is the case that broke: `role: user` refuses at the
/// parse per `weaver-types-Spec` section 2, and `role: system` refused
/// here, so a gemma or mistral agent had no usable prefix at all.
///
/// **The assertion is the merged text and not merely a successful
/// render**, the delta path's `System` arm having made an unfolded prefix
/// render perfectly well as two turns. What the fold decides is whether
/// the model reads one turn or two, so that is what is pinned: the two
/// texts contiguous, which no unfolded rendering produces because the
/// template's own turn markers sit between them.
///
/// Perturbation: replace `render_each`'s `fold_for_template` call with the
/// messages unchanged and this fails on the merged text. Watched under
/// exactly that replacement. **The fold is no longer called from either
/// `render_identity`**, having moved onto the trait so the delta path is
/// covered too, so a perturbation naming that site would now change
/// nothing.
///
/// conforms: spu-system-folds-where-the-template-has-no-system-turn
#[test]
fn the_no_system_turn_families_render_a_seated_prefix() {
    let prefix = [
        said(Role::System, "You are Karl."),
        said(Role::User, "hello"),
    ];
    for (name, family) in [
        ("gemma4", &crate::family::gemma4::Gemma4 as &dyn Family),
        (
            "mistral3",
            &crate::family::mistral3::Mistral3 as &dyn Family,
        ),
    ] {
        let rendered = family
            .render_identity(&prefix)
            .unwrap_or_else(|e| panic!("{name} refused a seated prefix: {e:?}"));
        assert!(
            rendered.contains("You are Karl.\n\nhello"),
            "{name} rendered the prefix as separate turns rather than one: \
             {rendered:?}"
        );
    }
}

/// **Every role the control loop emits renders on every family that
/// serves a conversation.** This is the test whose absence let a live
/// regression through: the loop's opening and re-entry are `System` and
/// travel as *deltas*, so they reach `render_delta` and never reach
/// `render_identity`'s fold. The fold covered the declaration's prefix,
/// `render_delta` still refused, and every dev-loop turn on gemma and
/// mistral failed while the prefix rendered perfectly.
///
/// `cargo test --workspace` could not have caught it: `weaver-coordinator`
/// does not depend on `weaver-spu`, so nothing compiles the loop's roles
/// against the families that must render them. This test is that
/// dependency written down from the SPU's side.
///
/// Perturbation: return `MalformedForFamily` for `Role::System` in
/// either family's delta path and this fails. Watched under exactly that
/// change.
///
/// conforms: spu-system-folds-where-the-template-has-no-system-turn
#[test]
fn every_conversational_family_renders_the_roles_a_loop_emits() {
    // What the context-keeping loop's `contribution`
    // (`loop-runner/library/context-keeping.py`) puts in a delta: the opening and the
    // re-entry are System, the request is User, and the model answers.
    let emitted = [Role::System, Role::User, Role::Assistant];
    let families = conversational_families();
    // **Every registry row reaches this watch**, which is the property
    // the derivation exists to hold and is stronger than either a
    // vacuous-empty guard or a pinned count.
    //
    // `len() >= 2` passed a dedupe that silently dropped one of seven,
    // which is the failure deriving from `REGISTRY` was meant to prevent.
    // A pinned seven would catch that and make a new family edit a number
    // here, so the count would drift into the thing being asserted. This
    // asks the question directly: for each row, is the renderer it cites
    // present in the list.
    for row in REGISTRY {
        let cited: *const dyn Family = (row.renderer)();
        assert!(
            families
                .iter()
                .any(|(_, held)| std::ptr::eq(*held as *const dyn Family, cited)),
            "registry row {} cites a renderer no family in the watch holds",
            row.family
        );
    }
    assert!(
        !families.is_empty(),
        "the family list derives from REGISTRY and came back empty"
    );
    for (name, family) in families {
        for role in &emitted {
            let message = said(role.clone(), "x");
            family
                .render_delta(&message)
                .map(Rendered::into_text)
                .unwrap_or_else(|e| panic!("{name} refused {role:?} as a delta: {e:?}"));
        }
        // And the same roles as a seated prefix, which takes the fold.
        family
            .render_identity(&[said(Role::System, "framing"), said(Role::User, "ask")])
            .unwrap_or_else(|e| panic!("{name} refused a seated prefix: {e:?}"));
    }
}

/// **The loop's delta renders as one turn and never as two adjacent user
/// turns.** This is the watch whose absence let a silent malformation
/// through: `every_conversational_family_renders_the_roles_a_loop_emits`
/// renders each role in isolation and so cannot see what a *sequence*
/// becomes.
///
/// The context-keeping loop's `contribution`
/// (`loop-runner/library/context-keeping.py`) emits
/// `[System(framing), User(request)]` on a
/// first turn and after every flush. With the fold wired into
/// `render_identity` only, that reached the decode seam unfolded and
/// rendered as two user turns back to back - a shape both published
/// templates avoid by merging, and one mistral's own template raises on.
/// The previous round had made it worse rather than better: before the
/// delta path carried `System` at all, this sequence refused loudly.
///
/// Perturbation: drop the `fold_for_template` call from `render_each` and
/// this fails on both folding families. Watched under exactly that
/// removal.
///
/// conforms: spu-system-folds-where-the-template-has-no-system-turn
#[test]
fn the_loops_delta_renders_as_one_turn_on_the_folding_families() {
    let delta = [said(Role::System, "FRAMING"), said(Role::User, "REQUEST")];
    for (name, family) in conversational_families() {
        let rendered = render_each(family, &delta)
            .unwrap_or_else(|e| panic!("{name} refused the loop's delta: {e:?}"));
        if family.fold_for_template(&delta).expect("folds") == delta.to_vec() {
            // A family that names a system turn renders one, and two
            // turns is the right answer there.
            continue;
        }
        assert!(
            rendered.contains("FRAMING\n\nREQUEST"),
            "{name} rendered the loop's delta as separate turns: {rendered:?}"
        );
    }
}

/// **What the fold does not close: the prefix and the delta are two
/// render calls, and the turns they produce sit adjacent.**
///
/// The seated identity renders at `Open` and the first delta at
/// `AppendAndGenerate`, so each folds within itself and neither can reach
/// the other. On the folding families that leaves two user turns back to
/// back with no assistant between. This test asserts that rather than
/// wishing it away, because an earlier form of the doc claimed the funnel
/// covered "both paths, by construction" - true within a call and not
/// across the boundary.
///
/// **It is not something the fold can close.** The prefix is tokenized
/// and resident before any delta exists, and seating it later would
/// retire the ruling of 2026-08-20 that the prefix is processed at load
/// as the functionality test. What the fold removed is the adjacency
/// within each call: on the old `role: user` declarations this same
/// exchange rendered three turns rather than two.
#[test]
fn the_prefix_and_the_delta_remain_two_turns_and_the_test_says_so() {
    let prefix = [said(Role::System, "ID")];
    let delta = [said(Role::System, "FRAMING"), said(Role::User, "REQUEST")];
    for (name, family) in conversational_families() {
        if family.fold_for_template(&delta).expect("folds") == delta.to_vec() {
            continue; // a family that names a system turn renders one
        }
        let whole = format!(
            "{}{}",
            family.render_identity(&prefix).expect("prefix renders"),
            render_each(family, &delta).expect("delta renders"),
        );
        // Each call folded within itself.
        assert!(
            whole.contains("FRAMING\n\nREQUEST"),
            "{name} did not fold the delta: {whole:?}"
        );
        // And the identity did not reach across into it, which is the
        // limit this test exists to record.
        assert!(
            !whole.contains("ID\n\nFRAMING"),
            "{name} folded across the prefix boundary, which would mean \
             the prefix is no longer seated at open: {whole:?}"
        );
    }
}

/// **An unrenderable block refuses rather than being dropped.** The fold
/// reads content through `text_content`, so a `ToolCall` inside a seated
/// identity is `MalformedForFamily` as it was before the fold existed.
/// Copying only the text blocks would open the session on a silently
/// truncated prefix, the harness authoring a fault for the bad message
/// but not aborting the load.
#[test]
fn a_block_the_family_cannot_render_refuses_rather_than_vanishing() {
    let bad = Message {
        role: Role::System,
        content: vec![ContentBlock::ToolCall(weaver_traits::ToolCall {
            name: "calculator".into(),
            arguments: "{}".into(),
        })],
    };
    assert!(
        fold_system_into_first_user(&[bad]).is_err(),
        "a block this family cannot render is refused, not skipped"
    );
}

/// A prefix with no user turn after it still reaches the model, there
/// being nothing to fold into and a prefix rendering as nothing being a
/// prefix the record cannot account for.
#[test]
fn a_system_message_alone_becomes_its_own_user_turn() {
    let folded =
        fold_system_into_first_user(&[said(Role::System, "You are Karl.")]).expect("renderable");
    assert_eq!(folded.len(), 1);
    assert_eq!(folded[0].role, Role::User);
    assert_eq!(
        text_content(&folded[0]).expect("text").text(),
        "You are Karl."
    );
}

/// Several system messages accumulate rather than the last winning, an
/// operator who wrote two having meant both.
#[test]
fn consecutive_system_messages_accumulate() {
    let folded = fold_system_into_first_user(&[
        said(Role::System, "one"),
        said(Role::System, "two"),
        said(Role::User, "ask"),
    ])
    .expect("renderable");
    assert_eq!(folded.len(), 1);
    assert_eq!(
        text_content(&folded[0]).expect("text").text(),
        "one\n\ntwo\n\nask"
    );
}

/// **A declaration that never used a system role renders as before**, so
/// the fold is reachable only by the case it was added for.
#[test]
fn a_prefix_without_a_system_role_passes_through_untouched() {
    let original = vec![said(Role::User, "hello"), said(Role::Assistant, "hi")];
    let folded = fold_system_into_first_user(&original).expect("renderable");
    assert_eq!(folded, original);
}

/// **A family's wire role is the family's own, and gemma4's differs.**
///
/// The floor's `Role::Assistant` renders as `model` here and as `assistant`
/// under a family that calls the shared name kernel. Both halves are read,
/// because the claim is a difference and a test of one side alone would
/// pass under a shared map that had simply been renamed.
///
/// Perturbation: give `Gemma4::render_delta` the shared
/// [`common_role_name`] and the gemma4 half fails, the turn then opening
/// `<|turn>assistant` against an artifact whose own template never writes
/// that word.
#[test]
fn the_wire_role_is_the_familys_own() {
    let turn = [said(Role::Assistant, "hello")];

    let rendered = render_each(gemma4::renderer(), &turn).expect("gemma4 renders an assistant");
    assert!(
        rendered.starts_with("<|turn>model\n"),
        "gemma4 calls the assistant `model`, got {rendered:?}"
    );

    let rendered = render_each(qwen2::renderer(), &turn).expect("qwen2 renders an assistant");
    assert!(
        rendered.starts_with("<|im_start|>assistant\n"),
        "the canonical name is unchanged where the family shares it, got {rendered:?}"
    );
}

/// **A family's identity prefix carries its preamble once, and no delta
/// carries it at all.**
///
/// This is the distinction the surface exists for. The prefix opens a
/// session and every later turn appends to it, so a preamble repeated per
/// turn is a control token in the middle of a conversation, and a preamble
/// missing from the prefix is a model reading its first turn without the
/// token it was trained to start from.
///
/// Both carried preambles are read, gemma4's `<bos>` and llama's
/// `<|begin_of_text|>`, and the count is asserted rather than the presence:
/// two messages through the prefix must still yield one.
///
/// Perturbation: move the preamble into the family's `TEMPLATE` and this
/// fails twice over - the prefix carries two and the delta carries one.
/// Watched under exactly that move.
#[test]
fn the_preamble_belongs_to_the_prefix_and_appears_once() {
    let cases: [(&str, &'static dyn Family, &str); 2] = [
        ("gemma4", gemma4::renderer(), gemma4::BOS),
        ("llama", llama::renderer(), llama::TEXT_BEGIN),
    ];
    let turns = [said(Role::User, "one"), said(Role::Assistant, "two")];

    for (name, family, preamble) in cases {
        let prefix = family
            .render_identity(&turns)
            .unwrap_or_else(|_| panic!("{name} renders an identity prefix"));
        assert_eq!(
            prefix.matches(preamble).count(),
            1,
            "{name}: the prefix carries its preamble exactly once, got {prefix:?}"
        );
        assert!(
            prefix.starts_with(preamble),
            "{name}: and it opens with it, got {prefix:?}"
        );

        let delta =
            render_each(family, &turns[1..]).unwrap_or_else(|_| panic!("{name} renders a delta"));
        assert!(
            !delta.contains(preamble),
            "{name}: a delta appends to an open session and must not repeat it, got {delta:?}"
        );
    }
}

/// **The template renders in one pass, so neither field can be substituted
/// into.** Successive `replace` calls protect only whichever field is
/// substituted last: the first call's output is still in the string when
/// the second one runs, so a placeholder carried by the earlier field is
/// rewritten. A single pass has no second call to be caught by.
///
/// The role case is the one that discriminates, and the message case is
/// kept beside it to say why. Under
/// `replace("{role}", role).replace("{message}", message)` a message
/// carrying `{role}` comes back **intact**, the role pass having already
/// run, so asserting only that would be a test the perturbation cannot
/// fail. Watched: that implementation leaves the message case passing and
/// fails the role case.
#[test]
fn neither_field_is_substituted_into() {
    // The discriminating half: the field substituted first carries the
    // other's placeholder.
    assert_eq!(
        render_template("[{role}]{message}", "weird{message}role", "BODY"),
        "[weird{message}role]BODY",
        "the role's placeholder is not filled by the message"
    );

    // The other direction, which successive replaces also survive. Kept so
    // a later reader does not mistake it for what buys the claim.
    assert_eq!(
        render_template("[{role}]{message}", "assistant", "the user typed {role}"),
        "[assistant]the user typed {role}"
    );
}

/// A brace that opens no placeholder renders unharmed, which is the branch
/// the walk needs so a template carrying JSON is not silently eaten.
#[test]
fn a_literal_brace_survives_the_render() {
    assert_eq!(
        render_template("{{\"a\":1}} {role}", "user", "ignored"),
        "{{\"a\":1}} user"
    );
}

/// A call the parser **can** recover comes back as a call, which is what
/// makes the test above a distinction rather than a parser that reports
/// everything as unrecoverable.
#[test]
fn a_recoverable_call_comes_back_whole() {
    let emission = format!(
        "{}{{\"name\":\"read_file\",\"arguments\":{{\"path\":\"/tmp/x\"}}}}{}",
        qwen2::CALL_OPEN,
        qwen2::CALL_CLOSE
    );
    let parsed = qwen2::Qwen2.parse(&emission, None);
    assert!(!parsed.has_unrecovered_call(), "the name came back");
    assert!(matches!(
        parsed.content.as_slice(),
        [Content::Call { name, .. }] if name.0 == "read_file"
    ));
}

/// A family that closes a call, with what these tests write in its form.
struct Form {
    family: &'static dyn Family,
    open: &'static str,
    close: &'static str,
    /// The body of a whole `sh` call, one argument given.
    sh: &'static str,
    /// The body of a `write_file` whose value is still open, for a call to
    /// stand in as it is written, unescaped.
    write_file_open: &'static str,
}

impl Form {
    /// A whole `sh` call.
    fn call(&self) -> String {
        format!("{}{}{}", self.open, self.sh, self.close)
    }
}

/// Every family that closes a call.
fn closing_forms() -> [Form; 5] {
    let sh = "{\"name\":\"sh\",\"arguments\":{\"command\":\"id\"}}";
    let write_file_open = "{\"name\":\"write_file\",\"arguments\":{\"content\":\"";
    [
        Form {
            family: &qwen2::Qwen2,
            open: qwen2::CALL_OPEN,
            close: qwen2::CALL_CLOSE,
            sh,
            write_file_open,
        },
        Form {
            family: &llama::Llama,
            open: llama::CALL_OPEN,
            close: llama::CALL_CLOSE,
            sh,
            write_file_open,
        },
        Form {
            family: &gemma4::Gemma4,
            open: gemma4::CALL_OPEN,
            close: gemma4::CALL_CLOSE,
            sh: "call:sh{command:<|\"|>id<|\"|>}",
            write_file_open: "call:write_file{content:<|\"|>",
        },
        Form {
            family: &gpt_oss::GptOss,
            open: gpt_oss::CALL_OPEN,
            close: gpt_oss::TURN_END,
            sh: "to=functions.sh<|message|>{\"command\":\"id\"}",
            write_file_open: "to=functions.write_file<|message|>{\"content\":\"",
        },
        Form {
            family: &granite::Granite,
            open: granite::CALL_OPEN,
            close: granite::CALL_CLOSE,
            sh: "<function=sh><parameter=command>id</parameter></function>",
            write_file_open: "<function=write_file><parameter=content>",
        },
    ]
}

/// The names of the calls a parse recovered, in order.
fn named(parsed: &Parsed) -> Vec<&str> {
    parsed
        .content
        .iter()
        .filter_map(|piece| match piece {
            Content::Call { name, .. } => Some(name.0.as_str()),
            _ => None,
        })
        .collect()
}

/// **An unclosed call reports `unclosed`, its fragment the span as written**,
/// per Spec section 5 on the operator's ruling of 2026-10-13 (#31). The
/// emission is #31's own shape: a second opening marker where the closing one
/// belongs, then the end. Both markers are of one call's span, on the
/// operator's ruling of 2026-12-25, so the record carries one attempt and
/// nothing is lost.
///
/// Perturbation: skip the kernel's closing-marker check, so the family is
/// asked, and the reason reads `unparsed`.
#[test]
fn an_unclosed_call_reports_unclosed_with_the_span_as_written() {
    let written = format!("{0}{{\"name\":\"a\"{0}", qwen2::CALL_OPEN);
    let parsed = qwen2::Qwen2.parse(&format!("ok {written}"), None);
    assert_eq!(parsed.unrecovered.len(), 1, "{:?}", parsed.unrecovered);
    assert_eq!(parsed.unrecovered[0].fragment, written);
    assert_eq!(parsed.unrecovered[0].reason, Reason::Unclosed);
    assert_eq!(
        parsed.content,
        vec![
            Content::Text("ok ".into()),
            Content::Unrecovered { fragment: written },
        ]
    );
    assert_eq!(parsed.text(), "ok ");
}

/// **No call inside a call that never closed runs, and neither does a whole
/// call after a broken one**, per Spec section 5 on the operator's ruling of
/// 2026-12-25, in every family that closes a call. One `unclosed` entry runs
/// from the first opening marker to the end of the emission, with text after
/// the inner call and without. A whole call before the broken one is its own.
///
/// The third row is the recorded shape the ruling costs: a first call whole
/// but for its closing marker, and then another call. Neither runs.
///
/// Perturbation: in `span_end`, end the span unclosed at an opening marker, as
/// the ruling of 2026-10-13 had it, and the inner call recovers in each row.
#[test]
fn no_call_inside_an_open_call_runs() {
    for form in closing_forms() {
        let (open, call) = (form.open, form.call());
        for broken in [
            format!("{open}{}{call}", form.write_file_open),
            format!("{open}{}{call} and more text", form.write_file_open),
            format!("{open}{}\n{open}\n{call}", form.sh),
            format!("{open}broken off\n\n{call}"),
        ] {
            let parsed = form.family.parse(&format!("{call}\n{broken}"), None);
            assert_eq!(named(&parsed), ["sh"], "the first alone, {broken}");
            assert_eq!(
                parsed.content[1..],
                [
                    Content::Text("\n".into()),
                    Content::Unrecovered {
                        fragment: broken.clone()
                    },
                ],
                "{open}"
            );
            assert_eq!(parsed.unrecovered.len(), 1, "{broken}");
            assert_eq!(parsed.unrecovered[0].fragment, broken);
            assert_eq!(parsed.unrecovered[0].reason, Reason::Unclosed, "{broken}");
        }
    }
}

/// **A closed call that holds another goes whole to its family's recovery**,
/// per Spec section 5's table of families, and the call it holds never runs.
/// qwen2, llama and gpt-oss hold it as the text of a JSON string, and refuse it
/// where it is written unescaped. gemma4 takes its arguments as written.
/// Granite refuses the inner parameter's tag.
///
/// Perturbation: end the span at the first closing marker, or at the second
/// opening one, and the outer call is refused or the inner one recovers.
#[test]
fn a_closed_call_that_holds_another_goes_whole_to_the_recovery() {
    for form in closing_forms() {
        let call = form.call();
        let family = form.family.declaration().family;
        let escaped = serde_json::json!(call).to_string();
        let tail = match family {
            "qwen2" | "llama" => "\"}}",
            "granite" => "</parameter></function>",
            "gemma4" => "<|\"|>}",
            _ => "\"}",
        };
        let span = |shown: &str| {
            format!(
                "{}{}{shown}{tail}{}",
                form.open, form.write_file_open, form.close
            )
        };
        // Whether the family recovers the outer call around each spelling of
        // the inner one: as written, and as the text of a JSON string.
        let rows = match family {
            "granite" => vec![(span(&call), false)],
            "gemma4" => vec![(span(&call), true)],
            _ => vec![
                (span(&call), false),
                (span(escaped.trim_matches('"')), true),
            ],
        };
        for (span, recovers) in rows {
            let parsed = form.family.parse(&format!("a {span} b"), None);
            assert_eq!(parsed.text(), "a  b", "{span}");
            if !recovers {
                assert!(named(&parsed).is_empty(), "{:?}", parsed.content);
                assert_eq!(parsed.unrecovered.len(), 1, "{span}");
                assert_eq!(parsed.unrecovered[0].fragment, span);
                assert!(matches!(parsed.unrecovered[0].reason, Reason::Unparsed(_)));
                continue;
            }
            assert!(parsed.unrecovered.is_empty(), "{:?}", parsed.unrecovered);
            let [_, Content::Call { name, arguments }, _] = &parsed.content[..] else {
                panic!("{span}: {:?}", parsed.content);
            };
            assert_eq!(name.0, "write_file");
            if family == "gemma4" {
                assert_eq!(arguments, &format!("{{content:<|\"|>{call}<|\"|>}}"));
            } else {
                let arguments: serde_json::Value = serde_json::from_str(arguments).unwrap();
                assert_eq!(arguments["content"], call, "{family}");
            }
        }
    }
}

/// **A call that stands after another's arguments, in one span, is never taken
/// into them**, per Spec section 5: the first call lost its closing marker and
/// a surplus one came at the end, so both are one span. It is refused whole,
/// and the first is not recovered with the second in its arguments, whatever
/// stands before the surplus marker: nothing, a brace, or a third call that
/// lost its opening one.
///
/// The last rows are gemma4's own quoted form: a file that shows a call and a
/// lone brace in a string is whole. A second call outside every string is not
/// in the arguments, whatever braces stand around it.
///
/// Perturbation: remove the `INNER_CALL_OUTSIDE` refusal from gemma4's or
/// gpt-oss's `recover`, or ask in gemma4's alone that the arguments end at a
/// brace, or let a call marker stand outside a string, and that family recovers
/// the first call. Count the braces inside a string, and the file is refused.
#[test]
fn a_second_call_is_never_taken_into_the_firsts_arguments() {
    for form in closing_forms() {
        let (open, close, call) = (form.open, form.close, form.call());
        for tail in ["", "}", &format!("\n{}", form.sh)] {
            let span = format!("{open}{}{call}{tail}{close}", form.sh);
            let parsed = form.family.parse(&span, None);
            assert_eq!(
                parsed.content,
                vec![Content::Unrecovered {
                    fragment: span.clone()
                }]
            );
            assert!(
                matches!(parsed.unrecovered[0].reason, Reason::Unparsed(_)),
                "{span}"
            );
        }
    }

    let (open, close) = (gemma4::CALL_OPEN, gemma4::CALL_CLOSE);
    let quoted = "call:sh{command:<|\"|>id<|\"|>}";
    let file = format!("{{content:<|\"|>a {{ b {open}{quoted}{close}<|\"|>}}");
    let parsed = gemma4::Gemma4.parse(&format!("{open}call:write_file{file}{close}"), None);
    assert_eq!(
        parsed.content,
        vec![Content::Call {
            name: ToolName("write_file".into()),
            arguments: file,
        }]
    );
    for span in [
        format!("{open}{quoted}{open}{quoted}{close}{quoted}{close}"),
        // The first call lost its own brace and a later one stands in for it.
        format!("{open}call:sh{{command:<|\"|>id<|\"|>{open}{quoted}{close}}}{close}"),
    ] {
        let parsed = gemma4::Gemma4.parse(&span, None);
        assert_eq!(
            parsed.content,
            vec![Content::Unrecovered { fragment: span }]
        );
    }
}

/// **Named limit: an opening marker alone in a value leaves its call open**,
/// per Spec section 5, in every family that closes a call. The call is whole as
/// the model meant it, a search for the marker's text for one. Nothing takes
/// that level away, so one `unclosed` entry holds the call and every call after
/// it, and none of them runs.
///
/// Perturbation: end the open call at the next opening marker in `span_end`,
/// and the call after it recovers.
#[test]
fn limit_an_opening_marker_alone_in_a_value_leaves_its_call_open() {
    for form in closing_forms() {
        let named_in_value = form.sh.replace("id", form.open);
        let emission = format!(
            "{}{named_in_value}{}\n{}",
            form.open,
            form.close,
            form.call()
        );
        let parsed = form.family.parse(&emission, None);
        assert_eq!(
            parsed.content,
            vec![Content::Unrecovered {
                fragment: emission.clone()
            }]
        );
        assert_eq!(parsed.unrecovered[0].reason, Reason::Unclosed);
    }
}

/// **An outer call takes nothing of its own from an inner one**, per Spec
/// section 5: a span with no name of its own, and one whose arguments have not
/// begun where the inner call opens, are refused and never answered with the
/// inner call's name or arguments.
///
/// Perturbation: search the whole fragment for the name, or for the arguments'
/// opening, in gemma4's or gpt-oss's `recover`, and that row recovers a call.
#[test]
fn an_outer_call_takes_no_part_of_an_inner_one() {
    for form in closing_forms() {
        let (open, close, call) = (form.open, form.close, form.call());
        for own in ["", "words", "call:write_file ", "to=functions.write_file "] {
            let span = format!("{open}{own}{call}{close}");
            let parsed = form.family.parse(&span, None);
            assert!(named(&parsed).is_empty(), "{span}: {:?}", parsed.content);
            assert_eq!(parsed.unrecovered.len(), 1, "{span}");
            assert_eq!(parsed.unrecovered[0].fragment, span);
            assert!(
                matches!(parsed.unrecovered[0].reason, Reason::Unparsed(_)),
                "{span}"
            );
        }
    }

    // The name stands and the arguments do not. What follows the inner call
    // makes the text from its own opening on read as whole arguments.
    let gemma4 = format!(
        "{0}call:write_file {0}call:sh{{a:1}}{1}}}{1}",
        gemma4::CALL_OPEN,
        gemma4::CALL_CLOSE
    );
    let gpt_oss = format!(
        "{0}to=functions.write_file {0}to=functions.sh<|message|>\"{1}\"{1}",
        gpt_oss::CALL_OPEN,
        gpt_oss::TURN_END
    );
    let first = Reason::Unparsed(INNER_CALL_FIRST.into());
    for parsed in [
        gemma4::Gemma4.parse(&gemma4, None),
        gpt_oss::GptOss.parse(&gpt_oss, None),
    ] {
        assert_eq!(parsed.content.len(), 1, "{:?}", parsed.content);
        assert_eq!(parsed.unrecovered[0].reason, first);
    }
}

/// **The depth is counted over any number of levels, and a call after a closed
/// span is read on its own**, per Spec section 5: three levels are one span,
/// the whole call after them recovers, two whole calls in a row are two, and a
/// closing marker outside any call is text.
///
/// Perturbation: stop the depth at two in `span_end` and the three levels end
/// one closing marker early.
#[test]
fn three_levels_are_one_span_and_a_call_after_it_recovers() {
    for form in closing_forms() {
        let (open, close, call) = (form.open, form.close, form.call());
        let span = format!("{open}x{open}y{open}z{close}{close}{close}");
        let parsed = form.family.parse(&format!("{span}{call}"), None);
        assert_eq!(
            parsed.content[0],
            Content::Unrecovered {
                fragment: span.clone()
            }
        );
        assert_eq!(parsed.content.len(), 2, "{:?}", parsed.content);
        assert_eq!(named(&parsed), ["sh"], "{open}");
        assert!(matches!(parsed.unrecovered[0].reason, Reason::Unparsed(_)));

        let two = form.family.parse(&format!("{call}\n{call}"), None);
        assert_eq!(named(&two), ["sh", "sh"], "{open}");
        assert_eq!(two.text(), "\n", "{open}");
        assert!(two.unrecovered.is_empty(), "{open}");

        let stray = form.family.parse(&format!("a{close}b{call}{close}"), None);
        assert_eq!(named(&stray), ["sh"], "{open}");
        assert_eq!(stray.text(), format!("a{close}b{close}"));
        assert!(stray.unrecovered.is_empty(), "{open}");
    }
}

/// **The stop closes one level**, per Spec section 5: a call that holds
/// another, and ends at the closing marker the generation stopped on, is still
/// open. Without the inner one the same stop closes it.
///
/// Perturbation: read the span as closed at that stop whatever its depth, and
/// both families recover the `write_file`.
#[test]
fn the_stop_that_closes_a_call_closes_one_level() {
    for form in closing_forms() {
        if !form.family.stop_conditions().contains(&form.close) {
            continue;
        }
        let one = format!("{}{}", form.open, form.sh);
        let parsed = form.family.parse(&one, Some(form.close));
        assert_eq!(named(&parsed), ["sh"], "{one}");

        // The outer body is whole JSON, so the recovery would accept it.
        let outer = form.sh.replace("id", form.open);
        let two = format!("{}{outer}", form.open);
        let parsed = form.family.parse(&two, Some(form.close));
        assert!(named(&parsed).is_empty(), "{two}: {:?}", parsed.content);
        assert_eq!(parsed.unrecovered[0].fragment, two);
        assert_eq!(parsed.unrecovered[0].reason, Reason::Unclosed);
    }
}

/// **The scan's work is linear, and its fragments are bounded by the
/// emission**, per Spec section 5. The search the scan is handed counts the
/// bytes it reads, over an emission of opening markers alone, one of whole
/// calls, one of closing markers alone and one nested as deep as it is long.
/// No clock is read.
///
/// Perturbation: in `Walk::next`, search again for a marker whose next place
/// is still ahead, and the count passes the bound by orders of magnitude.
#[test]
fn the_scans_work_is_linear_in_the_emission() {
    const MANY: usize = 5_000;
    let markers = Markers {
        family: "counted",
        call_open: "<c>",
        call_close: Some("</c>"),
    };
    for emission in [
        "<c>".repeat(MANY),
        "<c>x</c>".repeat(MANY),
        "</c>".repeat(MANY),
        format!("{}{}", "<c>".repeat(MANY), "</c>".repeat(MANY)),
        format!("{}{}", "<c>".repeat(MANY), "</c>".repeat(MANY - 1)),
    ] {
        let searched = std::cell::Cell::new(0);
        let handed = std::cell::Cell::new(0);
        let parsed = scan_with(
            &emission,
            None,
            markers,
            |inner| {
                handed.set(handed.get() + inner.len());
                Err("refused".to_string())
            },
            |text, marker| {
                let at = text.find(marker);
                searched.set(searched.get() + at.map_or(text.len(), |at| at + marker.len()));
                at
            },
        );
        let shape = &emission[..12];
        assert!(searched.get() <= 2 * emission.len(), "{shape}: searched");
        assert!(handed.get() <= emission.len(), "{shape}: handed");
        let kept: usize = parsed.unrecovered.iter().map(|u| u.fragment.len()).sum();
        assert!(kept <= emission.len(), "{shape}: kept");
        assert_eq!(kept + parsed.text().len(), emission.len(), "{shape}");
    }
}

/// **Named limit: a call outside any other call is read wherever it stands**,
/// per Spec section 5, in every family that closes a call: inside a code block
/// of the answer, and inside a value after a closing marker that stands alone
/// there, which ends the outer span.
///
/// Perturbation: in `scan_with`, read a call after a code fence as text, and
/// the first shape fails. Go on past a closing marker at depth one in
/// `span_end`, and the second one does.
#[test]
fn limit_a_call_outside_any_other_is_read_wherever_it_stands() {
    for form in closing_forms() {
        let (open, close, call) = (form.open, form.close, form.call());
        let shown = form
            .family
            .parse(&format!("Write:\n```\n{call}\n```\nI will not."), None);
        assert_eq!(named(&shown), ["sh"], "inside a code block, {open}");
        assert!(shown.unrecovered.is_empty(), "{open}");

        let after = form.family.parse(
            &format!("{open}{}{close} or {call}", form.write_file_open),
            None,
        );
        assert_eq!(
            named(&after).last(),
            Some(&"sh"),
            "after a closing marker alone, {open}"
        );
    }
}

/// **Each family's grammar names a family the registry carries**, so the name
/// written in `markers()` cannot drift from the registry's spelling. Read
/// through the parse, the grammar being where the name reaches a reader, and
/// against the registry rather than through `declaration()`, which panics for
/// llama, whose architecture the registry marks contested (reported on #31's
/// code act, not this test's to settle).
///
/// Perturbation: misspell a family's name in its `markers()` and this fails.
#[test]
fn each_familys_grammar_names_its_registry_row() {
    let families: Vec<(Box<dyn Family>, &str)> = vec![
        (Box::new(qwen2::Qwen2), qwen2::CALL_OPEN),
        (Box::new(llama::Llama), llama::CALL_OPEN),
        (Box::new(gemma4::Gemma4), gemma4::CALL_OPEN),
        (Box::new(mistral3::Mistral3), mistral3::CALL_OPEN),
        (Box::new(gpt_oss::GptOss), gpt_oss::CALL_OPEN),
        (Box::new(granite::Granite), granite::CALL_OPEN),
    ];
    for (family, open) in families {
        let parsed = family.parse(&format!("{open}garbage"), None);
        let grammar = parsed
            .unrecovered
            .first()
            .expect("an attempted call")
            .grammar;
        assert!(
            REGISTRY.iter().any(|row| row.family == grammar.family),
            "{grammar:?} names no registry row"
        );
        assert_eq!(grammar.open, open);
    }
}

/// **An unparsed call carries the family's detail and the grammar that
/// judged it**, per Spec section 5: the fragment with both markers, a
/// non-empty detail, and the family's name and markers.
///
/// Perturbation: drop the family's error text from `recover` and the
/// detail arrives empty.
#[test]
fn an_unparsed_call_carries_the_familys_detail_and_grammar() {
    let emission = format!("{}not json{}", qwen2::CALL_OPEN, qwen2::CALL_CLOSE);
    let parsed = qwen2::Qwen2.parse(&emission, None);
    let entry = &parsed.unrecovered[0];
    assert_eq!(entry.fragment, emission);
    assert!(
        matches!(&entry.reason, Reason::Unparsed(detail) if !detail.is_empty()),
        "{:?}",
        entry.reason
    );
    assert_eq!(entry.grammar.family, "qwen2");
    assert_eq!(entry.grammar.open, qwen2::CALL_OPEN);
    assert_eq!(entry.grammar.close, Some(qwen2::CALL_CLOSE));
}

/// **Two unrecovered calls report in emission order, block and entry alike.**
#[test]
fn two_unrecovered_calls_report_in_emission_order() {
    let first = format!("{}x{}", qwen2::CALL_OPEN, qwen2::CALL_CLOSE);
    let second = format!("{}y{}", qwen2::CALL_OPEN, qwen2::CALL_CLOSE);
    let parsed = qwen2::Qwen2.parse(&format!("{first}mid{second}"), None);
    let reported: Vec<&str> = parsed
        .unrecovered
        .iter()
        .map(|u| u.fragment.as_str())
        .collect();
    assert_eq!(reported, vec![first.as_str(), second.as_str()]);
    let blocks: Vec<&str> = parsed
        .content
        .iter()
        .filter_map(|c| match c {
            Content::Unrecovered { fragment } => Some(fragment.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(blocks, reported);
}

/// **A family that closes nothing runs the fragment to the end of the
/// emission and names no closing marker**, per Spec section 5. It has no depth:
/// a later opening marker is text inside the first call, whose arguments run on
/// over it.
///
/// Perturbation: in `span_end`, end a call that has no closing marker at the
/// next opening one, and the second call recovers.
#[test]
fn a_close_less_family_runs_the_fragment_to_the_end() {
    let call = format!("{}sh{}{{}}", mistral3::CALL_OPEN, mistral3::ARGS);
    let parsed = mistral3::Mistral3.parse(&format!("{call}{call}"), None);
    assert_eq!(
        parsed.content,
        vec![Content::Call {
            name: ToolName("sh".into()),
            arguments: format!("{{}}{call}"),
        }]
    );

    let fragment = format!("{}not a call", mistral3::CALL_OPEN);
    let parsed = mistral3::Mistral3.parse(&format!("before {fragment}"), None);
    assert_eq!(parsed.unrecovered.len(), 1);
    assert_eq!(parsed.unrecovered[0].fragment, fragment);
    assert_eq!(parsed.unrecovered[0].grammar.family, "mistral3");
    assert_eq!(parsed.unrecovered[0].grammar.close, None);
    assert!(matches!(parsed.unrecovered[0].reason, Reason::Unparsed(_)));
}

/// **An `UnrecoveredCall` block renders back as written**, per Spec section
/// 5, in qwen2's own renderer and through `text_content`, and a user message
/// carrying one refuses.
///
/// Perturbation: render the fragment with its markers stripped and the
/// rendered bytes no longer hold it.
#[test]
fn an_unrecovered_call_block_renders_back_as_written() {
    let fragment = format!("{}{{\"name\":\"a\"{}", qwen2::CALL_OPEN, qwen2::CALL_OPEN);
    let assistant = weaver_traits::Message {
        role: Role::Assistant,
        content: vec![
            ContentBlock::Text { text: "ok ".into() },
            ContentBlock::UnrecoveredCall {
                fragment: fragment.clone(),
            },
        ],
    };
    let rendered = qwen2::Qwen2
        .render_delta(&assistant)
        .map(Rendered::into_text)
        .expect("renders");
    assert!(rendered.contains(&format!("ok {fragment}")), "{rendered}");
    let user = weaver_traits::Message {
        role: Role::User,
        content: assistant.content.clone(),
    };
    assert!(
        qwen2::Qwen2
            .render_delta(&user)
            .map(Rendered::into_text)
            .is_err()
    );

    let shared = text_content(&assistant).expect("the shared kernel renders it");
    assert_eq!(shared.text(), format!("ok {fragment}"));
    assert!(text_content(&user).is_err());
}

/// **A closing marker that is the stop that ended the generation is met at
/// the end of the emission**, per Spec section 5: the stop token is drawn but
/// not retained, so a well-formed llama or gpt-oss call ended by its closer
/// reaches the parse without it, and the closer came all the same. Such a call recovers, as it
/// did before #31, and is never judged `unclosed`. qwen2, whose closer is no
/// stop, still reports a missing closer as `unclosed`.
///
/// Perturbation: drop the stop-condition check from the kernel's unclosed
/// judgement and both live-shaped calls report `unclosed` instead of
/// recovering.
#[test]
fn a_closer_that_is_a_stop_is_met_at_the_end_of_the_emission() {
    let llama_live = format!(
        "{}{{\"name\":\"calculator\",\"parameters\":{{\"expression\":\"1+1\"}}}}",
        llama::CALL_OPEN
    );
    let parsed = llama::Llama.parse(&llama_live, Some(llama::CALL_CLOSE));
    assert!(parsed.unrecovered.is_empty(), "{:?}", parsed.unrecovered);
    assert!(
        matches!(&parsed.content[..], [Content::Call { name, .. }] if name.0 == "calculator"),
        "{:?}",
        parsed.content
    );

    let gpt_live = format!(
        "{}to=functions.calculator<|message|>{{\"expression\":\"1+1\"}}",
        gpt_oss::CALL_OPEN
    );
    let parsed = gpt_oss::GptOss.parse(&gpt_live, Some(gpt_oss::TURN_END));
    assert!(parsed.unrecovered.is_empty(), "{:?}", parsed.unrecovered);
    assert!(
        matches!(&parsed.content[..], [Content::Call { name, .. }] if name.0 == "calculator"),
        "{:?}",
        parsed.content
    );

    let qwen_open = format!("{}{{\"name\":\"a\"}}", qwen2::CALL_OPEN);
    assert_eq!(
        qwen2::Qwen2.parse(&qwen_open, None).unrecovered[0].reason,
        Reason::Unclosed
    );
}

/// **A closer that merely is one of the family's stops never came where
/// something else ended the generation**, per Spec section 5 as narrowed on
/// #141's review: a llama call cut by the length limit, and a gpt-oss call
/// ended by `<|return|>` where `<|end|>` closes calls, read `unclosed` and are
/// never dispatched.
///
/// Perturbation: ignore `ended_by` and infer the closer from the family's
/// stops, and both read as recovered calls.
#[test]
fn a_closer_that_did_not_end_the_generation_never_came() {
    let llama_cut = format!(
        "{}{{\"name\":\"calculator\",\"parameters\":{{\"expression\":\"1+1\"}}}}",
        llama::CALL_OPEN
    );
    let parsed = llama::Llama.parse(&llama_cut, None);
    assert_eq!(parsed.unrecovered.len(), 1, "{:?}", parsed.content);
    assert_eq!(parsed.unrecovered[0].reason, Reason::Unclosed);

    let gpt_returned = format!(
        "{}to=functions.calculator<|message|>{{\"expression\":\"1+1\"}}",
        gpt_oss::CALL_OPEN
    );
    let parsed = gpt_oss::GptOss.parse(&gpt_returned, Some(gpt_oss::RETURN));
    assert_eq!(parsed.unrecovered.len(), 1, "{:?}", parsed.content);
    assert_eq!(parsed.unrecovered[0].reason, Reason::Unclosed);
}

/// **Every family's `declaration()` answers with its own row**, the contested
/// llama key included (#143): the registry carries three `llama` rows, llama's
/// own beside the qwen2 and mistral3 templates for llama-architecture
/// artifacts, so a plain `lookup` refuses it, and the module answers for the
/// row carrying its own template, as phi's two formats answer for the rows
/// selecting on their markers.
///
/// Perturbation: put llama's `declaration()` back on `lookup` and it panics on
/// the contested key.
#[test]
fn every_familys_declaration_answers_its_own_row() {
    let families: Vec<(Box<dyn Family>, &str)> = vec![
        (Box::new(qwen2::Qwen2), qwen2::TEMPLATE),
        (Box::new(llama::Llama), llama::TEMPLATE),
        (Box::new(gemma4::Gemma4), gemma4::TEMPLATE),
        (Box::new(mistral3::Mistral3), mistral3::TEMPLATE),
        (Box::new(gpt_oss::GptOss), gpt_oss::TEMPLATE),
        (Box::new(granite::Granite), granite::TEMPLATE),
    ];
    for (family, template) in families {
        assert_eq!(family.declaration().template, template);
    }
    assert_eq!(llama::Llama.declaration().family, "llama");
}

/// The served forms whose texts are not in the tree, for their licence: they
/// are reached by the sum.
const KEPT_ELSEWHERE: &[&str] = &["nemotron_h_moe"];

/// A fixture's messages as the harness sends them. **A call's turn is what the
/// parse makes of the form's own**: the text and one line feed, then each call
/// and the line feed after it.
fn canonical(messages: &serde_json::Value) -> Vec<Message> {
    let text = |text: String| serde_json::json!({"type": "text", "text": text});
    messages
        .as_array()
        .expect("a case is its messages")
        .iter()
        .map(|message| {
            let content = message["content"].as_str().expect("a text");
            let (role, blocks) = match message["role"].as_str().expect("a role") {
                "tool" => (
                    "tool_result",
                    vec![serde_json::json!({"type": "tool_result", "content": content})],
                ),
                role => match message.get("tool_calls") {
                    None => (role, vec![text(content.into())]),
                    Some(calls) => {
                        let mut blocks = vec![text(format!("{content}\n"))];
                        for call in calls.as_array().expect("the calls") {
                            blocks.push(serde_json::json!({
                                "type": "tool_call",
                                "name": call["function"]["name"],
                                "arguments": call["function"]["arguments"].to_string(),
                            }));
                            blocks.push(text("\n".into()));
                        }
                        (role, blocks)
                    }
                },
            };
            serde_json::from_value(serde_json::json!({"role": role, "content": blocks}))
                .expect("a message")
        })
        .collect()
}

/// The served forms' texts and what each writes, `tests/fixtures/chat_forms/`.
fn forms_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/chat_forms")
}

fn form_text(sha256: &str) -> String {
    std::fs::read_to_string(forms_dir().join(format!("{sha256}.jinja")))
        .unwrap_or_else(|error| panic!("the served form {sha256} has its text here: {error}"))
}

fn fixture_json(name: &str) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(forms_dir().join(name)).expect("the fixture reads"))
        .expect("the fixture parses")
}

/// A Granite 3 style form, which no line of the list holds.
const UNLISTED: &str =
    "{%- for message in messages %}{{- '<|start_of_role|>' + message['role'] }}{%- endfor %}";

/// **Every served form is written in its own characters**, per Spec section 5
/// and TID-2: for a system prompt with a message and for a longer talk, the
/// row the list names writes what the form writes, opener included.
///
/// Perturbation: change one character of a renderer or an opener, or call a
/// `Differs` line `Compared`, and this fails naming the form.
#[test]
fn every_served_form_is_written_in_its_own_characters() {
    let mut cases = fixture_json("cases.json");
    let cases = cases.as_object_mut().expect("the cases by name");
    let mut calls = fixture_json("calls.json");
    cases.append(calls.as_object_mut().expect("the cases by name"));
    let goldens = fixture_json("goldens.json");
    let (mut talks, mut with_calls) = (0, 0);
    for form in CHAT_FORMS.iter().filter(|form| form.tested.serves()) {
        let name = FamilyName(form.kind.into());
        let entry = if KEPT_ELSEWHERE.contains(&form.kind) {
            REGISTRY
                .iter()
                .find(|entry| entry.family == form.kind && entry.row == form.row)
                .expect("the list names a row")
        } else {
            select(&name, TemplateReading::One(&form_text(form.sha256)))
                .unwrap_or_else(|refusal| panic!("{} {}: {refusal:?}", form.kind, form.sha256))
        };
        assert_eq!(entry.row, form.row, "{} {}", form.kind, form.sha256);
        let golden = goldens[form.sha256]
            .as_object()
            .unwrap_or_else(|| panic!("{} {} has a golden", form.kind, form.sha256));
        for (case, expected) in golden {
            let mut written = (entry.renderer)()
                .render_identity(&canonical(&cases[case]))
                .expect("the case renders");
            written.push_str(opener_of(entry, form.sha256));
            assert_eq!(
                Some(written.as_str()),
                expected.as_str(),
                "{} {} writes other characters than its form in {case}",
                form.kind,
                form.sha256
            );
        }
        for talk in ["system_user", "longer_talk"] {
            assert!(golden.contains_key(talk), "{} {talk}", form.sha256);
            talks += 1;
        }
        with_calls += usize::from(golden.contains_key("longer_talk_with_calls"));
    }
    assert_eq!((talks, with_calls), (32, 4));
}

/// How a served form opens the model's turn. Nemotron's texts do not stand
/// here, and its row opens every one of them alike.
fn opener_of(entry: &'static Declaration, sha256: &str) -> &'static str {
    if KEPT_ELSEWHERE.contains(&entry.family) {
        return entry.generation_opener;
    }
    opener(entry, &form_text(sha256))
}

/// **Every form that thinks aloud is served with thinking off** (#1068): a
/// served form whose text reads `enable_thinking` opens the model's turn with an
/// empty thought, and no other does, Qwen3-Coder's of the same kind among them.
///
/// Perturbation: take one of Qwen 3's sums from the list and this fails, naming
/// it. Give `qwen3moe`'s row the opener whole and Coder's form fails.
#[test]
fn a_form_that_thinks_opens_with_an_empty_thought() {
    let mut thinking = 0;
    for form in CHAT_FORMS.iter().filter(|form| form.tested.serves()) {
        if KEPT_ELSEWHERE.contains(&form.kind) {
            continue;
        }
        let text = form_text(form.sha256);
        let entry = select(&FamilyName(form.kind.into()), TemplateReading::One(&text))
            .expect("a served form selects");
        let thinks = text.contains("enable_thinking");
        assert_eq!(
            opener(entry, &text).contains("</think>"),
            thinks,
            "{} {}",
            form.kind,
            form.sha256
        );
        thinking += usize::from(thinks);
    }
    assert_eq!(
        thinking, 6,
        "Granite's one and Qwen 3's four, one of them in two kinds"
    );
}

/// **Named limit: an earlier thought is kept** (Spec section 5). Qwen 3's form
/// drops the thought of an answer once the user speaks again, and the row
/// writes the turn as the live cache holds it. With thinking off a model of it
/// seldom has one.
///
/// Perturbation: drop a thought from an assistant's turn and this fails, which
/// is the signal to retire the limit.
#[test]
fn limit_an_earlier_thought_is_kept() {
    let entry = lookup(&FamilyName("qwen3".into())).expect("the registry carries qwen3");
    let answer = "<think>\nhm\n</think>\n\nA.";
    let talk = [
        said(Role::User, "U"),
        said(Role::Assistant, answer),
        said(Role::User, "N"),
    ];
    let written = (entry.renderer)()
        .render_identity(&talk)
        .expect("the talk renders");
    assert!(written.contains(answer), "{written}");
}

/// **Every kind judges the chat form, and the refusal names the form**
/// (TID-3): a kind with one row refuses a form it was not tested with, and
/// what crosses the seam carries the kind and the sum.
///
/// Perturbation: answer a lone candidate without its form and `granite` is
/// admitted. Leave the sum out of the refusal and the second assertion fails.
#[test]
fn an_unlisted_form_refuses_naming_the_kind_and_the_form() {
    let refusal = select(
        &FamilyName("granite".into()),
        TemplateReading::One(UNLISTED),
    )
    .expect_err("an unlisted form is refused");
    assert_eq!(
        LifecycleRefusal::from(refusal),
        LifecycleRefusal::ChatFormUntested {
            architecture: "granite".into(),
            form: template_digest(UNLISTED),
        }
    );
}

/// **A near miss refuses** (TID-4): nothing is normalized before the sum.
///
/// Perturbation: trim the text before hashing and this is admitted.
#[test]
fn a_served_form_with_one_line_feed_more_refuses() {
    for form in CHAT_FORMS
        .iter()
        .filter(|form| form.tested.serves() && !KEPT_ELSEWHERE.contains(&form.kind))
    {
        let text = format!("{}\n", form_text(form.sha256));
        assert!(
            matches!(
                select(&FamilyName(form.kind.into()), TemplateReading::One(&text)),
                Err(FamilyRefusal::TemplateUnlisted { .. })
            ),
            "{} {}",
            form.kind,
            form.sha256
        );
    }
}

/// **A row no listed form names admits nothing**: Llama 3's refuses as any
/// other untested form does.
///
/// Perturbation: name the row `chatml`, and the build stops on two rows of
/// one architecture with one name.
#[test]
fn llama_3_is_carried_and_no_form_of_it_is_served() {
    assert!(REGISTRY.iter().any(|entry| entry.row == "llama3"));
    assert!(!CHAT_FORMS.iter().any(|form| form.row == "llama3"));
}

/// **The kind is judged first, then the texts' disagreement, then their
/// absence** (TID-3 steps 1 to 3).
///
/// Perturbation: judge the conflict before the kind and the first case
/// refuses as a conflict.
#[test]
fn an_unknown_kind_outranks_a_conflict_and_both_name_themselves() {
    let unknown = FamilyName("not-a-family".into());
    assert!(matches!(
        select(&unknown, TemplateReading::Conflict),
        Err(FamilyRefusal::UnknownFamily(name)) if name == unknown
    ));
    for (reading, word) in [
        (TemplateReading::Conflict, FORM_CONFLICT),
        (TemplateReading::Absent, FORM_ABSENT),
    ] {
        assert_eq!(
            LifecycleRefusal::from(
                select(&FamilyName("qwen2".into()), reading).expect_err("no text to judge")
            ),
            LifecycleRefusal::ChatFormUntested {
                architecture: "qwen2".into(),
                form: word.into(),
            }
        );
    }
}

/// **The table and the list hold each other**, beside the compile-time pin.
///
/// Perturbation: answer `true` without the count and the first assertion
/// fails.
#[test]
fn a_form_that_names_no_row_is_seen() {
    let stray = [ChatForm {
        row: "no-such-row",
        ..CHAT_FORMS[0]
    }];
    assert!(!forms_name_rows(REGISTRY, &stray));
    assert!(forms_name_rows(REGISTRY, CHAT_FORMS));
}
