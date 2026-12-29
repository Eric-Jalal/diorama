use diorama_catalog::{ENTRIES, Family, Is, Provider, entry, kinds, legend};
use diorama_model::{Arrange, Copies, Delta, Shape, World};
use std::collections::{HashMap, HashSet};

#[test]
fn every_kind_is_named_once_as_its_providers_records_name_it() {
    let mut seen = HashSet::new();
    for entry in ENTRIES {
        assert!(seen.insert(entry.id), "{} is listed twice", entry.id);
        let fits = match entry.provider {
            Provider::Kubernetes => entry.id.starts_with("k8s/") && entry.id == entry.id.to_lowercase(),
            Provider::Argo => {
                entry.id.starts_with("k8s/") && entry.id.ends_with(".argoproj.io") || entry.id.starts_with("argocd/")
            }
            Provider::Aws => entry.id.starts_with("AWS::") && entry.id.split("::").all(|part| !part.is_empty()),
            Provider::Gcp => entry.id.split_once(".googleapis.com/").is_some_and(|(_, kind)| !kind.is_empty()),
        };
        assert!(fits, "{} is not how {} names a thing", entry.id, entry.provider.name());
        assert!(!entry.id.contains(' '), "{}", entry.id);
    }
    assert_eq!(entry("AWS::S3::Bucket").map(|entry| entry.is), Some(Is::Objects));
    assert_eq!(entry("storage.googleapis.com/Bucket").map(|entry| entry.is), Some(Is::Objects));
    assert_eq!(entry("k8s/secret").map(|entry| entry.is), Some(Is::Secret));
    assert!(entry("a thing nobody listed").is_none());
}

#[test]
fn what_is_written_on_a_thing_is_short_and_as_people_say_it() {
    for entry in ENTRIES {
        let label = entry.label;
        assert!(!label.is_empty() && label.len() <= 20, "{}: {label}", entry.id);
        assert_eq!(label, label.to_lowercase(), "{}: it is written in capitals when drawn, not here", entry.id);
        assert_eq!(label.trim(), label);
    }
    let labels = |provider| -> Vec<&str> {
        ENTRIES.iter().filter(|entry| entry.provider == provider).map(|entry| entry.label).collect()
    };
    for provider in [Provider::Aws, Provider::Gcp] {
        let (all, once) = (labels(provider), labels(provider).into_iter().collect::<HashSet<_>>());
        assert_eq!(all.len(), once.len(), "two things of {} are written alike", provider.name());
    }
}

#[test]
fn every_purpose_is_someones_and_the_clouds_have_something_of_every_family() {
    for is in Is::ALL {
        assert!(ENTRIES.iter().any(|entry| entry.is == is), "nothing is {is:?}");
    }
    for provider in [Provider::Aws, Provider::Gcp, Provider::Kubernetes] {
        for family in Family::ALL {
            let any = ENTRIES.iter().any(|entry| entry.provider == provider && entry.is.role().family == family);
            assert!(
                any || (provider == Provider::Kubernetes && family == Family::Passes),
                "{} has nothing of {}",
                provider.name(),
                family.name()
            );
        }
    }
    assert!(ENTRIES.iter().filter(|entry| entry.provider == Provider::Aws).count() >= 60);
    assert!(ENTRIES.iter().filter(|entry| entry.provider == Provider::Gcp).count() >= 40);
    assert!(ENTRIES.iter().filter(|entry| entry.provider == Provider::Kubernetes).count() >= 35);
}

#[test]
fn a_purpose_has_one_look_and_two_that_share_a_shape_differ_in_colour() {
    let mut looks: HashMap<Shape, Vec<(Is, u32)>> = HashMap::new();
    for is in Is::ALL {
        let role = is.role();
        assert!(role.size.iter().all(|side| *side > 0.0) && !role.name.is_empty() && !role.about.is_empty());
        looks.entry(role.shape).or_default().push((is, role.color));
    }
    for (shape, sharing) in &looks {
        let colours: HashSet<u32> = sharing.iter().map(|(_, colour)| *colour).collect();
        let racks = matches!(shape, Shape::Station | Shape::Rack);
        assert!(colours.len() == sharing.len() || racks, "{shape:?}: {sharing:?} cannot be told apart");
    }
    assert_eq!(looks.len(), 30, "thirty shapes are used");
    let shared: Vec<Shape> = looks.iter().filter(|(_, sharing)| sharing.len() > 1).map(|(shape, _)| *shape).collect();
    assert_eq!(shared.len(), 5, "only a hall, an island, a belt, a shield and a dial stand for two things: {shared:?}");
}

