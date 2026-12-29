use diorama_model::{
    Arrange, Delta, Detail, Entity, Event, Kind, Relation, Request, Shape, SourceState, Status, Tally, World,
};

fn line(text: &str) -> Delta {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_world_can_be_written_as_lines_of_json() {
    let mut world = World::new();
    world.apply_all([
        line(r#"{"op":"kind","name":"host","shape":"hexagon","size":[2,1,2],"color":[0.2,0.3,0.4]}"#),
        line(r#"{"op":"put","key":"dc/rack1","kind":"rack"}"#),
        line(r#"{"op":"put","key":"dc/h1","kind":"host","name":"alpha","parent":"dc/rack1","status":"warn","load":0.5,"attrs":{"os":"linux"}}"#),
        line(r#"{"op":"link","from":"dc/h1","to":"dc/rack1","kind":"power"}"#),
    ]);
    let host = world.get("dc/h1").unwrap();
    assert_eq!((host.name.as_str(), host.status, host.load), ("alpha", Status::Warn, Some(0.5)));
    assert_eq!(host.attrs["os"], "linux");
    assert_eq!(world.get("dc/rack1").unwrap().status, Status::Unknown);
    assert_eq!(world.kind("host").shape, Shape::Hexagon);
    assert_eq!(world.kind("host").size, [2.0, 1.0, 2.0]);
    assert_eq!(world.relations().count(), 1);

    world.apply_all([
        line(r#"{"op":"unlink","from":"dc/h1","to":"dc/rack1","kind":"power"}"#),
        line(r#"{"op":"remove","key":"dc/h1"}"#),
    ]);
    assert_eq!(world.len(), 1);
    world.apply(line(r#"{"op":"clear","prefix":"dc/"}"#));
    assert!(world.is_empty());
}

#[test]
fn every_message_survives_the_wire() {
    let deltas = vec![
        Delta::Kind(Kind::new("pod").shape(Shape::Cylinder).group_by("namespace").plane(1).order(3).open_at(0.2)),
        Delta::Put(Entity::new("a/b", "pod").inside("a").status(Status::Progressing).load(0.25).attr("ip", "10.0.0.1")),
        Delta::remove("a/b"),
        Delta::Link(Relation::new("a", "b", "routes")),
        Delta::Unlink(Relation::new("a", "b", "routes")),
        Delta::clear("a/"),
    ];
    let events = vec![
        Event::Deltas { deltas },
        Event::Detail {
            key: "a".into(),
            detail: Detail::default().fields("Ports", vec![("http".into(), "80".into())]).text("Log", "ready"),
        },
        Event::State { source: "sim".into(), state: SourceState::Live },
        Event::State { source: "kube".into(), state: SourceState::Failed { reason: "no route".into() } },
        Event::Tally {
            source: "logs".into(),
            tally: Tally {
                what: "lines that may announce a fault".into(),
                from: 1_798_545_600_000,
                step: 15_000,
                steps: 3,
                of: vec![("a".into(), vec![0, 4, 1])],
                found: vec![("a/fault-0".into(), vec![0, 1, 0])],
                stretch: (1_798_545_605_000, 1_798_545_640_000),
                follows: true,
                whole: true,
                note: String::new(),
            },
        },
    ];
    for event in events {
        let text = serde_json::to_string(&event).unwrap();
        assert_eq!(serde_json::from_str::<Event>(&text).unwrap(), event, "{text}");
    }
    let asked = [
        Request::Detail { key: "a".into() },
        Request::Open { key: "a".into() },
        Request::Window { from: 1_798_545_600_000, to: None },
    ];
    for request in asked {
        let text = serde_json::to_string(&request).unwrap();
        assert_eq!(serde_json::from_str::<Request>(&text).unwrap(), request);
    }
}

#[test]
fn an_empty_section_is_left_out() {
    let detail = Detail::default().fields("Nothing", Vec::new()).text("Blank", "  \n");
    assert!(detail.sections.is_empty());
}

#[test]
fn an_unknown_operation_is_refused() {
    assert!(serde_json::from_str::<Delta>(r#"{"op":"explode","key":"a"}"#).is_err());
    assert!(serde_json::from_str::<Delta>(r#"{"op":"put","kind":"pod"}"#).is_err());
}

#[test]
fn a_kind_names_its_shape_and_how_it_arranges_what_is_inside() {
    let mut world = World::new();
    world.apply_all([
        line(r#"{"op":"kind","name":"node","shape":"rack","arrange":"stack","size":[1.9,3.2,1.3]}"#),
        line(r#"{"op":"kind","name":"pod","shape":"unit","arrange":"row"}"#),
        line(r#"{"op":"kind","name":"host"}"#),
    ]);
    assert_eq!((world.kind("node").shape, world.kind("node").arrange), (Shape::Rack, Arrange::Stack));
    assert_eq!((world.kind("pod").shape, world.kind("pod").arrange), (Shape::Unit, Arrange::Row));
    assert_eq!((world.kind("host").shape, world.kind("host").arrange), (Shape::Box, Arrange::Floor));
    assert_eq!(world.kind("node").unit(), 1.3, "details are drawn to the smallest side");
    let written =
        serde_json::to_string(&Delta::Kind(Kind::new("node").shape(Shape::Rack).arrange(Arrange::Stack))).unwrap();
    assert!(written.contains(r#""shape":"rack""#) && written.contains(r#""arrange":"stack""#), "{written}");
    for shape in Shape::ALL {
        let name = serde_json::to_string(&shape).unwrap();
        assert_eq!(serde_json::from_str::<Shape>(&name).unwrap(), shape);
    }
    assert!(serde_json::from_str::<Delta>(r#"{"op":"kind","name":"x","shape":"teapot"}"#).is_err());
    assert!(Shape::Rack.fit().is_some() && Shape::Box.fit().is_none());
}

#[test]
fn a_kind_says_how_its_links_are_drawn_and_whether_it_marks_off_a_network() {
    let mut world = World::new();
    world.apply_all([
        line(r#"{"op":"kind","name":"interconnect","line":"pipe","color":[0.3,0.6,1.0]}"#),
        line(r#"{"op":"kind","name":"vpn","line":"tunnel"}"#),
        line(r#"{"op":"kind","name":"https","line":"cable"}"#),
        line(r#"{"op":"kind","name":"vpc","shape":"plot"}"#),
        line(r#"{"op":"kind","name":"internet","shape":"plaza"}"#),
    ]);
    assert_eq!(world.kind("interconnect").line, diorama_model::Line::Pipe);
    assert_eq!(world.kind("vpn").line, diorama_model::Line::Tunnel);
    assert_eq!(world.kind("https").line, diorama_model::Line::Cable);
    assert_eq!(world.kind("never defined").line, diorama_model::Line::Thread);
    assert!(world.kind("vpc").shape.bounds() && world.kind("internet").shape.bounds());
    assert!(!Shape::Hall.bounds() && !Shape::Rack.bounds());
    let written = serde_json::to_string(&Delta::Kind(Kind::new("vpn").line(diorama_model::Line::Tunnel))).unwrap();
    assert!(written.contains(r#""line":"tunnel""#), "{written}");
    assert_eq!(Shape::ALL.len(), 41);
}

#[test]
fn ground_under_a_shell_is_a_shape_that_marks_off_a_network() {
    let kind = line(r#"{"op":"kind","name":"vpc","shape":"dome","arrange":"pack","size":[20,0.5,20]}"#);
    let Delta::Kind(kind) = kind else { panic!("a kind") };
    assert_eq!(kind.shape, Shape::Dome);
    assert!(Shape::Dome.ground() && Shape::Dome.round() && Shape::Dome.bounds());
    assert!(!Shape::Dome.low() && Shape::Plot.low(), "shut, a dome keeps its shell; open ground is a low disc");
    let fit = Shape::Dome.fit().unwrap();
    assert_eq!((fit.roof, fit.shore), (Shape::ROOF, Shape::SHORE));
    assert!(Shape::ALL.iter().filter(|shape| shape.fit().is_some_and(|fit| fit.roof > 0.0)).count() == 1);
}

#[test]
fn a_rack_on_a_plinth_is_a_shape_and_a_tie_a_way_to_draw_a_link() {
    let rack = line(r#"{"op":"kind","name":"deployment","shape":"station","arrange":"stack","size":[2.1,1.3,2.0]}"#);
    let Delta::Kind(rack) = rack else { panic!("a kind") };
    assert_eq!((rack.shape, rack.arrange, rack.unit()), (Shape::Station, diorama_model::Arrange::Stack, 1.3));
    let (station, plain) = (Shape::Station.fit().unwrap(), Shape::Rack.fit().unwrap());
    assert!((station.rim - plain.rim - Shape::MARGIN).abs() < 1e-6, "its plinth reaches beyond its rack on every side");
    assert!((station.floor - plain.floor - Shape::PLINTH).abs() < 1e-6, "and lifts it");
    assert_eq!(station.head, plain.head);
    assert!(Shape::Station.round() && !Shape::Station.ground() && !Shape::Station.bounds());
    let tie = line(r#"{"op":"kind","name":"runs on","line":"tie"}"#);
    let Delta::Kind(tie) = tie else { panic!("a kind") };
    assert_eq!(tie.line, diorama_model::Line::Tie);
}

#[test]
fn round_ground_is_a_shape_and_packing_an_arrangement() {
    let kind = line(r#"{"op":"kind","name":"namespace","shape":"isle","arrange":"pack","size":[6,0.4,6]}"#);
    let Delta::Kind(kind) = kind else { panic!("a kind") };
    assert_eq!((kind.shape, kind.arrange), (Shape::Isle, diorama_model::Arrange::Pack));
    for ground in [Shape::Hall, Shape::Plot, Shape::Plaza, Shape::Isle] {
        assert!(ground.ground() && ground.round(), "{ground:?} is round ground");
        let fit = ground.fit().unwrap();
        assert_eq!((fit.shore, fit.apron), (Shape::SHORE, 0.0), "it keeps a shore all round, and no apron");
    }
    assert!(!Shape::Isle.bounds(), "an island groups things; it marks off no network");
    assert!(Shape::Drum.round() && !Shape::Drum.ground() && !Shape::Rack.round());
    assert_eq!(Shape::Rack.fit().unwrap().shore, 0.0);
}

#[test]
fn there_is_a_shape_for_what_a_thing_does() {
    let roles = [
        ("server", Shape::Server),
        ("bolt", Shape::Bolt),
        ("clock", Shape::Clock),
        ("dish", Shape::Dish),
        ("shield", Shape::Shield),
        ("chip", Shape::Chip),
        ("bucket", Shape::Bucket),
        ("disk", Shape::Disk),
        ("silo", Shape::Silo),
        ("belt", Shape::Belt),
        ("mast", Shape::Mast),
        ("shelf", Shape::Shelf),
        ("lock", Shape::Lock),
        ("sheet", Shape::Sheet),
        ("badge", Shape::Badge),
        ("pawn", Shape::Pawn),
        ("dial", Shape::Dial),
        ("plan", Shape::Plan),
    ];
    for (name, shape) in roles {
        let kind = line(&format!(r#"{{"op":"kind","name":"x","shape":"{name}"}}"#));
        let Delta::Kind(kind) = kind else { panic!("{name} is not a kind") };
        assert_eq!(kind.shape, shape);
        assert!(!shape.ground() && !shape.bounds() && shape.fit().is_none(), "{name} is a thing, not a place");
    }
    let round = [Shape::Chip, Shape::Bucket, Shape::Disk, Shape::Silo, Shape::Shelf];
    assert!(round.iter().all(|shape| shape.round()), "a token that holds data is round, and set out so");
    let square = [Shape::Server, Shape::Bolt, Shape::Clock, Shape::Dish, Shape::Shield, Shape::Belt, Shape::Mast];
    assert!(square.iter().all(|shape| !shape.round()) && !Shape::Sheet.round() && !Shape::Pawn.round());
}

#[test]
fn a_kind_may_say_what_is_written_on_its_things() {
    let mut world = World::new();
    world.apply_all([
        line(r#"{"op":"kind","name":"AWS::S3::Bucket","label":"s3 bucket","shape":"bucket"}"#),
        line(r#"{"op":"kind","name":"host","shape":"server"}"#),
        line(r#"{"op":"put","key":"a/uploads","kind":"AWS::S3::Bucket","name":"uploads"}"#),
        line(r#"{"op":"put","key":"a/build","kind":"host","name":"build-01"}"#),
    ]);
    assert_eq!(world.kind("AWS::S3::Bucket").label.as_deref(), Some("s3 bucket"));
    assert_eq!(world.title("AWS::S3::Bucket"), "s3 bucket", "the label is what is written");
    assert_eq!(world.title("host"), "host", "a kind without one is written by its name");
    assert_eq!(world.title("never defined"), "never defined", "and so is a kind nobody defined");
    let found: Vec<&str> = world.search("s3 bucket", 5).iter().map(|entity| entity.key.as_str()).collect();
    assert_eq!(found, ["a/uploads"], "a thing is found by what is written on it");
    let plain = serde_json::to_string(&Delta::Kind(Kind::new("host"))).unwrap();
    assert!(!plain.contains("label"), "a kind with no label says nothing of one: {plain}");
    let labelled = serde_json::to_string(&Delta::Kind(Kind::new("x").label("a thing"))).unwrap();
    assert!(labelled.contains(r#""label":"a thing""#), "{labelled}");
}

#[test]
fn what_passes_along_a_link_is_a_line_of_json() {
    let flow = line(r#"{"op":"flow","from":"lb","to":"api","kind":"https","rate":420,"pressure":0.8}"#);
    let Delta::Flow(read) = &flow else { panic!("not a flow") };
    assert_eq!((read.from.as_str(), read.to.as_str(), read.kind.as_str()), ("lb", "api", "https"));
    assert_eq!((read.rate, read.pressure), (420.0, Some(0.8)));
    let bare = line(r#"{"op":"flow","from":"lb","to":"api","kind":"https","rate":7}"#);
    let Delta::Flow(bare) = &bare else { panic!("not a flow") };
    assert_eq!(bare.pressure, None, "the pressure may be left out");
    let written = serde_json::to_string(&Delta::Flow(bare.clone())).unwrap();
    assert!(written.contains(r#""op":"flow""#) && !written.contains("pressure"), "{written}");
    assert!(
        serde_json::from_str::<Delta>(r#"{"op":"flow","from":"lb","to":"api","kind":"https"}"#).is_err(),
        "a rate is owed"
    );
}
