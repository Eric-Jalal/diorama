use diorama_layout::{Item, Layout, Lod, Scene, View};
use diorama_model::{Arrange, Delta, Entity, Kind, Line, Relation, Shape, Status, World};
use glam::Vec3;
use std::collections::HashSet;

fn deltas(nodes: usize, pods: usize) -> Vec<Delta> {
    let mut deltas = vec![
        Delta::Kind(Kind::new("cluster").size(8.0, 0.4, 8.0)),
        Delta::Kind(Kind::new("node").size(4.0, 0.3, 4.0)),
        Delta::Kind(Kind::new("pod").size(1.2, 1.0, 1.2).group_by("namespace")),
        Delta::Kind(Kind::new("service").shape(Shape::Sphere).plane(1)),
        Delta::Kind(Kind::new("ingress").shape(Shape::Octahedron).plane(2)),
        Delta::Put(Entity::new("c", "cluster")),
    ];
    for node in 0..nodes {
        let node = format!("c/n{node:02}");
        deltas.push(Delta::Put(Entity::new(&node, "node").inside("c")));
        for pod in 0..pods {
            let space = ["shop", "pay", "ops"][pod % 3];
            let pod_key = format!("{node}/p{pod:02}");
            deltas.push(Delta::Put(Entity::new(&pod_key, "pod").inside(&node).attr("namespace", space)));
            for container in 0..=(pod % 3) {
                deltas.push(Delta::Put(Entity::new(format!("{pod_key}/c{container}"), "container").inside(&pod_key)));
            }
        }
    }
    deltas
}

fn world(nodes: usize, pods: usize) -> World {
    let mut world = World::new();
    world.apply_all(deltas(nodes, pods));
    world
}

fn put(world: &mut World, entity: Entity) {
    world.apply(Delta::Put(entity));
}

fn link(world: &mut World, from: &str, to: &str) {
    world.apply(Delta::Link(Relation::new(from, to, "routes")));
}

fn apart(a: &Item, b: &Item) -> bool {
    let slack = 1e-4;
    a.max().x <= b.min().x + slack
        || b.max().x <= a.min().x + slack
        || a.max().z <= b.min().z + slack
        || b.max().z <= a.min().z + slack
}

fn everything_open(layout: &Layout) -> Lod {
    let pinned: HashSet<String> = layout.items().iter().map(|item| item.key.clone()).collect();
    let mut lod = Lod::new();
    lod.update(layout, Vec3::splat(1e6), &pinned);
    lod
}

#[test]
fn children_stand_on_their_parent_inside_it_and_apart() {
    let layout = Layout::build(&world(7, 11));
    assert_eq!(layout.len(), 1 + 7 + 7 * 11 + 7 * (4 + 8 + 9));
    for parent in layout.items().iter().filter(|item| !item.children.is_empty()) {
        let kids: Vec<&Item> = parent.children.iter().map(|&kid| layout.item(kid)).collect();
        for (at, kid) in kids.iter().enumerate() {
            assert!(kid.min().x >= parent.min().x && kid.max().x <= parent.max().x, "{} in {}", kid.key, parent.key);
            assert!(kid.min().z >= parent.min().z && kid.max().z <= parent.max().z, "{} in {}", kid.key, parent.key);
            assert!((kid.base().y - (parent.base().y + parent.floor)).abs() < 1e-4, "{} on {}", kid.key, parent.key);
            assert!(kid.max().y <= parent.max().y + 1e-4);
            for other in &kids[at + 1..] {
                assert!(apart(kid, other), "{} overlaps {}", kid.key, other.key);
            }
        }
    }
    assert!(layout.get("c").unwrap().base().y.abs() < 1e-6);
}

#[test]
fn the_order_of_arrival_does_not_change_the_map() {
    let forward = Layout::build(&world(5, 9));
    let mut backward = World::new();
    backward.apply_all(deltas(5, 9).into_iter().rev());
    let backward = Layout::build(&backward);
    assert_eq!(forward.len(), backward.len());
    for item in forward.items() {
        let twin = backward.get(&item.key).unwrap();
        assert!(item.center.distance(twin.center) < 1e-4, "{}", item.key);
        assert_eq!(item.size, twin.size);
    }
}

#[test]
fn siblings_of_one_group_sit_together_and_share_a_colour() {
    let layout = Layout::build(&world(1, 9));
    let node = layout.get("c/n00").unwrap();
    let spaces: Vec<[f32; 3]> = node.children.iter().map(|&kid| layout.item(kid).color).collect();
    let mut runs = spaces.clone();
    runs.dedup();
    assert_eq!(runs.len(), 3);
    assert_eq!(spaces.len(), 9);
}

#[test]
fn planes_hover_above_the_floor_and_over_what_they_reach() {
    let mut world = world(9, 6);
    put(&mut world, Entity::new("c/svc/web", "service").inside("c"));
    put(&mut world, Entity::new("c/svc/idle", "service").inside("c"));
    put(&mut world, Entity::new("c/ing/www", "ingress").inside("c"));
    for pod in 0..6 {
        link(&mut world, "c/svc/web", &format!("c/n07/p{pod:02}"));
    }
    link(&mut world, "c/ing/www", "c/svc/web");
    let layout = Layout::build(&world);
    let (cluster, node) = (layout.get("c").unwrap(), layout.get("c/n07").unwrap());
    let (service, idle, ingress) =
        (layout.get("c/svc/web").unwrap(), layout.get("c/svc/idle").unwrap(), layout.get("c/ing/www").unwrap());
    assert!(service.min().y > cluster.max().y);
    assert!(ingress.min().y > service.max().y);
    assert!((idle.center.y - service.center.y).abs() < 1e-4);
    let over = |above: &Item, below: &Item| {
        Vec3::new(above.center.x - below.center.x, 0.0, above.center.z - below.center.z).length()
    };
    assert!(over(service, node) < node.radius() * 1.5, "{} from its pods", over(service, node));
    assert!(over(ingress, service) < node.radius() * 1.5);
    assert!(over(idle, service) > 0.5);
}

