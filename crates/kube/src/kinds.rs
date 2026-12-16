use diorama_model::{Delta, Kind, Shape};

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

pub fn kinds() -> Vec<Delta> {
    [
        Kind::new(CLUSTER).size(12.0, 0.4, 12.0).color(0x252A33).open_at(0.02),
        Kind::new(NODE).size(4.0, 0.5, 4.0).color(0x3A4252).order(1).open_at(0.045),
        Kind::new(PENDING).size(3.0, 0.3, 3.0).color(0x4A3F26),
        Kind::new(POD).size(1.3, 1.1, 1.3).group_by(SPACE),
        Kind::new(CONTAINER).group_by(SPACE),
        Kind::new(SIDECAR).size(0.6, 0.75, 0.6).color(0x8E96A8).order(1),
        Kind::new(INIT).size(0.6, 0.3, 0.6).color(0x5A6070).order(2),
        Kind::new(SERVICE).shape(Shape::Sphere).size(1.5, 1.5, 1.5).group_by(SPACE).plane(1),
        Kind::new(INGRESS).shape(Shape::Octahedron).size(1.9, 1.9, 1.9).group_by(SPACE).plane(2),
    ]
    .map(Delta::Kind)
    .into()
}
