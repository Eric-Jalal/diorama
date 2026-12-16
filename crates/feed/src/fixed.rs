use crate::lines::written;
use diorama_model::{Port, Source, SourceState, World};

/// A world given whole, as the text a file would hold. It is said once and does not change.
pub struct Fixed {
    name: String,
    text: String,
}

impl Fixed {
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Fixed {
        Fixed { name: name.into(), text: text.into() }
    }
}

impl Source for Fixed {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn run(self: Box<Self>, port: Port) {
        let told = match written(&self.text) {
            Ok(world) => port.send(World::new().toward(&world)) && port.state(&self.name, SourceState::Live),
            Err(reason) => port.state(&self.name, SourceState::Failed { reason }),
        };
        while told && port.requests.recv().is_ok() {}
    }
}
