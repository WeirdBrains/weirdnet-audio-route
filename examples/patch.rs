//! A small patch: two drum machines into a monitor, the talkback ports, the processing order.
use weirdnet_audio_route::*;

fn main() {
    let mut g = Graph::new();
    let ports = [
        PortInfo::audio("drums-1", "master", Direction::Out, PortFormat::STEREO),
        PortInfo::audio("drums-2", "master", Direction::Out, PortFormat::STEREO),
        PortInfo::audio("collab", "talkback-out", Direction::Out, PortFormat::MONO),
        PortInfo::audio("monitor", "in-1", Direction::In, PortFormat::STEREO),
        PortInfo::audio("monitor", "in-2", Direction::In, PortFormat::STEREO),
        PortInfo::audio("monitor", "talkback-in", Direction::In, PortFormat::MONO),
    ];
    for p in ports {
        g.add_port(p).expect("port");
    }
    g.set_sink(&NodeId::new("monitor"), true);
    let consent = |from: &PortInfo, _: &PortInfo| if from.node.as_str() == "collab" { Err("the speaker has not agreed".to_string()) } else { Ok(()) };
    for (from, to) in [("drums-1/master", "monitor/in-1"), ("drums-2/master", "monitor/in-2"), ("collab/talkback-out", "monitor/talkback-in")] {
        match g.connect_gated(&PortId::new(from), &PortId::new(to), ConnectOptions::default(), &consent) {
            Ok(id) => println!("{from} -> {to}: {id}"),
            Err(e) => println!("{from} -> {to}: {e}"),
        }
    }
    println!("order: {:?}", g.order().expect("no cycle").iter().map(|n| n.to_string()).collect::<Vec<_>>());
}