#[test]
fn a_parent_shows_the_worst_inside_it_and_how_much_it_holds() {
    let mut world = world(2, 3);
    put(&mut world, Entity::new("c/n01/p02/c1", "container").inside("c/n01/p02").status(Status::Error));
    put(&mut world, Entity::new("c/n00/p00", "pod").inside("c/n00").status(Status::Warn));
    let layout = Layout::build(&world);
    assert_eq!(layout.get("c").unwrap().worst, Status::Error);
    assert_eq!(layout.get("c/n01").unwrap().worst, Status::Error);
    assert_eq!(layout.get("c/n00").unwrap().worst, Status::Warn);
    assert_eq!(layout.get("c/n01").unwrap().status, Status::Unknown);
    assert_eq!(layout.get("c/n00").unwrap().inside, 3 + 1 + 2 + 3);
    assert_eq!(layout.get("c").unwrap().inside as usize, layout.len() - 1);
}

#[test]
fn distance_decides_what_is_open() {
    let layout = Layout::build(&world(6, 8));
    let node = layout.get("c/n02").unwrap();
    let nothing = HashSet::new();
    let mut lod = Lod::new();

    assert!(!lod.update(&layout, Vec3::new(0.0, 5000.0, 0.0), &nothing));
    assert_eq!(Scene::build(&layout, &lod).solids.len(), 1);

    assert!(lod.update(&layout, node.center + Vec3::Y * 12.0, &nothing));
    assert!(lod.is_open("c") && lod.is_open("c/n02"));
    assert!(!lod.is_open("c/n02/p00"));

    lod.update(&layout, node.center + Vec3::Y * 2.0, &nothing);
    assert!(lod.is_open("c/n02/p04") || lod.is_open("c/n02/p00"));
}

#[test]
fn an_open_thing_stays_open_a_little_longer() {
    let layout = Layout::build(&world(6, 8));
    let node = layout.get("c/n02").unwrap();
    let nothing = HashSet::new();
    let opens_at = node.radius() / node.open_at;
    let outside = node.center + Vec3::Y * (node.size.y / 2.0 + opens_at * 1.2);
    let inside = node.center + Vec3::Y * (node.size.y / 2.0 + opens_at * 0.9);

    let mut fresh = Lod::new();
    fresh.update(&layout, outside, &nothing);
    assert!(!fresh.is_open("c/n02"));

    let mut held = Lod::new();
    held.update(&layout, inside, &nothing);
    assert!(held.is_open("c/n02"));
    assert!(!held.update(&layout, outside, &nothing));
    assert!(held.is_open("c/n02"));
    held.update(&layout, node.center + Vec3::Y * opens_at * 2.0, &nothing);
    assert!(!held.is_open("c/n02"));
}

#[test]
fn a_pinned_thing_is_open_from_any_distance() {
    let layout = Layout::build(&world(3, 3));
    let pinned: HashSet<String> = ["c", "c/n01", "c/n01/p02"].map(String::from).into();
    let mut lod = Lod::new();
    lod.update(&layout, Vec3::splat(9000.0), &pinned);
    let scene = Scene::build(&layout, &lod);
    assert!(scene.solid(layout.find("c/n01/p02/c2").unwrap()).is_some());
    assert!(scene.solid(layout.find("c/n00/p00").unwrap()).is_none());
    assert_eq!(lod.count(), 3);
}

#[test]
fn opening_changes_what_is_drawn_and_never_where() {
    let layout = Layout::build(&world(3, 5));
    let index = layout.find("c/n01").unwrap();
    let closed = Scene::build(&layout, &{
        let mut lod = Lod::new();
        lod.update(&layout, Vec3::splat(9000.0), &["c".to_string()].into());
        lod
    });
    let open = Scene::build(&layout, &everything_open(&layout));
    let (shut, tray) = (closed.solid(index).unwrap(), open.solid(index).unwrap());
    assert!(!shut.open && tray.open);
    assert_eq!((shut.center, shut.size), (tray.center, tray.size), "open or shut, it is the same box");
    assert_eq!(shut.grip(), (shut.center, shut.size), "a shut thing is met anywhere on it");
    let (floor, reach) = tray.grip();
    assert!(reach.y < shut.size.y / 2.0, "an open thing is met only on its floor: {reach}");
    let foot = tray.center.y - tray.size.y / 2.0;
    assert!((floor.y - reach.y / 2.0 - foot).abs() < 1e-5, "which lies at its foot");
    assert_eq!(closed.solids.len(), 1 + 3);
    assert_eq!(open.solids.len(), layout.len());
}

#[test]
fn an_edge_ends_at_what_can_be_seen_and_merges() {
    let mut world = world(3, 4);
    put(&mut world, Entity::new("c/svc/web", "service").inside("c"));
    for pod in 0..3 {
        link(&mut world, "c/svc/web", &format!("c/n02/p{pod:02}"));
    }
    link(&mut world, "c/n02/p00", "c/n02/p01");
    link(&mut world, "c/svc/web", "elsewhere/unknown");
    let layout = Layout::build(&world);
    let (service, node) = (layout.find("c/svc/web").unwrap(), layout.find("c/n02").unwrap());

    let mut lod = Lod::new();
    lod.update(&layout, Vec3::splat(9000.0), &HashSet::new());
    assert!(Scene::build(&layout, &lod).edges.is_empty());

    lod.update(&layout, Vec3::splat(9000.0), &["c".to_string()].into());
    let scene = Scene::build(&layout, &lod);
    assert_eq!(scene.edges.len(), 1);
    assert_eq!((scene.edges[0].from, scene.edges[0].to, scene.edges[0].count), (service, node, 3));
    assert!(scene.edges[0].start.y > scene.edges[0].end.y);
    assert_eq!(scene.shown(&layout, layout.find("c/n02/p01/c0").unwrap()), node);

    let scene = Scene::build(&layout, &everything_open(&layout));
    assert_eq!(scene.edges.len(), 4);
    assert!(scene.edges.iter().all(|edge| edge.count == 1));
}

