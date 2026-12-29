//! What the things of each provider are for, and so how they are drawn.
//!
//! A thing is drawn by what it does, not by who sells it. This crate holds the list: for each
//! kind of thing a provider has, under the name the provider's own records give it, what it is
//! for. What it is for decides its shape, its size and its colour; the word written on it is
//! the one people say.

mod entries;

pub use entries::ENTRIES;

use diorama_model::{Arrange, Copies, Delta, Entity, Kind, Port, Shape, Source, SourceState, Status};

/// Whose things they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    Kubernetes,
    Argo,
    Aws,
    Gcp,
}

impl Provider {
    pub const ALL: [Provider; 4] = [Provider::Kubernetes, Provider::Argo, Provider::Aws, Provider::Gcp];

    /// The word one types for it.
    pub const fn word(self) -> &'static str {
        match self {
            Provider::Kubernetes => "kubernetes",
            Provider::Argo => "argo",
            Provider::Aws => "aws",
            Provider::Gcp => "gcp",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Provider::Kubernetes => "Kubernetes",
            Provider::Argo => "Argo CD",
            Provider::Aws => "AWS",
            Provider::Gcp => "Google Cloud",
        }
    }

    pub fn named(word: &str) -> Option<Provider> {
        Provider::ALL.into_iter().find(|provider| provider.word() == word)
    }
}

/// The question a thing answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Place,
    Runs,
    Connects,
    Keeps,
    Passes,
    Allows,
    Steers,
}

impl Family {
    pub const ALL: [Family; 7] =
        [Family::Place, Family::Runs, Family::Connects, Family::Keeps, Family::Passes, Family::Allows, Family::Steers];

    pub const fn name(self) -> &'static str {
        match self {
            Family::Place => "where things are",
            Family::Runs => "what runs",
            Family::Connects => "what connects",
            Family::Keeps => "what keeps",
            Family::Passes => "what passes on",
            Family::Allows => "who and what may",
            Family::Steers => "what steers",
        }
    }
}

/// What a thing is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Is {
    Estate,
    Region,
    Network,
    Subnet,
    Cluster,
    Space,
    Machine,
    Host,
    Group,
    Member,
    Container,
    Function,
    Schedule,
    Balancer,
    Gateway,
    Name,
    Edge,
    Rules,
    Database,
    Cache,
    Objects,
    Volume,
    Warehouse,
    Registry,
    Queue,
    Topic,
    Pipeline,
    Secret,
    Settings,
    Identity,
    Person,
    Permission,
    Scaler,
    Watch,
    Plan,
}

/// How a thing that is for something is drawn, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Role {
    pub name: &'static str,
    pub family: Family,
    pub shape: Shape,
    pub size: [f32; 3],
    pub color: u32,
    pub about: &'static str,
}

const fn role(
    name: &'static str,
    family: Family,
    shape: Shape,
    size: [f32; 3],
    color: u32,
    about: &'static str,
) -> Role {
    Role { name, family, shape, size, color, about }
}

impl Is {
    pub const ALL: [Is; 35] = [
        Is::Estate,
        Is::Region,
        Is::Network,
        Is::Subnet,
        Is::Cluster,
        Is::Space,
        Is::Machine,
        Is::Host,
        Is::Group,
        Is::Member,
        Is::Container,
        Is::Function,
        Is::Schedule,
        Is::Balancer,
        Is::Gateway,
        Is::Name,
        Is::Edge,
        Is::Rules,
        Is::Database,
        Is::Cache,
        Is::Objects,
        Is::Volume,
        Is::Warehouse,
        Is::Registry,
        Is::Queue,
        Is::Topic,
        Is::Pipeline,
        Is::Secret,
        Is::Settings,
        Is::Identity,
        Is::Person,
        Is::Permission,
        Is::Scaler,
        Is::Watch,
        Is::Plan,
    ];

