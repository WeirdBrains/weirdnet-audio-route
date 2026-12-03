//! The routing graph: connections, refusals, cycles, order, latency and records.
use weirdnet_audio_route::*;

fn out(node: &str, name: &str) -> PortInfo {
    PortInfo::audio(node, name, Direction::Out, PortFormat::STEREO)
}

fn inp(node: &str, name: &str) -> PortInfo {
    PortInfo::audio(node, name, Direction::In, PortFormat::STEREO)
}

fn id(node: &str, name: &str) -> PortId {
    PortId::of(&NodeId::new(node), name)
}

/// Two drum machines, a monitor (a sink) and an effect with an input and an output.
fn studio() -> Graph {
    let mut g = Graph::new();
    for p in [
        out("dm1", "master"),
        out("dm1", "dry"),
        inp("dm1", "stream-in"),
        out("dm2", "master"),
        inp("dm2", "stream-in"),
        inp("monitor", "in-1"),
        inp("monitor", "in-2"),
        out("monitor", "mix"),
        inp("fx", "in"),
        out("fx", "out"),
    ] {
        g.add_port(p).unwrap();
    }
    g.set_sink(&NodeId::new("monitor"), true);
    g
}

#[test]
fn port_ids_are_stable_and_conventional() {
    let p = out("collab", "talkback-out");
    assert_eq!(p.id.as_str(), "collab/talkback-out");
    assert_eq!(p.id, PortId::of(&NodeId::new("collab"), "talkback-out"));
    let mut g = Graph::new();
    g.add_port(p.clone()).unwrap();
    assert_eq!(g.add_port(p), Err(RouteError::DuplicatePort(id("collab", "talkback-out"))));
}

#[test]
fn fan_out_and_fan_in_are_allowed() {
    let mut g = studio();
    let a = g.connect(&id("dm1", "master"), &id("monitor", "in-1"), ConnectOptions::default()).unwrap();
    let b = g.connect(&id("dm1", "master"), &id("dm2", "stream-in"), ConnectOptions::default()).unwrap();
    let c = g.connect(&id("dm2", "master"), &id("monitor", "in-1"), ConnectOptions { gain_db: -6.0, enabled: true }).unwrap();
    assert_eq!(g.outputs_of(&id("dm1", "master")).len(), 2);
    let ins: Vec<_> = g.inputs_of(&id("monitor", "in-1")).iter().map(|c| c.id.clone()).collect();
    assert_eq!(ins, [a.clone(), c.clone()], "summed in a fixed order");
    assert_eq!(g.connection(&c).unwrap().gain_db, -6.0);
    let _ = b;
    g.validate().unwrap();
}

#[test]
fn structural_refusals() {
    let mut g = studio();
    let o = ConnectOptions::default();
    assert_eq!(g.connect(&id("x", "y"), &id("monitor", "in-1"), o), Err(RouteError::UnknownPort(id("x", "y"))));
    assert_eq!(g.connect(&id("monitor", "in-1"), &id("dm1", "stream-in"), o), Err(RouteError::WrongDirection));
    assert_eq!(g.connect(&id("dm1", "master"), &id("dm1", "dry"), o), Err(RouteError::WrongDirection));
    g.add_port(PortInfo::audio("mic", "out", Direction::Out, PortFormat::MONO)).unwrap();
    assert_eq!(g.connect(&id("mic", "out"), &id("monitor", "in-2"), o), Err(RouteError::FormatMismatch));
    let mut ctl = out("ctl", "cc");
    ctl.kind = PortKind::Control;
    g.add_port(ctl).unwrap();
    assert_eq!(g.connect(&id("ctl", "cc"), &id("monitor", "in-2"), o), Err(RouteError::KindMismatch));
    g.connect(&id("dm1", "master"), &id("monitor", "in-1"), o).unwrap();
    assert_eq!(g.connect(&id("dm1", "master"), &id("monitor", "in-1"), o), Err(RouteError::Duplicate));
}

#[test]
fn sample_rates_must_agree_only_when_both_are_fixed() {
    let mut g = Graph::new();
    let fixed = |node: &str, dir, rate| PortInfo::audio(node, "p", dir, PortFormat { sample_rate: Some(rate), channels: 2 });
    g.add_port(fixed("a", Direction::Out, 48_000)).unwrap();
    g.add_port(fixed("b", Direction::In, 44_100)).unwrap();
    g.add_port(fixed("c", Direction::In, 48_000)).unwrap();
    g.add_port(inp("d", "p")).unwrap();
    let o = ConnectOptions::default();
    assert_eq!(g.connect(&id("a", "p"), &id("b", "p"), o), Err(RouteError::FormatMismatch));
    assert!(g.connect(&id("a", "p"), &id("c", "p"), o).is_ok());
    assert!(g.connect(&id("a", "p"), &id("d", "p"), o).is_ok(), "any rate fits");
}