#[test]
fn a_ray_finds_the_nearest_thing() {
    let layout = Layout::build(&world(3, 5));
    let pod = layout.find("c/n01/p03").unwrap();
    let above = layout.item(pod).center + Vec3::Y * 50.0;

    let scene = Scene::build(&layout, &everything_open(&layout));
    let hit = scene.pick(above, Vec3::NEG_Y).unwrap();
    assert_eq!(layout.item(hit.item).parent, Some(pod));
    assert!((hit.point.y - layout.item(pod).max().y).abs() < 1e-3);

    let mut lod = Lod::new();
    lod.update(&layout, Vec3::splat(9000.0), &["c".to_string()].into());
    let hit = Scene::build(&layout, &lod).pick(above, Vec3::NEG_Y).unwrap();
    assert_eq!(hit.item, layout.find("c/n01").unwrap());
    assert!((hit.distance - (50.0 - layout.item(pod).size.y / 2.0)).abs() < 0.2);

    assert!(scene.pick(above, Vec3::Y).is_none());
    assert!(scene.pick(Vec3::new(1e4, 50.0, 1e4), Vec3::NEG_Y).is_none());
}

#[test]
fn an_empty_world_is_an_empty_map() {
    let layout = Layout::build(&World::new());
    assert!(layout.is_empty());
    assert_eq!(layout.bounds(), (Vec3::ZERO, Vec3::ZERO));
    let scene = Scene::build(&layout, &Lod::new());
    assert!(scene.solids.is_empty() && scene.pick(Vec3::Y, Vec3::NEG_Y).is_none());
}

#[test]
fn a_kind_nobody_defined_still_gets_a_place() {
    let mut world = World::new();
    put(&mut world, Entity::new("rack", "rack"));
    put(&mut world, Entity::new("rack/gpu0", "gpu").inside("rack"));
    put(&mut world, Entity::new("rack/gpu1", "gpu").inside("rack"));
    put(&mut world, Entity::new("lonely", "thing"));
    let layout = Layout::build(&world);
    assert_eq!(layout.roots().len(), 2);
    assert_eq!(layout.get("rack/gpu0").unwrap().size, Vec3::ONE);
    assert_eq!(layout.get("rack/gpu0").unwrap().color, layout.get("rack/gpu1").unwrap().color);
    assert!(apart(layout.get("rack").unwrap(), layout.get("lonely").unwrap()));
}

#[test]
fn a_very_deep_tree_is_cut_not_followed_forever() {
    let mut world = World::new();
    put(&mut world, Entity::new("d0", "x"));
    for depth in 1..200 {
        put(&mut world, Entity::new(format!("d{depth}"), "x").inside(format!("d{}", depth - 1)));
    }
    let layout = Layout::build(&world);
    assert_eq!(layout.len(), 25);
    assert!(layout.get("d0").unwrap().size.x.is_finite());
}

#[test]
fn a_large_cluster_is_mapped_whole_and_drawn_in_part() {
    let layout = Layout::build(&world(300, 40));
    assert_eq!(layout.len(), 1 + 300 + 300 * 40 + 300 * (14 + 13 * 2 + 13 * 3));
    let mut lod = Lod::new();
    let (low, high) = layout.bounds();
    lod.update(&layout, Vec3::new(0.0, (high - low).length(), 0.0), &HashSet::new());
    let far = Scene::build(&layout, &lod).solids.len();
    assert!(far <= 301, "{far} solids from far away");
    let node = layout.get("c/n150").unwrap();
    lod.update(&layout, node.center + Vec3::Y * 4.0, &HashSet::new());
    let near = Scene::build(&layout, &lod).solids.len();
    assert!(near > far && near < layout.len() / 4, "{near} solids from close by");
}

/// A hall of racks: each node a rack of pods, each pod a row of containers and a sidecar.
fn hall(nodes: usize, pods: usize) -> World {
    let mut world = World::new();
    world.apply_all([
        Delta::Kind(Kind::new("cluster").shape(Shape::Hall).size(12.0, 0.4, 12.0)),
        Delta::Kind(Kind::new("node").shape(Shape::Rack).arrange(Arrange::Stack).size(1.9, 3.2, 1.3)),
        Delta::Kind(Kind::new("pod").shape(Shape::Unit).arrange(Arrange::Row).size(1.3, 0.5, 1.15)),
        Delta::Kind(Kind::new("container").shape(Shape::Crate).size(0.8, 0.36, 0.96)),
        Delta::Kind(Kind::new("sidecar").shape(Shape::Clip).size(0.44, 0.27, 0.72).order(1)),
        Delta::Put(Entity::new("c", "cluster")),
    ]);
    for node in 0..nodes {
        let rack = format!("c/n{node:02}");
        put(&mut world, Entity::new(&rack, "node").inside("c"));
        for pod in 0..pods + node {
            let unit = format!("{rack}/p{pod:02}");
            put(&mut world, Entity::new(&unit, "pod").inside(&rack));
            put(&mut world, Entity::new(format!("{unit}/app"), "container").inside(&unit));
            if pod % 2 == 1 {
                put(&mut world, Entity::new(format!("{unit}/mesh"), "sidecar").inside(&unit));
            }
        }
    }
    world
}

#[test]
fn the_units_of_a_rack_are_alike_one_above_the_other_and_inside_its_frame() {
    let layout = Layout::build(&hall(1, 11));
    let rack = layout.get("c/n00").unwrap();
    let units: Vec<&Item> = rack.children.iter().map(|&unit| layout.item(unit)).collect();
    assert_eq!(units.len(), 11);
    assert!(units.iter().all(|unit| unit.size == units[0].size), "every unit is the size of the largest");
    let columns: HashSet<i32> = units.iter().map(|unit| (unit.center.x * 100.0).round() as i32).collect();
    assert_eq!(columns.len(), 2, "eleven units make a column of eight and a second one");
    for (below, above) in units.iter().zip(&units[1..]).filter(|(below, above)| below.center.x == above.center.x) {
        assert!(above.min().y > below.max().y, "units of a column do not touch");
        assert_eq!(above.center.z, below.center.z);
    }
    let head = rack.max().y - units.iter().map(|unit| unit.max().y).fold(f32::MIN, f32::max);
    assert!(head > 0.2 * 1.3, "there is room above the top unit for the rack's name: {head}");
    for unit in &units {
        assert!(unit.min().x > rack.min().x && unit.max().x < rack.max().x);
        assert!(unit.min().z > rack.min().z && unit.max().z < rack.max().z);
        assert!(unit.min().y >= rack.min().y + rack.floor - 1e-5);
    }
}