#[test]
fn a_place_is_ground_that_holds_and_a_group_a_rack_of_its_members() {
    for delta in kinds(None) {
        let Delta::Kind(kind) = delta else { panic!("only kinds") };
        let entry = entry(&kind.name).unwrap();
        assert_eq!(kind.label.as_deref(), Some(entry.label));
        assert_eq!((kind.shape, kind.size), (entry.is.role().shape, entry.is.role().size));
        match entry.is.role().family {
            Family::Place => {
                assert!(kind.shape.ground() && kind.arrange == Arrange::Pack && kind.open_at > 0.0, "{}", kind.name);
            }
            _ if entry.is == Is::Group => assert_eq!((kind.shape, kind.arrange), (Shape::Station, Arrange::Stack)),
            _ if entry.is == Is::Member => assert_eq!((kind.shape, kind.arrange), (Shape::Unit, Arrange::Row)),
            _ => {
                assert!(!kind.shape.ground() && kind.arrange == Arrange::Floor && kind.open_at == 0.0, "{}", kind.name)
            }
        }
    }
    assert_eq!(kinds(None).len(), ENTRIES.len());
    assert!(kinds(Some(Provider::Aws)).len() < ENTRIES.len());
}

#[test]
fn a_legend_shows_every_kind_of_one_provider_with_its_family() {
    for provider in Provider::ALL {
        let mut world = World::new();
        world.apply_all(legend(provider));
        let listed = ENTRIES.iter().filter(|entry| entry.provider == provider).count();
        let families: HashSet<Family> =
            ENTRIES.iter().filter(|entry| entry.provider == provider).map(|entry| entry.is.role().family).collect();
        assert_eq!(world.entities().count(), listed + families.len() + 1, "{}", provider.name());
        let root = format!("legend/{}", provider.word());
        assert_eq!(world.get(&root).unwrap().label(), provider.name());
        for thing in world.entities().filter(|thing| entry(&thing.kind).is_some()) {
            let entry = entry(&thing.kind).unwrap();
            assert_eq!(thing.label(), entry.is.role().name, "a thing of the legend is named by what it is for");
            let island = world.parent(&thing.key).unwrap();
            assert_eq!(island.label(), entry.is.role().family.name());
            assert_eq!(world.parent(&island.key).unwrap().key, root);
            assert_eq!(world.title(&thing.kind), entry.label);
            assert_eq!(thing.attrs.get("recorded as").map(String::as_str), Some(entry.id));
        }
    }
}

/// The lines of the tables in `docs/graphics/resources.md`, one provider after another.
fn tables() -> String {
    let mut text = String::new();
    for provider in Provider::ALL {
        text.push_str(&format!(
            "\n### {}\n\n| Recorded as | Written | Is | Drawn as |\n|---|---|---|---|\n",
            provider.name()
        ));
        for entry in ENTRIES.iter().filter(|entry| entry.provider == provider) {
            let role = entry.is.role();
            let shape = format!("{:?}", role.shape).to_lowercase();
            text.push_str(&format!(
                "| `{}` | {} | {} | `{shape}` |\n",
                entry.id,
                entry.label.to_uppercase(),
                role.name
            ));
        }
    }
    text
}

/// The table of purposes in the document.
fn purposes() -> String {
    let mut text = String::from("| Is | Answers | Drawn as | Why |\n|---|---|---|---|\n");
    for is in Is::ALL {
        let role = is.role();
        let shape = format!("{:?}", role.shape).to_lowercase();
        text.push_str(&format!("| {} | {} | `{shape}` | {} |\n", role.name, role.family.name(), role.about));
    }
    text
}

#[test]
#[ignore = "prints the tables for the document"]
fn print_the_tables() {
    println!("{}\n{}", purposes(), tables());
}