#[test]
fn cycles_are_refused_but_a_sink_breaks_them() {
    let mut g = studio();
    let o = ConnectOptions::default();
    g.connect(&id("dm1", "master"), &id("fx", "in"), o).unwrap();
    g.connect(&id("fx", "out"), &id("dm2", "stream-in"), o).unwrap();
    assert_eq!(g.connect(&id("dm2", "master"), &id("dm1", "stream-in"), o), Err(RouteError::Cycle), "dm1 -> fx -> dm2 -> dm1");
    assert_eq!(g.connect(&id("fx", "out"), &id("fx", "in"), o), Err(RouteError::Cycle), "a node into itself");
    // through the monitor (a sink) there is no loop: its inputs do not feed its mix output
    g.connect(&id("dm2", "master"), &id("monitor", "in-1"), o).unwrap();
    g.connect(&id("monitor", "mix"), &id("dm1", "stream-in"), o).unwrap();
    g.validate().unwrap();
    // were the monitor not a sink, that would be a loop
    let mut h = g.clone();
    h.set_sink(&NodeId::new("monitor"), false);
    assert_eq!(h.validate(), Err(RouteError::Cycle));
}

#[test]
fn the_order_is_deterministic_and_respects_feeds() {
    let mut g = studio();
    let o = ConnectOptions::default();
    g.connect(&id("dm2", "master"), &id("fx", "in"), o).unwrap();
    g.connect(&id("fx", "out"), &id("dm1", "stream-in"), o).unwrap();
    g.connect(&id("dm1", "master"), &id("monitor", "in-1"), o).unwrap();
    let order: Vec<String> = g.order().unwrap().iter().map(|n| n.to_string()).collect();
    assert_eq!(order, ["dm2", "fx", "dm1", "monitor"]);
    let again: Vec<String> = g.clone().order().unwrap().iter().map(|n| n.to_string()).collect();
    assert_eq!(order, again);
}

#[test]
fn a_gate_is_asked_last_and_its_reason_kept() {
    let mut g = studio();
    let deny_monitor =
        |_: &PortInfo, to: &PortInfo| if to.node.as_str() == "monitor" { Err("needs the owner's consent".to_string()) } else { Ok(()) };
    let o = ConnectOptions::default();
    assert_eq!(
        g.connect_gated(&id("dm1", "master"), &id("monitor", "in-1"), o, &deny_monitor),
        Err(RouteError::Denied("needs the owner's consent".into()))
    );
    assert_eq!(g.connections().count(), 0);
    assert_eq!(g.connect_gated(&id("dm1", "master"), &id("dm1", "dry"), o, &deny_monitor), Err(RouteError::WrongDirection), "structure first");
    assert!(g.connect_gated(&id("dm1", "master"), &id("dm2", "stream-in"), o, &deny_monitor).is_ok());
}

#[test]
fn removing_a_port_removes_its_connections() {
    let mut g = studio();
    let o = ConnectOptions::default();
    let a = g.connect(&id("dm1", "master"), &id("monitor", "in-1"), o).unwrap();
    let b = g.connect(&id("dm2", "master"), &id("monitor", "in-1"), o).unwrap();
    assert_eq!(g.remove_port(&id("dm1", "master")).unwrap(), [a]);
    assert_eq!(g.connections().map(|c| &c.id).collect::<Vec<_>>(), [&b]);
    assert_eq!(g.disconnect(&b).unwrap().id, b);
    assert!(matches!(g.disconnect(&b), Err(RouteError::UnknownConnection(_))));
}

#[test]
fn updating_a_port_keeps_valid_connections_and_refuses_breaking_ones() {
    let mut g = studio();
    g.connect(&id("dm1", "master"), &id("monitor", "in-1"), ConnectOptions::default()).unwrap();
    let renamed = PortInfo { name: "Main".into(), ..out("dm1", "master") };
    g.update_port(renamed).unwrap();
    assert_eq!(g.port(&id("dm1", "master")).unwrap().name, "Main");
    let mono = PortInfo { format: PortFormat::MONO, ..out("dm1", "master") };
    assert_eq!(g.update_port(mono), Err(RouteError::FormatMismatch));
    assert_eq!(g.port(&id("dm1", "master")).unwrap().format, PortFormat::STEREO, "unchanged after a refusal");
}