#[test]
fn a_row_keeps_each_thing_its_own_size_with_faces_flush() {
    let layout = Layout::build(&hall(1, 2));
    let (app, mesh) = (layout.get("c/n00/p01/app").unwrap(), layout.get("c/n00/p01/mesh").unwrap());
    assert_eq!(app.size, Vec3::new(0.8, 0.36, 0.96));
    assert_eq!(mesh.size, Vec3::new(0.44, 0.27, 0.72));
    assert!(mesh.min().x > app.max().x, "the sidecar stands to the right of what it serves");
    assert!(mesh.min().x - app.max().x < 0.1, "and close to it");
    assert!((mesh.max().z - app.max().z).abs() < 1e-5, "their faces are flush");
    assert!((mesh.min().y - app.min().y).abs() < 1e-5, "and they stand on the same floor");
    let unit = layout.get("c/n00/p01").unwrap();
    assert!(unit.min().x < app.min().x && unit.max().x > mesh.max().x);
}

#[test]
fn racks_in_a_hall_are_equally_tall_and_rows_leave_an_aisle() {
    let layout = Layout::build(&hall(9, 2));
    let racks: Vec<&Item> = (0..9).map(|node| layout.get(&format!("c/n{node:02}")).unwrap()).collect();
    assert!(racks.iter().all(|rack| rack.size.y == racks[0].size.y), "a full rack and a half-empty one are as tall");
    assert!(layout.get("c/n08/p09").is_some() && layout.get("c/n00/p02").is_none());
    let mut rows: Vec<f32> = racks.iter().map(|rack| rack.center.z).collect();
    rows.sort_by(f32::total_cmp);
    rows.dedup();
    assert!(rows.len() > 1, "nine racks stand in more than one row");
    let between = rows[1] - rows[0] - racks[0].size.z;
    assert!(between >= 0.8 * racks[0].size.y - 1e-4, "an aisle of {between} for racks {} tall", racks[0].size.y);
    for (at, one) in racks.iter().enumerate() {
        assert!(racks[at + 1..].iter().all(|other| apart(one, other)));
    }
}

/// How far a thing's middle is from another's, on the ground.
fn across(a: &Item, b: &Item) -> f32 {
    Vec3::new(a.center.x - b.center.x, 0.0, a.center.z - b.center.z).length()
}

#[test]
fn a_hall_is_round_and_keeps_a_shore_all_round_for_its_name() {
    let layout = Layout::build(&hall(4, 3));
    let hall = layout.get("c").unwrap();
    assert_eq!(hall.size.x, hall.size.z, "round ground is as deep as it is wide");
    assert_eq!(hall.floor, 0.5 * 0.4);
    let mark = hall.radius() * (1.0 - Shape::SHORE);
    for &rack in &hall.children {
        let rack = layout.item(rack);
        let corner = across(rack, hall) + rack.footing();
        assert!(corner < mark, "{} stands inside the line that marks the hall: {corner} of {mark}", rack.key);
    }
    let furthest = hall.children.iter().map(|&rack| across(layout.item(rack), hall)).fold(0.0, f32::max);
    assert!(hall.radius() - furthest > hall.radius() * Shape::SHORE, "the shore is free");
}

/// A sea of islands: each group a round island of hosts of two sizes, all on one round island.
fn sea(groups: usize, hosts: usize) -> World {
    let mut world = World::new();
    world.apply_all([
        Delta::Kind(Kind::new("sea").shape(Shape::Isle).arrange(Arrange::Pack).size(12.0, 0.5, 12.0)),
        Delta::Kind(Kind::new("group").shape(Shape::Isle).arrange(Arrange::Pack).size(6.0, 0.4, 6.0)),
        Delta::Kind(Kind::new("host").size(1.2, 1.0, 1.6)),
        Delta::Kind(Kind::new("store").shape(Shape::Drum).size(2.2, 2.0, 2.2)),
        Delta::Put(Entity::new("sea", "sea")),
    ]);
    for group in 0..groups {
        let island = format!("sea/g{group:03}");
        put(&mut world, Entity::new(&island, "group").inside("sea"));
        for host in 0..hosts + group % 5 {
            let kind = if host % 3 == 2 { "store" } else { "host" };
            put(&mut world, Entity::new(format!("{island}/h{host:02}"), kind).inside(&island));
        }
    }
    world
}

fn packed_well(layout: &Layout) {
    for island in layout.items().iter().filter(|item| item.shape.ground() && !item.children.is_empty()) {
        assert_eq!(island.size.x, island.size.z, "{} is round", island.key);
        let mark = island.radius() * (1.0 - Shape::SHORE);
        let kids: Vec<&Item> = island.children.iter().map(|&kid| layout.item(kid)).collect();
        for (at, kid) in kids.iter().enumerate() {
            let edge = across(kid, island) + kid.footing();
            assert!(edge < mark, "{} stands inside the mark of {}: {edge} of {mark}", kid.key, island.key);
            assert!((kid.base().y - (island.base().y + island.floor)).abs() < 1e-4, "{} stands on it", kid.key);
            for other in &kids[at + 1..] {
                let between = across(kid, other) - kid.footing() - other.footing();
                assert!(between > 0.05, "{} and {} keep apart: {between}", kid.key, other.key);
            }
        }
    }
}

#[test]
fn things_on_an_island_are_packed_round_its_middle_inside_its_mark_and_apart() {
    let layout = Layout::build(&sea(9, 3));
    packed_well(&layout);
    let sea = layout.get("sea").unwrap();
    let islands: Vec<&Item> = sea.children.iter().map(|&island| layout.item(island)).collect();
    let covered: f32 = islands.iter().map(|island| island.radius().powi(2)).sum::<f32>() / sea.radius().powi(2);
    assert!(covered > 0.28, "islands fill a good part of the sea they lie in: {covered}");
    let host = layout.get("sea/g000/h00").unwrap();
    let store = layout.get("sea/g000/h02").unwrap();
    assert_eq!(host.footing(), Vec3::new(1.2, 0.0, 1.6).length() / 2.0, "a box stands on its corners");
    assert_eq!(store.footing(), 1.1, "what is round stands on its widest side");

    let mut backward = World::new();
    let same = self::sea(9, 3);
    let kinds = same.kinds().cloned().map(Delta::Kind);
    let entities: Vec<Delta> = same.entities().cloned().map(Delta::Put).collect();
    backward.apply_all(kinds.chain(entities.into_iter().rev()));
    let backward = Layout::build(&backward);
    for item in layout.items() {
        assert!(item.center.distance(backward.get(&item.key).unwrap().center) < 1e-4, "{} moved", item.key);
    }
}