#[test]
fn the_document_lists_every_kind_as_the_catalogue_has_it() {
    let document = include_str!("../../../docs/graphics/resources.md");
    for line in tables().lines().filter(|line| line.starts_with("| `")) {
        assert!(document.contains(line), "docs/graphics/resources.md lacks or misstates: {line}");
    }
    for is in Is::ALL {
        let role = is.role();
        let shape = format!("`{:?}`", role.shape).to_lowercase();
        let row = document.lines().find(|line| line.starts_with(&format!("| {} |", role.name)));
        let row = row.unwrap_or_else(|| panic!("the document has no row for {}", role.name));
        assert!(row.contains(&shape) && row.contains(role.about), "{}: {row}", role.name);
    }
}

#[test]
fn the_example_estates_say_what_there_is_and_the_catalogue_how_it_is_drawn() {
    let estates = [
        (Provider::Aws, include_str!("../../../examples/aws/estate.jsonl")),
        (Provider::Gcp, include_str!("../../../examples/gcp/estate.jsonl")),
    ];
    for (provider, text) in estates {
        let mut world = World::new();
        world.apply_all(kinds(None));
        let mut own = Vec::new();
        for line in text.lines() {
            match diorama_feed::read(line) {
                diorama_feed::Line::Nothing => {}
                diorama_feed::Line::Delta(delta) => {
                    if let Delta::Kind(kind) = &delta {
                        own.push(kind.name.clone());
                    }
                    world.apply(delta);
                }
                other => panic!("{}: a line that is not a change: {other:?}", provider.name()),
            }
        }
        assert!(own.iter().all(|name| entry(name).is_none()), "the file defines no kind the catalogue has");
        let listed = world.entities().filter(|thing| entry(&thing.kind).is_some());
        let listed: Vec<_> = listed.collect();
        assert!(listed.len() >= 35, "{}: {} things of listed kinds", provider.name(), listed.len());
        assert!(listed.iter().all(|thing| entry(&thing.kind).unwrap().provider == provider));
        for thing in world.entities() {
            assert!(entry(&thing.kind).is_some() || own.contains(&thing.kind), "{} is of no known kind", thing.key);
            assert!(thing.parent.as_ref().is_none_or(|parent| world.get(parent).is_some()), "{}", thing.key);
        }
        for link in world.relations() {
            assert!(world.get(&link.from).is_some() && world.get(&link.to).is_some(), "{} to {}", link.from, link.to);
        }
        let families: HashSet<Family> =
            listed.iter().map(|thing| entry(&thing.kind).unwrap().is.role().family).collect();
        assert_eq!(families.len(), Family::ALL.len(), "{}: something of every family", provider.name());
        let members = listed.iter().filter(|thing| entry(&thing.kind).unwrap().is == Is::Member);
        for member in members {
            let group = world.get(member.parent.as_ref().unwrap()).unwrap();
            assert_eq!(entry(&group.kind).unwrap().is, Is::Group, "{} is one of a group", member.key);
        }
    }
}

#[test]
fn a_kind_says_how_many_there_are_of_it() {
    let copies = |id: &str| entry(id).unwrap().kind().copies;
    for one in ["AWS::EC2::NatGateway", "AWS::RDS::DBInstance", "AWS::EC2::Instance", "AWS::ElastiCache::CacheCluster"]
    {
        assert_eq!(copies(one), Copies::One, "{one}: when it fails nothing stands in");
    }
    for one in ["AWS::EC2::Volume", "AWS::Redshift::Cluster", "sqladmin.googleapis.com/Instance", "k8s/node"] {
        assert_eq!(copies(one), Copies::One, "{one}");
    }
    for many in ["AWS::S3::Bucket", "AWS::EC2::InternetGateway", "AWS::DynamoDB::Table", "AWS::Lambda::Function"] {
        assert_eq!(copies(many), Copies::Many, "{many}: its provider keeps it in several places");
    }
    for many in ["AWS::SQS::Queue", "AWS::IAM::Role", "k8s/secret", "k8s/service", "storage.googleapis.com/Bucket"] {
        assert_eq!(copies(many), Copies::Many, "{many}");
    }
    for entry in ENTRIES {
        let said = entry.kind().copies;
        assert_eq!(
            said == Copies::Members,
            entry.is == Is::Group,
            "{}: a group, and only a group, is its members",
            entry.id
        );
        assert_eq!(said, entry.copies());
    }
}
