//! The side feed (`weaver-admin-operator-contract` section 8.5.6): a second feed
//! of the agent for its forks, each of its rules the agent's own feed's.

use super::*;

pub(super) fn side(agent: &str) -> feed::At<'_> {
    feed::At {
        agent,
        which: feed::Which::Side,
    }
}

pub(super) fn opening_v15(purpose: &str, agent: &str) -> String {
    format!(r#"{{"weaver_admin":{{"version":15,"purpose":"{purpose}","agent":"{agent}"}}}}"#)
}

/// A connection of `purpose` at version 15 and the instance its `open` names,
/// which stands beside the service's own.
fn opened(fx: &Fixture, purpose: &str) -> (Client, String) {
    let mut client = fx.client();
    client.send(&opening_v15(purpose, "a1"));
    let open = client.value();
    assert_eq!(open["open"]["version"], 15, "{open}");
    assert_eq!(open["open"]["beside"], INSTANCE, "{open}");
    let instance = open["open"]["instance"].as_str().unwrap().to_string();
    assert_ne!(instance, INSTANCE, "a number of its own");
    assert_eq!(instance.len(), 16);
    (client, instance)
}

/// The side intake standing, and the side feed's instance.
pub(super) fn side_intake(fx: &Fixture) -> (Client, String) {
    let (worker, instance) = opened(fx, "side-intake");
    eventually("the side run stands", || {
        fx.service.seen_at(side("a1")).intake
    });
    (worker, instance)
}

pub(super) fn side_from(fx: &Fixture, n: u64) -> (Client, String) {
    let (mut feed, instance) = opened(fx, "side-trace");
    feed.send(&format!(r#"{{"from":{{"n":{n}}}}}"#));
    (feed, instance)
}

/// **The transcript's lines of the side feed** (section 8.23): the opening,
/// the first line and one run, as a catcher meets them.
pub(super) fn transcript(fx: &Fixture, r: &mut Recorder) {
    let mut own = fx.client();
    own.send(&opening_v11("intake"));
    assert!(own.value().get("open").is_some());
    eventually("the own run stands", || fx.seen().intake);
    let mut w = fx.client();
    let line = opening_v15("side-intake", "a1");
    r.put("side intake", "root", &line);
    w.send(&line);
    r.answer("side intake", &mut w);
    let line = r#"{"kind":"load","seq":0}"#;
    r.put("side intake", "worker", line);
    w.send(line);
    drop(w);
    eventually("the side run ends", || {
        fx.service.seen_at(side("a1")).next == 5
    });
    let mut f = fx.client();
    r.ask("side feed", &mut f, &opening_v15("side-trace", "a1"));
    r.answer("side feed", &mut f);
    r.ask("side feed", &mut f, r#"{"from":{"n":1}}"#);
    for _ in 0..4 {
        r.answer("side feed", &mut f);
    }
}

/// **Two runs, two chains**: the side feed's line 1 names the agent's own
/// feed, its lines are its worker's alone, and the agent's own feed holds none
/// of them. A connection that opens again meets the same number and goes on
/// from the line it asks for, the fork over or not. Perturbation: give the side
/// intake the agent's own feed, and the own feed carries the side's lines.
#[test]
fn a_side_run_has_a_feed_of_its_own() {
    let fx = fixture("side-own");
    let mut worker = fx.intake();
    let (mut beside, instance) = side_intake(&fx);
    beside.send(r#"{"side":1}"#);
    worker.send(r#"{"own":1}"#);
    eventually("both lines are held", || {
        fx.seen().next == 4 && fx.service.seen_at(side("a1")).next == 4
    });
    let (mut feed, named) = side_from(&fx, 1);
    assert_eq!(named, instance);
    let first = feed.fed();
    assert_eq!(
        first,
        format!(
            r#"{{"n":1,"prev":"{}","feed":{{"agent":"a1","instance":"{instance}","beside":"{INSTANCE}"}}}}"#,
            "0".repeat(64)
        )
    );
    let run: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(run["prev"], hash(&first));
    assert!(run.get("run").is_some());
    let event: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(event["event"], serde_json::json!({"side":1}));

    let mut own = fx.feed_from(3);
    let event: Value = serde_json::from_str(&own.fed()).unwrap();
    assert_eq!(event["event"], serde_json::json!({"own":1}));

    drop(beside);
    drop(feed);
    let (mut again, named) = side_from(&fx, 4);
    assert_eq!(named, instance, "the fork over, the number stays");
    let end: Value = serde_json::from_str(&again.fed()).unwrap();
    assert_eq!(end["end"]["reason"], "closed");
    assert!(fx.seen().intake, "the agent's own run stands");
    // A second fork goes on in the same feed.
    let (_beside, named) = side_intake(&fx);
    assert_eq!(named, instance);
    assert_eq!(fx.service.seen_at(side("a1")).next, 6);
}

/// **A side connection may open before the first fork**: it reads `idle` with
/// `next` 1, and that fork's intake takes the number it was told.
/// Perturbation: draw a number at each opening, and the two differ.
#[test]
fn a_side_connection_before_the_first_fork_names_its_feed() {
    let fx = fixture("side-early");
    let (mut feed, instance) = side_from(&fx, 1);
    assert_eq!(feed.line(), r#"{"idle":{"next":1}}"#);
    let _worker = fx.intake();
    let (_beside, named) = side_intake(&fx);
    assert_eq!(named, instance);
    let first: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(first["feed"]["instance"], *instance);
}

/// **Root alone opens the side intake, at version 15, beside a run that
/// stands, one at a time.** Perturbations: drop the `no_run` refusal, and the
/// first opening is answered `open`; offer the purpose below version 15, and
/// the last one is.
#[test]
fn the_side_intake_is_judged() {
    let fx = fixture("side-judged");
    let refused = |opening: &str| {
        let mut client = fx.client();
        client.send(opening);
        let value = client.value();
        assert!(client.closed());
        value
    };
    let ask = opening_v15("side-intake", "a1");
    assert_eq!(word(&refused(&ask)), "no_run");
    let _worker = fx.intake();
    let _beside = side_intake(&fx);
    assert_eq!(word(&refused(&ask)), "busy");
    for purpose in ["side-intake", "side-trace"] {
        let value = refused(&ask.replace(":15", ":14").replace("side-intake", purpose));
        assert_eq!(word(&value), "purpose_unknown");
    }
    let other = nix::unistd::getuid().as_raw() + 1;
    let fx = fixture_with("side-not-root", |s| s.intake_uid = other);
    let mut client = fx.client();
    client.send(&ask);
    let value = client.value();
    assert_eq!(word(&value), "purpose_unknown");
    assert_eq!(
        value["refused"]["purposes"],
        serde_json::json!(["control", "trace", "log", "side-trace"])
    );
}

/// **The newest replaces the older within its own feed alone.** Perturbation:
/// keep one connection for both feeds, and the side's opening closes the
/// agent's own.
#[test]
fn the_two_connections_replace_nothing_of_each_other() {
    let fx = fixture("side-replaced");
    let mut own = fx.feed_from(1);
    let (mut older, _) = side_from(&fx, 1);
    let (mut newer, _) = side_from(&fx, 1);
    assert!(older.closed(), "the newer side connection closes the older");
    assert_eq!(newer.line(), r#"{"idle":{"next":1}}"#);
    assert_eq!(own.line(), r#"{"idle":{"next":1}}"#, "the own one stands");
}

/// **A side run that nobody takes holds up itself alone.** Perturbation: count
/// both feeds' bytes in one buffer, and the agent's own worker is held too.
#[test]
fn a_full_side_buffer_never_holds_the_real_run() {
    let fx = fixture_with("side-full", |s| {
        s.sizes = TEST_SIZES;
        s.ceiling = TEST_SIZES.default_ceiling;
    });
    let mut worker = fx.intake();
    let (mut beside, _) = side_intake(&fx);
    for i in 0..60 {
        beside.send(&padded(i, 1000));
    }
    assert_eq!(beside.line(), r#"{"hold":{}}"#);
    worker.send(r#"{"own":1}"#);
    eventually("the own line is kept", || fx.seen().next == 4);
    let _ = worker
        .stream
        .set_read_timeout(Some(Duration::from_millis(200)));
    assert!(
        worker.stream.read(&mut [0u8; 1]).is_err(),
        "the own worker is told nothing"
    );
}

/// **One setting for both feeds**: a change is written into each, and frees a
/// side run that is held. Perturbation: change the agent's own alone, and the
/// side run is sent no `go`.
#[test]
fn the_full_buffer_setting_is_the_agents() {
    let fx = fixture_with("side-setting", |s| {
        s.sizes = TEST_SIZES;
        s.ceiling = TEST_SIZES.default_ceiling;
    });
    let _worker = fx.intake();
    let (mut beside, _) = side_intake(&fx);
    for i in 0..60 {
        beside.send(&padded(i, 1000));
    }
    assert_eq!(beside.line(), r#"{"hold":{}}"#);
    let own = fx.seen().next;
    let answer = fx
        .service
        .trace_full("a1", Some(feed::OnFull::MarkGap), Some(40 * 1024));
    assert!(
        answer.contains(r#""on_full":"mark_gap","buffer":40960"#),
        "{answer}"
    );
    assert_eq!(beside.line(), r#"{"go":{}}"#);
    assert_eq!(fx.seen().next, own + 1, "the own feed has its line");
    drop(beside);
    eventually("the side run ends", || {
        !fx.service.seen_at(side("a1")).intake
    });
    let (_beside, _) = side_intake(&fx);
    let (mut feed, _) = side_from(&fx, 1);
    let mut lines = Vec::new();
    while lines
        .iter()
        .filter(|v: &&Value| v.get("run").is_some())
        .count()
        < 2
    {
        lines.push(serde_json::from_str::<Value>(&feed.fed()).unwrap());
    }
    assert!(lines.iter().any(|v| v["on_full"] == "mark_gap"));
    let run = &lines.last().unwrap()["run"];
    assert_eq!(run["on_full"], "mark_gap");
    assert_eq!(run["buffer"], 40960);
}

/// **The service's stop ends both runs and waits for both feeds.**
/// Perturbation: stop the agent's own alone, and the side run has no `end`.
#[test]
fn the_stop_ends_the_side_run_too() {
    let fx = fixture("side-stop");
    let _worker = fx.intake();
    let (mut beside, _) = side_intake(&fx);
    fx.service.stop_intakes();
    assert!(beside.closed());
    let mut own = fx.feed_from(1);
    for _ in 0..3 {
        own.fed();
    }
    own.send(r#"{"taken":{"n":3}}"#);
    eventually("the own lines are taken", || fx.seen().held_bytes == 0);
    assert!(
        !fx.service.drained_by(Duration::from_millis(100)),
        "the side feed's lines are waited for"
    );
    let (mut feed, _) = side_from(&fx, 3);
    let end: Value = serde_json::from_str(&feed.fed()).unwrap();
    assert_eq!(end["end"]["reason"], "stopping");
    feed.send(r#"{"taken":{"n":3}}"#);
    assert!(fx.service.drained_by(Duration::from_secs(5)));
}

/// **A name of no agent keeps no entry**, and either connection keeps it for
/// the other while it stands. Perturbation: look at the ending connection's
/// own feed alone, and the entry goes from under the one that stands.
#[test]
fn a_side_connection_of_no_agent_leaves_nothing() {
    let fx = fixture("side-stray");
    let mut own = fx.client();
    own.send(&opening_v15("trace", "a2"));
    assert!(own.value().get("open").is_some());
    own.send(r#"{"from":{"n":1}}"#);
    let mut feed = fx.client();
    feed.send(&opening_v15("side-trace", "a2"));
    assert!(feed.value().get("open").is_some());
    let stands = || fx.service.agents.lock().unwrap().contains_key("a2");
    drop(feed);
    eventually("the side socket is let go", || {
        !fx.service.seen_at(side("a2")).reader
    });
    assert!(stands(), "the own connection keeps the entry");
    assert_eq!(own.line(), r#"{"idle":{"next":1}}"#);
    drop(own);
    eventually("the name keeps no entry", || !stands());
}