#[test]
fn a_rack_on_a_plinth_is_packed_by_its_widest_side_and_holds_its_units_inside_the_plinth() {
    let mut world = World::new();
    world.apply_all([
        Delta::Kind(Kind::new("island").shape(Shape::Isle).arrange(Arrange::Pack).size(5.0, 0.4, 5.0)),
        Delta::Kind(Kind::new("set").shape(Shape::Station).arrange(Arrange::Stack).size(2.1, 1.3, 2.0)),
        Delta::Kind(Kind::new("pod").shape(Shape::Unit).size(1.3, 0.5, 1.15)),
        Delta::Kind(Kind::new("hub").shape(Shape::Hub).size(1.5, 0.55, 1.5).plane(1)),
        Delta::Kind(Kind::new("runs on").line(Line::Tie)),
        Delta::Put(Entity::new("i", "island")),
        Delta::Put(Entity::new("far", "pod")),
    ]);
    for (set, pods) in [("a", 3), ("b", 11), ("c", 1)] {
        put(&mut world, Entity::new(format!("i/{set}"), "set").inside("i"));
        put(&mut world, Entity::new(format!("i/{set}/hub"), "hub").inside(format!("i/{set}")));
        for pod in 0..pods {
            put(&mut world, Entity::new(format!("i/{set}/p{pod:02}"), "pod").inside(format!("i/{set}")));
        }
    }
    world.apply(Delta::Link(Relation::new("i/a/p00", "far", "runs on")));
    let layout = Layout::build(&world);
    packed_well(&layout);
    let (small, large) = (layout.get("i/a").unwrap(), layout.get("i/b").unwrap());
    assert_eq!(small.footing(), small.size.x.max(small.size.z) / 2.0, "its plinth has round corners");
    assert!(
        large.size.x > small.size.x && large.size.y > small.size.y,
        "eleven units make two columns of six and five"
    );
    let margin = (Shape::MARGIN + 0.1) * 1.3;
    for rack in [small, large] {
        for &unit in rack.children.iter().filter(|&&unit| layout.item(unit).plane == 0) {
            let unit = layout.item(unit);
            assert!(unit.min().x >= rack.min().x + margin - 1e-4 && unit.max().x <= rack.max().x - margin + 1e-4);
            assert!(unit.min().z >= rack.min().z + margin - 1e-4 && unit.max().z <= rack.max().z - margin + 1e-4);
            assert!(
                unit.min().y >= rack.min().y + (0.06 + Shape::PLINTH) * 1.3 - 1e-4,
                "{} stands on the plinth",
                unit.key
            );
        }
    }
    let hub = layout.get("i/b/hub").unwrap();
    assert!(hub.min().y > large.max().y && hub.min().y - large.max().y < 1.0, "its hub hovers close over it");
    assert!(across(hub, large) < 1e-3, "over its middle");
    let tie = layout.links().iter().find(|link| layout.wire(link.2).kind == "runs on").unwrap();
    assert_eq!(layout.wire(tie.2).line, Line::Tie);
}

#[test]
fn a_shell_rises_over_everything_under_it_and_is_never_higher_than_it_is_wide() {
    let kinds = |world: &mut World| {
        world.apply_all([
            Delta::Kind(Kind::new("vpc").shape(Shape::Dome).arrange(Arrange::Pack).size(20.0, 0.5, 20.0)),
            Delta::Kind(Kind::new("host").size(1.5, 1.5, 1.5)),
            Delta::Kind(Kind::new("mast").shape(Shape::Tower).size(1.5, 14.0, 1.5)),
            Delta::Kind(Kind::new("island").shape(Shape::Isle).arrange(Arrange::Pack).size(5.0, 0.4, 5.0)),
            Delta::Kind(Kind::new("gate").shape(Shape::Gate).size(1.9, 1.7, 0.6).plane(2)),
            Delta::Put(Entity::new("v", "vpc")),
        ]);
    };
    let under = |layout: &Layout, dome: &Item| {
        let mark = dome.radius() * (1.0 - Shape::SHORE);
        let rise = dome.size.y - dome.floor;
        for &kid in &dome.children {
            let kid = layout.item(kid);
            let out = (across(kid, dome) + kid.footing()) / mark;
            let roof = rise * (1.0 - out * out).sqrt();
            assert!(out < 1.0 && kid.tall <= roof + 1e-3, "{} is under the shell: {} under {roof}", kid.key, kid.tall);
        }
        (mark, rise)
    };

    let mut empty = World::new();
    kinds(&mut empty);
    let layout = Layout::build(&empty);
    let dome = layout.get("v").unwrap();
    let mark = 10.0 * (1.0 - Shape::SHORE);
    assert!((dome.size.y - (0.25 + Shape::ROOF * mark)).abs() < 1e-4, "an empty dome has its shell: {}", dome.size.y);
    assert_eq!(dome.zone, layout.find("v"), "a dome marks off a network");

    let mut low = World::new();
    kinds(&mut low);
    for host in 0..7 {
        put(&mut low, Entity::new(format!("v/h{host}"), "host").inside("v"));
    }
    let layout = Layout::build(&low);
    let dome = layout.get("v").unwrap();
    let (mark, rise) = under(&layout, dome);
    assert!(rise >= Shape::ROOF * mark - 1e-4 && rise < mark, "a shell over low things is the least height: {rise}");
    packed_well(&layout);

    let mut tall = World::new();
    kinds(&mut tall);
    put(&mut tall, Entity::new("v/a", "host").inside("v"));
    put(&mut tall, Entity::new("v/mast", "mast").inside("v"));
    put(&mut tall, Entity::new("v/island", "island").inside("v"));
    put(&mut tall, Entity::new("v/island/h", "host").inside("v/island"));
    put(&mut tall, Entity::new("v/island/gate", "gate").inside("v/island"));
    let layout = Layout::build(&tall);
    let dome = layout.get("v").unwrap();
    let (mark, rise) = under(&layout, dome);
    assert!(rise > 14.0, "the shell clears the mast");
    assert!(rise <= mark + 1e-3, "and is not higher than it is wide: {rise} over a circle of {mark}");
    let gate = layout.get("v/island/gate").unwrap();
    assert!(gate.max().y < dome.max().y, "what hovers over an island under the shell is under the shell too");
    assert_eq!(dome.size.x, dome.size.z);

    let scene = Scene::build(&layout, &{
        let mut lod = Lod::new();
        lod.update(&layout, Vec3::splat(9000.0), &HashSet::new());
        lod
    });
    let shut = scene.solid(layout.find("v").unwrap()).unwrap();
    assert_eq!(shut.grip(), (dome.center, dome.size), "shut, a dome is met anywhere on it, shell and all");
    let above = dome.center + Vec3::new(dome.radius() * 0.8, 60.0, dome.radius() * 0.8);
    assert!(scene.pick(above, Vec3::NEG_Y).is_none(), "but not on the corners of its box");
    let open = Scene::build(&layout, &everything_open(&layout));
    let (floor, reach) = open.solid(layout.find("v").unwrap()).unwrap().grip();
    assert!(reach.y < 0.3 && floor.y < 0.3, "open, only its floor is met, so one reaches through the shell");
}

