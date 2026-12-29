use diorama_model::{Check, Delta, Entity, Relation, Rung, Standing, World};

fn world() -> (World, Relation) {
    let mut world = World::new();
    for key in ["api", "db"] {
        world.apply(Delta::Put(Entity::new(key, "thing")));
    }
    (world, Relation::new("api", "db", "calls"))
}

#[test]
fn a_link_stands_as_high_as_the_highest_rung_that_holds_and_is_broken_at_the_lowest_that_fails() {
    let (mut world, link) = world();
    assert_eq!(world.standing(&link), Standing::Unknown, "nothing was checked");
    let declared =
        Check::new(&link, Rung::Declared, true).by("ConfigMap shop/api, key DB_URL").says("postgres://db:5432/shop");
    assert!(world.apply(Delta::Check(declared.clone())), "a check makes the link if there is none");
    assert!(world.relations().any(|relation| relation == &link));
    assert_eq!(world.standing(&link), Standing::Holds(Rung::Declared));
    world.apply(Delta::Check(Check::new(&link, Rung::Served, true).says("1 of 1 ready")));
    world.apply(Delta::Check(Check::new(&link, Rung::Resolves, true)));
    assert_eq!(world.standing(&link), Standing::Holds(Rung::Served));
    let rungs: Vec<Rung> = world.checks(&link).iter().map(|check| check.rung).collect();
    assert_eq!(rungs, [Rung::Declared, Rung::Resolves, Rung::Served], "kept the lowest rung first");

    let before = world.revision();
    assert!(!world.apply(Delta::Check(declared)), "what is known already changes nothing");
    assert_eq!(world.revision(), before);
    let refused = Check::new(&link, Rung::Seen, false).by("log of api-1").says("Connection refused: db:5432");
    world.apply(Delta::Check(refused.clone()));
    world.apply(Delta::Check(Check::new(&link, Rung::Served, false).says("no endpoint is ready")));
    assert_eq!(world.standing(&link), Standing::Broken(Rung::Served), "broken at the lowest rung that fails");
    let rungs: Vec<Rung> = world.checks(&link).iter().map(|check| check.rung).collect();
    assert_eq!(rungs, [Rung::Declared, Rung::Resolves, Rung::Served], "a rung that fails voids what stood on it");
    assert!(!world.checks(&link)[2].ok, "and a later check of a rung takes the place of the one before");
    let broken: Vec<(&Relation, &Check)> = world.broken().collect();
    assert_eq!(broken.len(), 1);
    assert_eq!((broken[0].0, broken[0].1.says.as_str()), (&link, "no endpoint is ready"));
    assert_eq!((Standing::Broken(Rung::Seen).word(), Standing::Holds(Rung::Seen).word()), ("broken", "seen"));
    world.apply(Delta::Unlink(link.clone()));
    assert!(world.checks(&link).is_empty(), "what is known of a link goes with the link");
}

#[test]
fn a_check_is_a_line_and_is_carried_from_one_world_to_another() {
    let (mut world, link) = world();
    let line = r#"{"op":"check","from":"api","to":"db","kind":"calls","rung":"served","ok":false,"by":"endpoints of data/db","says":"0 of 1 ready"}"#;
    let read: Delta = serde_json::from_str(line).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), line, "it is written as it is read");
    let bare: Delta =
        serde_json::from_str(r#"{"op":"check","from":"api","to":"db","kind":"calls","rung":"declared","ok":true}"#)
            .unwrap();
    world.apply_all([read, bare]);
    assert_eq!(world.standing(&link), Standing::Broken(Rung::Served));
    let (mut copy, _) = self::world();
    let told = copy.toward(&world);
    assert_eq!(told.iter().filter(|delta| matches!(delta, Delta::Check(_))).count(), 2);
    copy.apply_all(told);
    assert_eq!(copy.checks(&link), world.checks(&link));
    assert!(copy.toward(&world).is_empty(), "and then there is nothing left to tell");
}
