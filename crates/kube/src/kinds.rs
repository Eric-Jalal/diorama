use diorama_model::{Arrange, Delta, Kind, Shape};

pub const CLUSTER: &str = "cluster";
pub const NODE: &str = "node";
pub const PENDING: &str = "unscheduled";
pub const POD: &str = "pod";
pub const CONTAINER: &str = "container";
pub const SIDECAR: &str = "sidecar";
pub const INIT: &str = "init";
pub const SERVICE: &str = "service";
pub const INGRESS: &str = "ingress";
pub const ROUTES: &str = "routes";

const SPACE: &str = "namespace";

/// A cluster is a hall, a node a rack that stands in it, a pod a unit of the rack. A pod holds its
/// containers in a row: shipping containers, with a sidecar hitched beside the one it serves and
/// an init container as a card that is done. A service is a hub over the pods it routes to, an
/// ingress a gate over the services.
pub fn kinds() -> Vec<Delta> {
    [
        Kind::new(CLUSTER).shape(Shape::Hall).size(12.0, 0.4, 12.0).color(0x39404D).open_at(0.02),
        Kind::new(NODE)
            .shape(Shape::Rack)
            .arrange(Arrange::Stack)
            .size(1.9, 3.2, 1.3)
            .color(0x566074)
            .order(1)
            .open_at(0.03),
        Kind::new(PENDING).size(3.0, 0.3, 3.0).color(0x6A5A36),
        Kind::new(POD).shape(Shape::Unit).arrange(Arrange::Row).size(1.3, 0.5, 1.15).group_by(SPACE),
        Kind::new(CONTAINER).shape(Shape::Crate).size(0.82, 0.36, 0.96).group_by(SPACE),
        Kind::new(SIDECAR).shape(Shape::Clip).size(0.44, 0.27, 0.72).color(0x8E96A8).order(1),
        Kind::new(INIT).shape(Shape::Card).size(0.15, 0.3, 0.6).color(0x6C7384).order(2),
        Kind::new(SERVICE).shape(Shape::Hub).size(1.5, 0.55, 1.5).group_by(SPACE).plane(1),
        Kind::new(INGRESS).shape(Shape::Gate).size(1.9, 1.7, 0.6).group_by(SPACE).plane(2),
    ]
    .map(Delta::Kind)
    .into()
}