#[test]
fn a_crowd_on_an_island_is_set_on_rings() {
    let started = std::time::Instant::now();
    let layout = Layout::build(&sea(400, 1));
    assert_eq!(layout.get("sea").unwrap().children.len(), 400);
    packed_well(&layout);
    assert!(started.elapsed().as_secs_f32() < 5.0, "four hundred islands are set out at once");
}

#[test]
fn round_ground_shut_is_a_low_disc_and_open_is_met_on_its_mark() {
    let mut world = sea(3, 2);
    put(&mut world, Entity::new("far", "host"));
    link(&mut world, "far", "sea");
    link(&mut world, "sea/g000/h00", "sea/g001");
    let layout = Layout::build(&world);
    let (sea, far) = (layout.get("sea").unwrap(), layout.get("far").unwrap());

    let mut lod = Lod::new();
    lod.update(&layout, Vec3::splat(9000.0), &HashSet::new());
    let scene = Scene::build(&layout, &lod);
    let shut = scene.solid(layout.find("sea").unwrap()).unwrap();
    let (lid, reach) = shut.grip();
    assert_eq!(reach, Vec3::new(sea.size.x, Shape::LID * 0.5, sea.size.z), "shut, it is a low disc");
    assert!((lid.y - reach.y / 2.0 - sea.base().y).abs() < 1e-5, "at its foot");
    let above = |x: f32, z: f32| sea.center + Vec3::new(x, 60.0, z);
    let hit = scene.pick(above(0.0, 0.0), Vec3::NEG_Y).unwrap();
    assert!((hit.point.y - (sea.base().y + reach.y)).abs() < 1e-3, "a ray meets its top, not the air above it");
    let corner = sea.radius() * 0.9;
    assert!(scene.pick(above(corner, corner), Vec3::NEG_Y).is_none(), "and misses the corner of its box");
    assert!(scene.pick(above(corner, 0.0), Vec3::NEG_Y).is_some());
    let edge = scene.edges.iter().find(|edge| edge.to == layout.find("sea").unwrap()).unwrap();
    assert!((edge.end - (lid + Vec3::Y * reach.y / 2.0)).length() < 1e-4, "a link meets the middle of its top");

    lod.update(&layout, Vec3::splat(9000.0), &["sea".to_string()].into());
    let scene = Scene::build(&layout, &lod);
    let edge = scene.edges.iter().find(|edge| edge.to == layout.find("sea").unwrap()).unwrap();
    let out = Vec3::new(edge.end.x - sea.center.x, 0.0, edge.end.z - sea.center.z);
    assert!((out.length() - sea.radius() * (1.0 - Shape::SHORE)).abs() < 1e-3, "open, a link meets its mark");
    let toward = Vec3::new(far.center.x - sea.center.x, 0.0, far.center.z - sea.center.z);
    assert!(out.normalize().dot(toward.normalize()) > 0.999, "on the side the link comes from");
    assert!((edge.end.y - (sea.base().y + sea.floor)).abs() < 1e-4, "at the height of its floor");
    let group = layout.get("sea/g001").unwrap();
    let inner = scene.edges.iter().find(|edge| edge.to == layout.find("sea/g001").unwrap()).unwrap();
    assert!((inner.end.y - (group.base().y + Shape::LID * 0.4)).abs() < 1e-4, "an island still shut is met on its lid");
}

#[test]
fn what_hovers_over_an_island_clears_what_hovers_over_the_things_on_it() {
    let mut world = sea(2, 2);
    world.apply(Delta::Kind(Kind::new("hub").shape(Shape::Hub).size(1.5, 0.55, 1.5).plane(1)));
    world.apply(Delta::Kind(Kind::new("gate").shape(Shape::Gate).size(1.9, 1.7, 0.6).plane(2)));
    put(&mut world, Entity::new("sea/g000/hub", "hub").inside("sea/g000"));
    put(&mut world, Entity::new("sea/gate", "gate").inside("sea"));
    let layout = Layout::build(&world);
    let of = |key: &str| layout.get(key).unwrap();
    let (sea, group, hub, gate) = (of("sea"), of("sea/g000"), of("sea/g000/hub"), of("sea/gate"));
    assert!(hub.min().y > group.max().y, "the hub hovers over its island");
    assert!((group.tall - (hub.max().y - group.base().y)).abs() < 1e-4, "an island is as tall as what hovers over it");
    assert!(gate.min().y > hub.max().y, "the gate over the sea hovers higher than the hub over an island");
    assert!((sea.tall - (gate.max().y - sea.base().y)).abs() < 1e-4);
    assert!(across(hub, group) < group.radius() * (1.0 - Shape::SHORE), "what hovers stays over the ground");
}