#[test]
fn latency_at_an_input_takes_the_slowest_enabled_path() {
    let mut g = Graph::new();
    g.add_port(out("dm1", "tap").as_tap().with_latency(256, LatencyQuality::Measured, "loopback")).unwrap();
    g.add_port(out("dm2", "tap").as_tap().with_latency(512, LatencyQuality::Reported, "device buffer")).unwrap();
    g.add_port(inp("monitor", "in")).unwrap();
    g.set_sink(&NodeId::new("monitor"), true);
    let a = g.connect(&id("dm1", "tap"), &id("monitor", "in"), ConnectOptions::default()).unwrap();
    let b = g.connect(&id("dm2", "tap"), &id("monitor", "in"), ConnectOptions::default()).unwrap();
    assert_eq!(g.latency_at(&id("monitor", "in")), Some((512, LatencyQuality::Reported)));
    g.set_measured_delay(&a, Some(400)).unwrap();
    assert_eq!(g.latency_at(&id("monitor", "in")), Some((656, LatencyQuality::Measured)));
    g.set_connection(&a, 0.0, false).unwrap();
    g.set_connection(&b, 0.0, false).unwrap();
    assert_eq!(g.latency_at(&id("monitor", "in")), None);
    assert!(g.port(&id("dm1", "tap")).unwrap().tap);
}

#[test]
fn the_graph_round_trips_through_records() {
    let mut g = studio();
    let o = ConnectOptions::default();
    g.connect(&id("dm1", "master"), &id("monitor", "in-1"), o).unwrap();
    let c = g.connect(&id("monitor", "mix"), &id("dm2", "stream-in"), ConnectOptions { gain_db: -3.0, enabled: false }).unwrap();
    g.set_measured_delay(&c, Some(12)).unwrap();
    let recs = g.to_records();
    let json = serde_json::to_string(&recs).unwrap();
    let back = Graph::from_records(serde_json::from_str::<Vec<Record>>(&json).unwrap()).unwrap();
    assert_eq!(back.to_records(), recs);
    assert_eq!(back.order().unwrap(), g.order().unwrap());
    // ids keep counting after a restore
    let mut back = back;
    let next = back.connect(&id("dm2", "master"), &id("monitor", "in-2"), o).unwrap();
    assert!(g.connection(&next).is_none() && back.connections().count() == 3);
    assert_ne!(next, c);
}

#[test]
fn bad_records_are_refused() {
    let g = studio();
    let mut recs = g.to_records();
    recs.push(Record::Connection(Connection {
        id: ConnectionId("c9".into()),
        from: id("monitor", "in-1"),
        to: id("dm1", "stream-in"),
        gain_db: 0.0,
        enabled: true,
        measured_delay: None,
    }));
    assert_eq!(Graph::from_records(recs), Err(RouteError::WrongDirection));
    let mut cyc = studio();
    cyc.set_sink(&NodeId::new("monitor"), false);
    let mut recs = cyc.to_records();
    for (n, (f, t)) in [(id("monitor", "mix"), id("dm1", "stream-in")), (id("dm1", "master"), id("monitor", "in-1"))].into_iter().enumerate() {
        recs.push(Record::Connection(Connection {
            id: ConnectionId(format!("c{n}")),
            from: f,
            to: t,
            gain_db: 0.0,
            enabled: true,
            measured_delay: None,
        }));
    }
    assert_eq!(Graph::from_records(recs), Err(RouteError::Cycle));
}

struct Count(usize);
impl Executor for Count {
    fn apply(&mut self, graph: &Graph) -> Result<(), RouteError> {
        graph.validate()?;
        self.0 = graph.connections().filter(|c| c.enabled).count();
        Ok(())
    }
}

#[test]
fn an_executor_sees_the_graph() {
    let mut g = studio();
    g.connect(&id("dm1", "master"), &id("monitor", "in-1"), ConnectOptions::default()).unwrap();
    g.connect(&id("dm2", "master"), &id("monitor", "in-2"), ConnectOptions { gain_db: 0.0, enabled: false }).unwrap();
    let mut e = Count(0);
    e.apply(&g).unwrap();
    assert_eq!(e.0, 1);
}