    pub const fn role(self) -> Role {
        use Family::*;
        match self {
            Is::Estate => role(
                "an estate",
                Place,
                Shape::Hall,
                [7.0, 0.5, 7.0],
                0x3A4150,
                "the ground all that one owner has stands on",
            ),
            Is::Region => role(
                "a region",
                Place,
                Shape::Isle,
                [6.0, 0.4, 6.0],
                0x46536B,
                "one part of the world, apart from the others",
            ),
            Is::Network => role(
                "a network",
                Place,
                Shape::Dome,
                [7.0, 0.5, 7.0],
                0x3D66A8,
                "a network one must be let into, with all that is in it under one shell",
            ),
            Is::Subnet => role("a subnet", Place, Shape::Plot, [5.0, 0.3, 5.0], 0x4D6B99, "a walled part of a network"),
            Is::Cluster => {
                role("a cluster", Place, Shape::Hall, [6.0, 0.4, 6.0], 0x39404D, "a floor on which workloads stand")
            }
            Is::Space => role(
                "a group by purpose",
                Place,
                Shape::Isle,
                [4.5, 0.4, 4.5],
                0x5A6B8C,
                "an island of things that belong together",
            ),
            Is::Machine => role(
                "a machine",
                Runs,
                Shape::Server,
                [1.3, 1.7, 1.4],
                0x61738F,
                "a plain case: one machine that stands alone",
            ),
            Is::Host => role(
                "a machine others run on",
                Runs,
                Shape::Rack,
                [1.2, 1.9, 1.0],
                0x566074,
                "a cabinet: a machine that carries what others own",
            ),
            Is::Group => role(
                "a group of the same",
                Runs,
                Shape::Station,
                [2.1, 1.3, 2.0],
                0x566074,
                "a rack of things that are alike, one unit for each",
            ),
            Is::Member => role("one of a group", Runs, Shape::Unit, [1.3, 0.5, 1.15], 0x6E7FA0, "a unit of a rack"),
            Is::Container => {
                role("a container", Runs, Shape::Crate, [0.82, 0.36, 0.96], 0x6E7FA0, "a shipping container")
            }
            Is::Function => role(
                "a function",
                Runs,
                Shape::Bolt,
                [1.5, 0.34, 1.5],
                0xE0A526,
                "a token with a bolt of lightning: it runs only when it is called",
            ),
            Is::Schedule => role(
                "a schedule",
                Runs,
                Shape::Clock,
                [1.5, 0.34, 1.5],
                0x8C99B3,
                "a token with a clock face: it happens by the hour",
            ),
            Is::Balancer => role(
                "a balancer",
                Connects,
                Shape::Hub,
                [2.0, 0.75, 2.0],
                0x5999D9,
                "a hub: one address for many behind it",
            ),
            Is::Gateway => role(
                "a way in or out",
                Connects,
                Shape::Gate,
                [1.9, 1.7, 0.7],
                0x738CB3,
                "a gate through the edge of a network",
            ),
            Is::Name => role(
                "a name",
                Connects,
                Shape::Globe,
                [1.7, 2.0, 1.7],
                0x66B3E6,
                "a globe: a name the world can look up",
            ),
            Is::Edge => role(
                "an edge",
                Connects,
                Shape::Dish,
                [1.5, 0.34, 1.5],
                0x5C8FD6,
                "a token with a middle and four places round it: handed out near those who ask",
            ),
            Is::Rules => role(
                "rules of passage",
                Connects,
                Shape::Shield,
                [1.5, 0.34, 1.5],
                0xBF4D4D,
                "a token with a shield: what traffic may pass",
            ),
            Is::Database => role(
                "a database",
                Keeps,
                Shape::Drum,
                [1.9, 1.9, 1.9],
                0x9980D9,
                "three discs: records that are asked for one by one",
            ),
            Is::Cache => role(
                "a cache",
                Keeps,
                Shape::Chip,
                [1.6, 0.34, 1.6],
                0xD95A4D,
                "a round token with a chip: what is kept in memory",
            ),
            Is::Objects => role(
                "a store of objects",
                Keeps,
                Shape::Bucket,
                [1.6, 0.34, 1.6],
                0x4D9E80,
                "a round token with a folder: things are put in whole",
            ),
            Is::Volume => role(
                "a volume",
                Keeps,
                Shape::Disk,
                [1.6, 0.34, 1.6],
                0x738099,
                "a round token with a platter: a drive that something mounts",
            ),
            Is::Warehouse => role(
                "a warehouse",
                Keeps,
                Shape::Silo,
                [1.6, 0.34, 1.6],
                0x8C78CC,
                "a round token with rising bars: a great store that is asked questions",
            ),
            Is::Registry => role(
                "a registry",
                Keeps,
                Shape::Shelf,
                [1.6, 0.34, 1.6],
                0x668CBF,
                "a round token with four boxes: what was built, or what it is built from",
            ),
            Is::Queue => role(
                "a queue",
                Passes,
                Shape::Belt,
                [1.5, 0.34, 1.5],
                0xD98C4D,
                "a token with three in a line: each waits its turn and is taken once",
            ),
            Is::Topic => role(
                "a topic",
                Passes,
                Shape::Mast,
                [1.5, 0.34, 1.5],
                0xE6804D,
                "a token with one place telling three: told once, heard by all who listen",
            ),
            Is::Pipeline => role(
                "a pipeline",
                Passes,
                Shape::Belt,
                [1.5, 0.34, 1.5],
                0xC9A452,
                "a token with three in a line: work moves from step to step",
            ),
            Is::Secret => role(
                "a secret",
                Allows,
                Shape::Lock,
                [1.5, 0.34, 1.5],
                0xCCA84D,
                "a token with a padlock: what must not be read by all",
            ),
            Is::Settings => role(
                "settings",
                Allows,
                Shape::Sheet,
                [1.5, 0.34, 1.5],
                0x9AA6BA,
                "a token with three sliders: settings that others read",
            ),
            Is::Identity => role(
                "an identity",
                Allows,
                Shape::Badge,
                [1.5, 0.34, 1.5],
                0x4D99B3,
                "a token with a card and a face: who a program is, or proof of it",
            ),
            Is::Person => role(
                "a person",
                Allows,
                Shape::Pawn,
                [1.5, 0.34, 1.5],
                0xA3ABBD,
                "a token with a head and shoulders: someone, or a group of people",
            ),
            Is::Permission => role(
                "a permission",
                Allows,
                Shape::Shield,
                [1.5, 0.34, 1.5],
                0xD9A04D,
                "a token with a shield: what an identity may do",
            ),
            Is::Scaler => role(
                "a scaler",
                Steers,
                Shape::Dial,
                [1.5, 0.34, 1.5],
                0x59A673,
                "a token with a gauge: it adds and takes away as it reads",
            ),
            Is::Watch => role(
                "a watch",
                Steers,
                Shape::Dial,
                [1.5, 0.34, 1.5],
                0xD9734D,
                "a token with a gauge: it warns, or holds to a limit",
            ),
            Is::Plan => role(
                "a plan",
                Steers,
                Shape::Plan,
                [1.5, 0.34, 1.5],
                0x336BCC,
                "a token with a branch: how things are meant to be",
            ),
        }
    }
}