#[test]
fn a_link_meets_a_unit_on_its_face_and_a_rack_on_its_top() {
    let mut world = hall(2, 2);
    world.apply(Delta::Kind(Kind::new("service").shape(Shape::Hub).size(1.5, 0.55, 1.5).plane(1)));
    put(&mut world, Entity::new("c/svc", "service").inside("c"));
    link(&mut world, "c/svc", "c/n00/p01");
    let layout = Layout::build(&world);
    let (unit, rack) = (layout.find("c/n00/p01").unwrap(), layout.find("c/n00").unwrap());

    let mut lod = Lod::new();
    lod.update(&layout, Vec3::splat(9000.0), &["c", "c/n00"].map(String::from).into());
    let scene = Scene::build(&layout, &lod);
    let edge = scene.edges.iter().find(|edge| edge.to == unit).unwrap();
    let item = layout.item(unit);
    assert_eq!(edge.end, Vec3::new(item.center.x, item.center.y, item.max().z), "the middle of the unit's face");

    lod.update(&layout, Vec3::splat(9000.0), &["c".to_string()].into());
    let scene = Scene::build(&layout, &lod);
    let edge = scene.edges.iter().find(|edge| edge.to == rack).unwrap();
    let item = layout.item(rack);
    assert_eq!(edge.end, Vec3::new(item.center.x, item.max().y, item.center.z), "the top of the shut rack");
    let service = layout.get("c/svc").unwrap();
    assert!(service.min().y > item.max().y, "the hub hovers over the racks");
}

/// Two networks and the internet beside them, a host in each.
fn networks() -> World {
    let mut world = World::new();
    world.apply_all([
        Delta::Kind(Kind::new("internet").shape(Shape::Plaza).size(16.0, 0.5, 16.0)),
        Delta::Kind(Kind::new("vpc").shape(Shape::Plot).size(20.0, 0.5, 20.0).order(1)),
        Delta::Kind(Kind::new("subnet").shape(Shape::Plot).size(10.0, 0.3, 10.0)),
        Delta::Kind(Kind::new("office").shape(Shape::Plot).size(12.0, 0.5, 12.0).order(2)),
        Delta::Kind(Kind::new("host").size(1.5, 1.5, 1.5)),
        Delta::Kind(Kind::new("interconnect").line(Line::Pipe).color(0x5599FF)),
    ]);
    for (key, kind, parent) in [
        ("net/internet", "internet", None),
        ("net/internet/anyone", "host", Some("net/internet")),
        ("net/prod", "vpc", None),
        ("net/prod/private", "subnet", Some("net/prod")),
        ("net/prod/private/a", "host", Some("net/prod/private")),
        ("net/prod/private/b", "host", Some("net/prod/private")),
        ("net/dev", "vpc", None),
        ("net/dev/a", "host", Some("net/dev")),
        ("net/office", "office", None),
        ("net/office/laptop", "host", Some("net/office")),
        ("loose", "host", None),
    ] {
        let entity = Entity::new(key, kind);
        put(&mut world, parent.map_or(entity.clone(), |parent| entity.inside(parent)));
    }
    link(&mut world, "net/prod/private/a", "net/prod/private/b");
    link(&mut world, "net/internet/anyone", "net/prod/private/a");
    world.apply(Delta::Link(Relation::new("net/prod/private/a", "net/dev/a", "interconnect")));
    world
}

#[test]
fn a_thing_stands_in_the_nearest_network_around_it() {
    let layout = Layout::build(&networks());
    let zone = |key: &str| layout.get(key).unwrap().zone.map(|zone| layout.item(zone).key.as_str());
    assert_eq!(zone("net/prod/private/a"), Some("net/prod/private"), "the subnet, not the network round it");
    assert_eq!(zone("net/prod/private"), Some("net/prod/private"), "a network is its own");
    assert_eq!(zone("net/dev/a"), Some("net/dev"));
    assert_eq!(zone("net/internet/anyone"), Some("net/internet"), "open ground marks off a network too");
    assert_eq!(zone("loose"), None);
}

#[test]
fn a_link_carries_how_its_kind_is_drawn() {
    let layout = Layout::build(&networks());
    let drawn = |from: &str, to: &str| {
        let ends = (layout.find(from).unwrap(), layout.find(to).unwrap());
        let found = layout.links().iter().find(|link| (link.0, link.1) == ends).unwrap();
        layout.wire(found.2).clone()
    };
    let pipe = drawn("net/prod/private/a", "net/dev/a");
    assert_eq!((pipe.kind.as_str(), pipe.line), ("interconnect", Line::Pipe));
    assert!(pipe.color.is_some());
    let plain = drawn("net/internet/anyone", "net/prod/private/a");
    assert_eq!((plain.kind.as_str(), plain.line, plain.color), ("routes", Line::Thread, None));
    let scene = Scene::build(&layout, &everything_open(&layout));
    assert_eq!(scene.edges.len(), 3);
    assert!(scene.edges.iter().any(|edge| layout.wire(edge.wire).line == Line::Pipe));
}

#[test]
fn networks_of_different_orders_stand_side_by_side_with_their_fronts_in_line() {
    let layout = Layout::build(&networks());
    let of = |key: &str| layout.get(key).unwrap();
    let (internet, prod, dev, office) = (of("net/internet"), of("net/prod"), of("net/dev"), of("net/office"));
    assert!(internet.max().x < prod.min().x.min(dev.min().x), "the internet stands to the left of the networks");
    assert!(office.min().x > prod.max().x.max(dev.max().x), "and the office to their right");
    let front = |block: &[&Item]| block.iter().map(|item| item.max().z).fold(f32::MIN, f32::max);
    let fronts = [front(&[internet, of("loose")]), front(&[prod, dev]), front(&[office])];
    assert!(fronts.iter().all(|at| (at - fronts[0]).abs() < 1e-3), "the fronts are in line: {fronts:?}");
    for (at, one) in [internet, prod, dev, office].iter().enumerate() {
        assert!([internet, prod, dev, office][at + 1..].iter().all(|other| apart(one, other)));
    }
    let hosts = [of("net/prod/private/a"), of("net/prod/private/b")];
    assert!(across(hosts[0], hosts[1]) - 1.5 > 1.0, "things in a network stand well apart, for their names");
    let subnet = of("net/prod/private");
    let shore = subnet.radius() - hosts.iter().map(|host| across(host, subnet) + host.footing()).fold(0.0, f32::max);
    assert!(shore > subnet.radius() * Shape::SHORE, "there is a shore all round for the network's name: {shore}");
}