impl Is {
    /// How many there are of a thing that is for this, unless its kind is listed otherwise:
    /// one of what runs alone, lets through, or holds what is written to it; as many as its
    /// members of a group; and many of what its provider keeps in several places.
    pub const fn copies(self) -> Copies {
        match self {
            Is::Group => Copies::Members,
            Is::Machine | Is::Host | Is::Member | Is::Container => Copies::One,
            Is::Gateway | Is::Database | Is::Cache | Is::Volume => Copies::One,
            _ => Copies::Many,
        }
    }
}

/// The kinds that are kept in several places by their provider though what they are for is
/// mostly one of a kind, and the kinds there is one of though theirs is mostly kept.
const KEPT: [&str; 17] = [
    "k8s/ingress.networking.k8s.io",
    "k8s/gateway.gateway.networking.k8s.io",
    "AWS::EC2::InternetGateway",
    "AWS::EC2::TransitGateway",
    "AWS::EC2::VPCPeeringConnection",
    "AWS::ApiGateway::RestApi",
    "AWS::ApiGatewayV2::Api",
    "AWS::DynamoDB::Table",
    "AWS::EFS::FileSystem",
    "compute.googleapis.com/Router",
    "compute.googleapis.com/VpnGateway",
    "apigateway.googleapis.com/Gateway",
    "vpcaccess.googleapis.com/Connector",
    "spanner.googleapis.com/Instance",
    "firestore.googleapis.com/Database",
    "bigtableadmin.googleapis.com/Instance",
    "k8s/persistentvolume",
];
const LONE: [&str; 2] = ["AWS::Redshift::Cluster", "AWS::OpenSearchService::Domain"];

/// One kind of thing a provider has: the name its records give it, the word people say, and
/// what it is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub provider: Provider,
    pub id: &'static str,
    pub label: &'static str,
    pub is: Is,
}

impl Entry {
    /// The kind a thing of this entry is drawn as.
    pub fn kind(&self) -> Kind {
        let role = self.is.role();
        let [wide, tall, deep] = role.size;
        let kind = Kind::new(self.id).label(self.label).shape(role.shape).size(wide, tall, deep).color(role.color);
        let kind = kind.copies(self.copies());
        match (role.family, self.is) {
            (Family::Place, _) => kind.arrange(Arrange::Pack).open_at(0.02),
            (_, Is::Group) => kind.arrange(Arrange::Stack).open_at(0.012),
            (_, Is::Member) => kind.arrange(Arrange::Row),
            _ => kind,
        }
    }
}

impl Entry {
    /// How many there are of a thing of this kind: what its purpose says, unless the kind is
    /// one that differs.
    pub fn copies(&self) -> Copies {
        match (KEPT.contains(&self.id), LONE.contains(&self.id)) {
            (true, _) => Copies::Many,
            (_, true) => Copies::One,
            _ => self.is.copies(),
        }
    }
}

/// The entry for a kind, by the name its provider's records give it.
pub fn entry(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|entry| entry.id == id)
}

/// The kinds of one provider, or of all of them.
pub fn kinds(provider: Option<Provider>) -> Vec<Delta> {
    let wanted = |entry: &&Entry| provider.is_none_or(|provider| entry.provider == provider);
    ENTRIES.iter().filter(wanted).map(|entry| Delta::Kind(entry.kind())).collect()
}

const LEGEND: &str = "legend";
const FAMILY: &str = "legend/family";

/// A world that shows every kind of thing one provider has, each standing with the others of
/// its family, named by what it is for.
pub fn legend(provider: Provider) -> Vec<Delta> {
    let hall = Kind::new(LEGEND).shape(Shape::Hall).arrange(Arrange::Pack).size(12.0, 0.4, 12.0).color(0x2E333D);
    let isle = Kind::new(FAMILY).label("family").shape(Shape::Isle).arrange(Arrange::Pack).size(5.0, 0.4, 5.0);
    let mut told = vec![Delta::Kind(hall.open_at(1e-4)), Delta::Kind(isle.group_by("family").open_at(1e-4))];
    told.extend(kinds(Some(provider)));
    let root = format!("legend/{}", provider.word());
    told.push(Delta::Put(Entity::new(&root, LEGEND).named(provider.name())));
    for family in Family::ALL {
        let of_family: Vec<&Entry> =
            ENTRIES.iter().filter(|entry| entry.provider == provider && entry.is.role().family == family).collect();
        if of_family.is_empty() {
            continue;
        }
        let island = format!("{root}/{}", family.name());
        let mut ground = Entity::new(&island, FAMILY).named(family.name()).inside(&root);
        ground.attrs.insert("family".into(), family.name().into());
        told.push(Delta::Put(ground));
        for (at, entry) in of_family.into_iter().enumerate() {
            let role = entry.is.role();
            let mut thing = Entity::new(format!("{island}/{at}"), entry.id).named(role.name).inside(&island);
            thing.status = Status::Ok;
            thing.load = Some(0.3 + 0.1 * (at % 5) as f32);
            thing.attrs.insert("recorded as".into(), entry.id.into());
            thing.attrs.insert("drawn as".into(), role.about.into());
            told.push(Delta::Put(thing));
        }
    }
    told
}

/// The legend of one provider as a source: said once, it does not change.
pub struct Legend(pub Provider);

impl Source for Legend {
    fn name(&self) -> String {
        format!("{} legend", self.0.name())
    }

    fn run(self: Box<Self>, port: Port) {
        let told = port.send(legend(self.0)) && port.state(&self.name(), SourceState::Live);
        while told && port.requests.recv().is_ok() {}
    }
}