/// A network with a cluster's floor in it, and on the floor two islands of four racks each.
fn estate() -> World {
    let mut world = World::new();
    world.apply_all([
        Delta::Kind(Kind::new("network").shape(Shape::Dome).arrange(Arrange::Pack).size(20.0, 0.5, 20.0)),
        Delta::Kind(Kind::new("floor").shape(Shape::Hall).arrange(Arrange::Pack).size(12.0, 0.4, 12.0)),
        Delta::Kind(Kind::new("island").shape(Shape::Isle).arrange(Arrange::Pack).size(6.0, 0.4, 6.0)),
        Delta::Kind(Kind::new("rack").size(1.2, 2.0, 1.2)),
    ]);
    put(&mut world, Entity::new("net", "network"));
    put(&mut world, Entity::new("net/c", "floor").inside("net"));
    for island in ["a", "b"] {
        let key = format!("net/c/{island}");
        put(&mut world, Entity::new(&key, "island").inside("net/c"));
        for rack in 0..4 {
            put(&mut world, Entity::new(format!("{key}/r{rack}"), "rack").inside(&key));
        }
    }
    world
}

/// How far each rack stands from the rack nearest it, and whether that one is on its own island.
fn neighbours(layout: &Layout) -> Vec<(f32, bool)> {
    let racks: Vec<&Item> = layout.items().iter().filter(|item| item.key.contains("/r")).collect();
    let island = |item: &Item| item.key.rsplit_once('/').map(|(island, _)| island.to_string());
    let nearest = |rack: &&Item| {
        let others = racks.iter().filter(|other| other.key != rack.key);
        let far = |other: &&Item| other.center.distance(rack.center);
        let other = others.min_by(|one, other| far(one).total_cmp(&far(other))).unwrap();
        (far(other), island(other) == island(rack))
    };
    racks.iter().map(nearest).collect()
}

#[test]
fn a_city_is_the_layout_there_was() {
    let world = estate();
    let (plain, city) = (Layout::build(&world), Layout::build_as(&world, View::City));
    assert_eq!((plain.view(), city.view()), (View::City, View::City));
    for (one, other) in plain.items().iter().zip(city.items()) {
        assert_eq!((one.center, one.size, one.shape), (other.center, other.size, other.shape), "{}", one.key);
    }
    assert!(city.items().iter().all(|item| !item.bare), "in a city every piece of ground is drawn");
    assert_eq!(city.get("net/c").unwrap().shape, Shape::Hall);
    assert_eq!(View::named("country"), Some(View::Country));
    assert_eq!((View::named("town"), View::City.next(), View::Country.next()), (None, View::Country, View::City));
}

#[test]
fn in_the_country_only_a_network_encloses_and_things_stand_apart() {
    let world = estate();
    let (city, country) = (Layout::build(&world), Layout::build_as(&world, View::Country));
    assert_eq!(country.view(), View::Country);
    let bare: Vec<&str> = country.items().iter().filter(|item| item.bare).map(|item| item.key.as_str()).collect();
    assert_eq!(bare, ["net/c/a", "net/c/b"], "an island fences nothing in: it is open ground");
    assert_eq!(country.get("net/c").unwrap().shape, Shape::Dome, "a cluster's floor is a network of its own: a sphere");
    assert_eq!(country.get("net").unwrap().shape, Shape::Dome);
    let zone = |layout: &Layout, key: &str| layout.get(key).unwrap().zone.map(|zone| layout.item(zone).key.clone());
    assert_eq!(zone(&country, "net/c/a/r0"), zone(&city, "net/c/a/r0"), "what network a thing stands in is the same");

    let (near, wide) = (neighbours(&city), neighbours(&country));
    let least = |all: &[(f32, bool)]| all.iter().map(|(far, _)| *far).fold(f32::MAX, f32::min);
    assert!(least(&wide) > 1.4 * least(&near), "things stand apart: {} against {}", least(&wide), least(&near));
    assert!(wide.iter().all(|(_, own)| *own), "and each is still nearest to one of its own island");
    let across = |layout: &Layout| layout.get("net").unwrap().size.x;
    assert!(across(&country) > across(&city), "so the whole is wider");
    for rack in country.items().iter().filter(|item| item.key.contains("/r")) {
        let floor = country.get("net/c").unwrap();
        let foot = rack.center.y - rack.size.y / 2.0;
        assert!(
            (foot - (floor.center.y - floor.size.y / 2.0 + floor.floor)).abs() < 1e-3,
            "{} stands on the floor",
            rack.key
        );
    }
}

#[test]
fn open_ground_is_never_shut_and_a_ray_passes_through_it() {
    let world = estate();
    let pinned: HashSet<String> = ["net", "net/c"].into_iter().map(String::from).collect();
    let far = Vec3::new(0.0, 4000.0, 4000.0);
    for (view, open) in [(View::City, false), (View::Country, true)] {
        let layout = Layout::build_as(&world, view);
        let mut lod = Lod::new();
        lod.update(&layout, far, &pinned);
        assert_eq!(lod.is_open("net/c/a"), open, "{view:?}: an island from far off");
        // Straight down onto the island, clear of its racks.
        let lod = everything_open(&layout);
        let scene = Scene::build(&layout, &lod);
        let island = layout.get("net/c/a").unwrap();
        let racks: Vec<&Item> = layout.items().iter().filter(|item| item.key.starts_with("net/c/a/")).collect();
        let clear = (0..360)
            .map(|turn| (turn as f32).to_radians())
            .map(|turn| island.center + Vec3::new(turn.cos(), 0.0, turn.sin()) * island.radius() * 0.5)
            .find(|at| {
                racks.iter().all(|rack| {
                    Vec3::new(at.x - rack.center.x, 0.0, at.z - rack.center.z).length() > rack.footing() * 1.2
                })
            })
            .expect("there is clear ground on the island");
        let hit = scene.pick(Vec3::new(clear.x, 500.0, clear.z), Vec3::NEG_Y).expect("the ray meets ground");
        let met = layout.item(hit.item).key.as_str();
        assert_eq!(met, if open { "net/c" } else { "net/c/a" }, "{view:?}: what a ray onto the island meets");
    }
}
