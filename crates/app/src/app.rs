use crate::camera::Camera;
use crate::feeds::Feeds;
use crate::hud::{Hud, Pointer};
use crate::stage::{Edges, Sight, Stage};
use diorama_layout::View;
use diorama_model::{Key, Request, Source};
use diorama_render::{Eye, Font, Frame, Light, Painter, Script};
use glam::Vec3;

const HINT: &str = "drag orbit · right-drag pan · scroll zoom · click select · double-click dive · / search · n next trouble · p next pressure · s next single point · x next way in · v view · e edges · esc back";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Back,
    Enter,
    Erase,
    Move(f32, f32),
    Letter(char),
}

pub struct App {
    pub stage: Stage,
    pub camera: Camera,
    pub hud: Hud,
    pub feeds: Feeds,
    pub frame: Frame,
    pub screen: [f32; 2],
    pub scale: f32,
    pub cursor: [f32; 2],
    painter: Painter,
    script: Script,
    time: f32,
    homed: bool,
    /// The view was changed and the camera has not yet gone home in the new one.
    moved: bool,
    asked: f32,
    pace: f32,
}

impl App {
    pub fn new(font: Font, script: Script, sources: Vec<Box<dyn Source>>) -> App {
        // Every world knows the kinds of the catalogue, so a source may name a thing as its
        // provider's records do and say no more about how it is drawn.
        let mut stage = Stage::new();
        stage.world.apply_all(diorama_catalog::kinds(None));
        App {
            stage,
            camera: Camera::new(),
            hud: Hud::default(),
            feeds: Feeds::start(sources),
            frame: Frame::default(),
            screen: [1280.0, 800.0],
            scale: 1.0,
            cursor: [-1.0, -1.0],
            painter: Painter::new(font),
            script,
            time: 0.0,
            homed: false,
            moved: false,
            asked: 0.0,
            pace: 1.0 / 60.0,
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.time += dt;
        self.pace += (dt - self.pace) * 0.05;
        for (key, detail) in self.feeds.drain(&mut self.stage.world) {
            if self.stage.selected.as_deref() == Some(key.as_str()) {
                self.hud.detail = Some((key, detail));
            }
        }
        self.camera.step(dt);
        self.stage.update(dt, self.camera.position());
        // A world laid out anew is another size: the camera goes home in it, once it stands.
        if self.moved && self.stage.settled() {
            self.moved = false;
            self.home();
        }
        if !self.homed && !self.stage.is_empty() {
            self.homed = true;
            self.home();
            self.camera.settle();
            self.stage.update(0.0, self.camera.position());
        }
        self.camera.world(self.stage.reach().1);
        self.asked += dt;
        if self.asked > 4.0 {
            self.asked = 0.0;
            if let Some(key) = self.stage.selected.clone() {
                self.feeds.ask(Request::Detail { key });
            }
        }
        self.stage.hovered = match self.on_stage() {
            true => self.under().map(|(key, _)| key),
            false => None,
        };

        self.frame.clear();
        self.frame.light = Light { focus: self.camera.focus(), reach: self.camera.span() };
        self.painter.clear();
        let (right, up) = self.camera.frame_of_sight();
        let sight = Sight {
            eye: self.camera.position(),
            right,
            up,
            focal: self.camera.focal(self.screen[1]),
            scale: self.scale,
        };
        self.stage.draw(&mut self.frame, &mut self.painter, &self.script, &sight);
        let note = format!("{HINT}     {:.0} fps · {} solids", 1.0 / self.pace.max(1e-4), self.stage.solids());
        let pointer = Pointer { screen: self.screen, scale: self.scale, cursor: self.cursor };
        self.hud.paint(&mut self.painter, &self.stage, &self.feeds, &pointer, &note);
        std::mem::swap(&mut self.frame.quads, &mut self.painter.quads);
    }

    pub fn eye(&self) -> Eye {
        self.camera.eye(self.screen, self.time)
    }

    /// Lays the world out in another view, and goes home in it.
    pub fn look(&mut self, view: View) {
        if view != self.stage.view() {
            self.stage.look(view);
            self.moved = true;
        }
    }

    pub fn home(&mut self) {
        let (center, reach) = self.stage.reach();
        self.camera.frame(center, reach * 0.7);
    }

    fn on_stage(&self) -> bool {
        let inside = (0..2).all(|axis| self.cursor[axis] >= 0.0 && self.cursor[axis] < self.screen[axis]);
        inside && !self.hud.covers(self.cursor)
    }

    fn under(&self) -> Option<(Key, Vec3)> {
        let (origin, direction) = self.camera.ray(self.cursor, self.screen);
        self.stage.pick(origin, direction)
    }

    fn ground(&self) -> Option<Vec3> {
        let (origin, direction) = self.camera.ray(self.cursor, self.screen);
        (direction.y < -1e-4).then(|| origin - direction * (origin.y / direction.y))
    }

    pub fn choose(&mut self, key: Option<Key>, fly: bool) {
        self.hud.forget();
        self.asked = 0.0;
        self.stage.selected = key.clone();
        let Some(key) = key else {
            return;
        };
        if let (true, Some((center, radius))) = (fly, self.stage.place(&key)) {
            self.camera.frame(center, radius * 2.0);
        }
        self.feeds.ask(Request::Detail { key });
    }

    pub fn dive(&mut self, key: Key) {
        self.stage.pin(&key);
        self.choose(Some(key.clone()), false);
        if let Some((center, radius)) = self.stage.place(&key) {
            let room = if self.stage.world.child_count(&key) > 0 { 1.05 } else { 3.2 };
            self.camera.frame(center, radius * room);
        }
        self.feeds.ask(Request::Open { key });
    }

    pub fn back(&mut self) {
        if self.hud.search.take().is_some() {
            return;
        }
        match self.stage.selected.clone() {
            Some(key) => {
                self.stage.unpin(&key);
                let parent = self.stage.world.parent(&key).map(|parent| parent.key.clone());
                match parent {
                    Some(parent) => self.choose(Some(parent), true),
                    None => {
                        self.choose(None, false);
                        self.home();
                    }
                }
            }
            None => self.home(),
        }
    }

    pub fn click(&mut self, twice: bool) {
        if self.hud.fold(self.cursor) {
            return;
        }
        if let Some(key) = self.hud.click(self.cursor) {
            self.hud.search = None;
            self.choose(Some(key), true);
        } else if self.on_stage() {
            match (self.under(), twice) {
                (Some((key, _)), true) => self.dive(key),
                (Some((key, _)), false) => self.choose(Some(key), false),
                (None, false) => self.choose(None, false),
                (None, true) => {}
            }
        }
    }

    pub fn drag(&mut self, across: f32, down: f32, pan: bool) {
        match pan {
            true => self.camera.pan(across, down, self.screen[1]),
            false => self.camera.orbit(across, down),
        }
    }

    pub fn zoom(&mut self, factor: f32) {
        if self.on_stage() {
            let toward = self.under().map(|(_, point)| point).or_else(|| self.ground());
            self.camera.zoom(factor, toward);
        }
    }

    pub fn slide(&mut self, across: f32, down: f32) {
        match self.hud.covers(self.cursor) {
            true => self.hud.wheel(-down),
            false => self.camera.pan(across, down, self.screen[1]),
        }
    }

    pub fn press(&mut self, press: Press) {
        if let Some(query) = &mut self.hud.search {
            match press {
                Press::Letter(letter) => query.push(letter),
                Press::Erase => {
                    query.pop();
                }
                Press::Enter => {
                    let first = self.hud.first.clone();
                    self.hud.search = None;
                    if first.is_some() {
                        self.choose(first, true);
                    }
                }
                Press::Back => self.hud.search = None,
                Press::Move(..) => {}
            }
            return;
        }
        let stride = 70.0 * self.scale;
        match press {
            Press::Back => self.back(),
            Press::Move(across, down) => self.camera.pan(-across * stride, -down * stride, self.screen[1]),
            Press::Letter('/') => self.hud.search = Some(String::new()),
            Press::Letter('h') => self.home(),
            Press::Letter('v') => self.look(self.stage.view().next()),
            Press::Letter('f') => match self.stage.selected.clone() {
                Some(key) => self.choose(Some(key), true),
                None => self.home(),
            },
            Press::Letter('e') => {
                self.stage.edges = match self.stage.edges {
                    Edges::All => Edges::Chosen,
                    Edges::Chosen => Edges::Hidden,
                    Edges::Hidden => Edges::All,
                }
            }
            Press::Letter('n') => self.trouble(),
            Press::Letter('p') => self.pressure(),
            Press::Letter('x') => {
                let keys = self.stage.ways_in();
                self.walk(&keys);
            }
            Press::Letter('s') => {
                let keys: Vec<Key> = self.stage.singles().iter().map(|single| single.key.clone()).collect();
                self.walk(&keys);
            }
            Press::Letter('[') => self.stretch(-1),
            Press::Letter(']') => self.stretch(1),
            Press::Letter('\\') => self.stretch(0),
            Press::Letter('+' | '=') => self.camera.zoom(0.8, None),
            Press::Letter('-') => self.camera.zoom(1.25, None),
            Press::Enter => {
                if let Some(key) = self.stage.selected.clone() {
                    self.dive(key);
                }
            }
            Press::Letter(_) | Press::Erase => {}
        }
    }

    /// Asks the sources that know of time for another stretch of it: half a stretch back, half
    /// a stretch on, or the one that ends now and moves on with it.
    fn stretch(&mut self, way: i8) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as i64);
        if let Some((_, tally)) = self.feeds.tallies.first() {
            let (from, to) = crate::hud::moved(tally, way, now);
            self.feeds.ask(Request::Window { from, to });
        }
    }

    fn trouble(&mut self) {
        let troubled = self.stage.troubles();
        self.walk(&troubled);
    }

    /// Goes to where the pressure is: the far end of each pressed line, the hardest pressed first.
    fn pressure(&mut self) {
        let keys: Vec<Key> = self.stage.pressure_points();
        self.walk(&keys);
    }

    /// Chooses the next of a list after the one that is chosen, and the first if none of them is.
    fn walk(&mut self, keys: &[Key]) {
        let at = self.stage.selected.as_ref().and_then(|key| keys.iter().position(|other| other == key));
        let next = at.map_or(0, |at| (at + 1) % keys.len().max(1));
        if let Some(key) = keys.get(next) {
            self.choose(Some(key.clone()), true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use diorama_kube::{NODE, POD, Sim};
    use diorama_model::{Delta, Status};
    use diorama_render::{Atlas, Field};
    use std::time::Duration;

    fn run(app: &mut App, frames: usize) {
        (0..frames).for_each(|_| app.tick(1.0 / 30.0));
    }

    fn app(warm: usize) -> App {
        let sim = Sim::new("demo", 6, 7).warmed(warm).every(Duration::from_secs(3600));
        let mut app = App::new(Atlas::build(26.0).font, Field::build().script, vec![Box::new(sim)]);
        (app.screen, app.scale) = ([1600.0, 1000.0], 2.0);
        assert!(app.feeds.wait(&mut app.stage.world, Duration::from_secs(10)));
        run(&mut app, 60);
        app
    }

    fn keys(app: &App, kind: &str) -> Vec<Key> {
        app.stage.world.entities().filter(|entity| entity.kind == kind).map(|entity| entity.key.clone()).collect()
    }

    fn point_at(app: &mut App, key: &str) -> bool {
        let (center, _) = app.stage.place(key).unwrap();
        let seen = app.eye().project.project_point3(center);
        app.cursor = [(seen.x * 0.5 + 0.5) * app.screen[0], (0.5 - seen.y * 0.5) * app.screen[1]];
        app.tick(1.0 / 30.0);
        app.stage.hovered.as_deref() == Some(key)
    }

    fn a_pod_in_sight(app: &mut App) -> Key {
        let pods = keys(app, POD);
        pods.into_iter().find(|pod| point_at(app, pod)).expect("some pod can be pointed at")
    }

    #[test]
    fn the_first_world_is_framed_whole() {
        let mut app = app(0);
        assert!(app.stage.solids() > 6, "{} solids", app.stage.solids());
        assert!(app.stage.selected.is_none() && app.stage.hovered.is_none());
        for node in keys(&app, NODE) {
            let (center, _) = app.stage.place(&node).unwrap();
            let seen = app.eye().project.project_point3(center);
            assert!(seen.x.abs() < 1.0 && seen.y.abs() < 1.0, "{node} is off screen at {seen}");
        }
        run(&mut app, 5);
        assert!(app.frame.quads.len() > 20 && app.frame.solids.iter().any(|solids| !solids.is_empty()));
    }

    #[test]
    fn a_plain_link_that_leaves_its_network_is_counted_as_stray() {
        use diorama_feed::Fixed;
        let estate = include_str!("../../../examples/estate/estate.jsonl");
        let quiet = Duration::from_secs(3600);
        let sources: Vec<Box<dyn Source>> = vec![
            Box::new(Fixed::new("estate", estate)),
            Box::new(Sim::new("prod", 3, 7).every(quiet).inside("net/prod/private")),
            Box::new(Sim::new("dev", 2, 8).every(quiet).inside("net/dev/apps")),
        ];
        let mut app = App::new(Atlas::build(26.0).font, Field::build().script, sources);
        (app.screen, app.scale) = ([1600.0, 1000.0], 2.0);
        assert!(app.feeds.wait(&mut app.stage.world, Duration::from_secs(10)));
        app.feeds.quiet(&mut app.stage.world, Duration::from_millis(300), Duration::from_secs(10));
        run(&mut app, 30);
        assert_eq!(app.stage.stray(), 1, "anyone on the internet reaches the dev database, and nothing else strays");
        // The two stores of the estate, seen from outside: one behind two guards, one behind none.
        let stores: Vec<Key> =
            app.stage.world.entities().map(|thing| thing.key.clone()).filter(|key| app.stage.keeps(key)).collect();
        assert_eq!(stores, ["net/dev/apps/db".to_string(), "net/prod/private/orders".to_string()]);
        assert_eq!(
            app.stage.ways_in().first(),
            Some(&stores[0]),
            "the store one step from outside is the first way in"
        );
        assert!(app.stage.guards(&stores[0]).is_empty(), "and no one thing stands before it");
        assert_eq!(app.stage.reached(&stores[1]).map(|(steps, _)| steps), Some(3));
        let guards = app.stage.guards(&stores[1]);
        assert_eq!(
            guards,
            ["net/prod/public/lb".to_string(), "k8s/prod".to_string()],
            "the balancer, then the cluster"
        );
        assert!(
            guards.iter().all(|guard| app.stage.guarded(guard) == [stores[1].clone()]),
            "each guards that store alone"
        );
        let cluster = app.stage.world.get("k8s/prod").unwrap();
        assert_eq!(cluster.parent.as_deref(), Some("net/prod/private"), "the cluster stands in its subnet");
        assert!(app.frame.lines.iter().any(|line| line.form == 1.0), "the interconnect is drawn as a pipe");
        assert!(app.frame.lines.iter().any(|line| line.form == 2.0), "the vpn is drawn as a tunnel");
        app.stage.world.apply(Delta::Unlink(diorama_model::Relation::new(
            "net/internet/anyone",
            "net/dev/apps/db",
            "reaches",
        )));
        run(&mut app, 30);
        assert_eq!(app.stage.stray(), 0);
    }

    #[test]
    fn pointing_hovers_and_a_click_selects() {
        let mut app = app(0);
        let pod = a_pod_in_sight(&mut app);
        app.click(false);
        assert_eq!(app.stage.selected.as_deref(), Some(pod.as_str()));
        run(&mut app, 3);
        let chosen = app.frame.solids.iter().flatten().filter(|solid| solid.mark[0] > 0.5).count();
        assert_eq!(chosen, 1, "exactly the selected thing is outlined");
    }

    #[test]
    fn details_arrive_for_what_is_selected() {
        let mut app = app(0);
        let pod = a_pod_in_sight(&mut app);
        app.click(false);
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(5));
            app.tick(1.0 / 30.0);
            if app.hud.detail.is_some() {
                break;
            }
        }
        assert_eq!(app.hud.detail.as_ref().map(|(key, _)| key.as_str()), Some(pod.as_str()));
        app.choose(None, false);
        assert!(app.hud.detail.is_none());
    }

    #[test]
    fn a_double_click_dives_in_and_escape_climbs_out() {
        let mut app = app(0);
        let pod = a_pod_in_sight(&mut app);
        let before = app.stage.solids();
        app.click(true);
        run(&mut app, 60);
        assert_eq!(app.stage.selected.as_deref(), Some(pod.as_str()));
        assert!(app.stage.solids() > before, "the pod opened: {} then {}", before, app.stage.solids());
        let around: Vec<Key> = app.stage.world.ancestors(&pod).map(|entity| entity.key.clone()).collect();
        let kinds: Vec<&str> = around.iter().map(|key| app.stage.world.get(key).unwrap().kind.as_str()).collect();
        assert_eq!(kinds.len(), 3, "a pod stands in a rack, on an island, in a cluster: {kinds:?}");
        assert_eq!((kinds[1], kinds[2]), ("namespace", "cluster"));
        for outer in &around {
            app.press(Press::Back);
            assert_eq!(app.stage.selected.as_deref(), Some(outer.as_str()), "back climbs out one thing at a time");
        }
        app.press(Press::Back);
        assert!(app.stage.selected.is_none());
        app.press(Press::Back);
        assert!(app.stage.selected.is_none());
    }

    /// The lines of the last frame that are links: all but the rings that mark what there is
    /// only one of.
    fn links(app: &App) -> Vec<diorama_render::Line> {
        let mark = diorama_render::hex(crate::stage::BUILT).map(|part| part * 2.4);
        let marks = |line: &&diorama_render::Line| {
            line.color[..3].iter().zip(mark).all(|(one, other)| (one - other).abs() < 1e-4)
        };
        app.frame.lines.iter().filter(|line| !marks(line)).copied().collect()
    }

    #[test]
    fn a_tie_to_a_node_is_drawn_only_when_one_of_its_ends_is_chosen() {
        let mut app = app(0);
        // A tie that is drawn is drawn as a link of what is chosen: in its bright colour.
        let lit = diorama_render::hex(0xDDFD02).map(|part| part * 2.4);
        let bright = move |line: &&diorama_render::Line| {
            line.color[..3].iter().zip(lit).all(|(one, other)| (one - other).abs() < 1e-4)
        };
        let dashed = move |app: &App| app.frame.lines.iter().filter(bright).count();
        let ties = app.stage.world.relations().filter(|tie| tie.kind == diorama_kube::RUNS).count();
        assert!(ties > 30, "every pod is tied to the node it runs on: {ties}");
        assert_eq!(dashed(&app), 0, "and none of the ties is drawn");
        let node = keys(&app, NODE).remove(0);
        app.choose(Some(node.clone()), false);
        run(&mut app, 5);
        let lit = dashed(&app);
        assert!(lit > 0, "choosing a node lights the way to what runs on it");
        let rack = app.stage.world.relations_of(&node).next().map(|tie| tie.other(&node).to_string()).unwrap();
        let rack = app.stage.world.parent(&rack).unwrap().key.clone();
        app.choose(Some(rack), false);
        run(&mut app, 5);
        assert!(dashed(&app) > 0, "and choosing a rack lights the way to the nodes its pods run on");
        app.choose(None, false);
        run(&mut app, 5);
        assert_eq!(dashed(&app), 0);
    }

    #[test]
    fn ground_too_far_to_carry_its_name_gets_a_sign_and_signs_keep_apart() {
        let mut app = app(0);
        run(&mut app, 5);
        // The dark plate behind each sign, as it lies on the screen.
        let backings = |app: &App| -> Vec<[f32; 4]> {
            let project = app.eye().project;
            let pixel = |place: glam::Vec3| {
                let seen = project.project_point3(place);
                [(seen.x * 0.5 + 0.5) * app.screen[0], (0.5 - seen.y * 0.5) * app.screen[1]]
            };
            let dark = |label: &&diorama_render::Label| label.round >= 0.0 && label.color[0] < 0.02;
            let lies = |label: &diorama_render::Label| {
                let corner = glam::Vec3::from(label.corner);
                let far = corner + glam::Vec3::from(label.right) * label.wide + glam::Vec3::from(label.up) * label.tall;
                let (one, other) = (pixel(corner), pixel(far));
                [one[0].min(other[0]), one[1].min(other[1]), one[0].max(other[0]), one[1].max(other[1])]
            };
            app.frame.signs.iter().filter(dark).map(lies).collect()
        };
        let signs = backings(&app);
        let islands = keys(&app, "namespace").len();
        assert!(signs.len() >= islands - 1, "from the home view the islands are named: {} of {islands}", signs.len());
        for (at, one) in signs.iter().enumerate() {
            assert!(one[2] - one[0] > 60.0 && one[3] - one[1] > 20.0, "a sign is large enough to read: {one:?}");
            for other in &signs[at + 1..] {
                let apart = one[2] <= other[0] || other[2] <= one[0] || one[3] <= other[1] || other[3] <= one[1];
                assert!(apart, "no sign lies over another: {one:?} and {other:?}");
            }
        }
        assert!(app.frame.signs.iter().any(|label| label.round < 0.0), "a sign is written on");
    }

    #[test]
    fn a_click_on_nothing_lets_go() {
        let mut app = app(0);
        let pod = a_pod_in_sight(&mut app);
        app.click(false);
        app.cursor = [3.0, 520.0];
        app.tick(1.0 / 30.0);
        assert!(app.under().is_none() && app.stage.hovered.is_none());
        app.click(true);
        assert_eq!(app.stage.selected.as_deref(), Some(pod.as_str()), "a double click on nothing changes nothing");
        app.click(false);
        assert!(app.stage.selected.is_none());
    }

    #[test]
    fn search_finds_and_enter_goes_there() {
        let mut app = app(0);
        app.press(Press::Letter('/'));
        "kafkq".chars().for_each(|letter| app.press(Press::Letter(letter)));
        app.press(Press::Erase);
        app.press(Press::Letter('a'));
        assert_eq!(app.hud.search.as_deref(), Some("kafka"));
        app.press(Press::Letter('h'));
        app.press(Press::Erase);
        run(&mut app, 2);
        let first = app.hud.first.clone().expect("something is called kafka");
        assert_eq!(app.stage.world.get(&first).unwrap().name, "kafka");
        app.press(Press::Enter);
        assert!(app.hud.search.is_none());
        assert_eq!(app.stage.selected, Some(first));

        app.press(Press::Letter('/'));
        app.press(Press::Letter('z'));
        app.press(Press::Back);
        assert!(app.hud.search.is_none() && app.stage.selected.is_some());
    }

    #[test]
    fn n_walks_through_what_is_wrong_worst_first() {
        let mut app = app(0);
        app.press(Press::Letter('n'));
        assert!(app.stage.selected.is_none(), "nothing is wrong yet");
        let (pods, nodes) = (keys(&app, POD), keys(&app, NODE));
        for (key, status) in [(&nodes[1], Status::Warn), (&pods[4], Status::Error), (&pods[2], Status::Error)] {
            let mut entity = app.stage.world.get(key).unwrap().clone();
            entity.status = status;
            app.stage.world.apply(Delta::Put(entity));
        }
        run(&mut app, 10);
        let troubled = app.stage.troubles();
        assert_eq!(troubled, [pods[2].clone(), pods[4].clone(), nodes[1].clone()]);
        for expected in [&pods[2], &pods[4], &nodes[1], &pods[2]] {
            app.press(Press::Letter('n'));
            assert_eq!(app.stage.selected.as_ref(), Some(expected));
        }
    }

    #[test]
    fn a_link_in_the_card_leads_to_that_thing() {
        let mut app = app(0);
        let pod = keys(&app, POD).remove(0);
        app.choose(Some(pod.clone()), true);
        run(&mut app, 3);
        let node = app.stage.world.parent(&pod).unwrap().key.clone();
        let spots =
            (0..200).flat_map(|row| (0..40).map(move |column| [900.0 + column as f32 * 17.0, row as f32 * 5.0]));
        let link = spots
            .clone()
            .find(|&spot| app.hud.click(spot).as_ref() == Some(&node))
            .expect("the card links to the node");
        assert!(app.hud.covers(link));
        app.cursor = link;
        app.zoom(0.5);
        app.click(false);
        assert_eq!(app.stage.selected, Some(node));
    }

    #[test]
    fn keys_move_the_camera_and_switch_the_edges() {
        let mut app = app(0);
        let before = app.camera.position();
        app.press(Press::Move(1.0, 0.0));
        app.press(Press::Letter('-'));
        run(&mut app, 30);
        assert!(app.camera.position().distance(before) > 1.0);
        let lines = links(&app).len();
        assert!(lines > 0);
        app.press(Press::Letter('e'));
        run(&mut app, 2);
        assert_eq!(links(&app).len(), 0, "with nothing chosen, only chosen edges means none");
        app.press(Press::Letter('e'));
        app.press(Press::Letter('e'));
        run(&mut app, 2);
        assert_eq!(links(&app).len(), lines);
        app.press(Press::Letter('h'));
        run(&mut app, 90);
        assert!(app.camera.position().distance(before) < 1.5);
    }

    #[test]
    fn p_walks_to_where_the_pressure_is_hardest_first() {
        use diorama_model::{Flow, Relation};
        let mut app = app(0);
        app.press(Press::Letter('p'));
        assert!(app.stage.selected.is_none(), "nothing is pressed yet");
        let nodes = keys(&app, NODE);
        for (from, to, pressure) in [(0, 1, 0.8), (0, 2, 0.97), (1, 3, 0.4)] {
            let link = Relation::new(&nodes[from], &nodes[to], "feeds");
            app.stage.world.apply(Delta::Flow(Flow::new(&link, 10.0).pressed(pressure)));
        }
        run(&mut app, 10);
        assert_eq!(app.stage.pressed(), 2);
        for expected in [&nodes[2], &nodes[1], &nodes[2]] {
            app.press(Press::Letter('p'));
            assert_eq!(app.stage.selected.as_ref(), Some(expected));
        }
    }

    #[test]
    fn s_walks_the_single_points_and_the_card_says_what_each_would_take_with_it() {
        let mut app = app(0);
        let singles: Vec<Key> = app.stage.singles().iter().map(|single| single.key.clone()).collect();
        assert!(singles.len() >= 2, "the simulated cluster has things that fail alone");
        let most = app.stage.singles()[0].cut.len();
        assert!(
            app.stage.singles().iter().all(|single| single.cut.len() <= most),
            "the one with the most to lose first"
        );
        for expected in [&singles[0], &singles[1]] {
            app.press(Press::Letter('s'));
            assert_eq!(app.stage.selected.as_ref(), Some(expected));
        }
    }

    #[test]
    fn x_walks_the_ways_in() {
        let mut app = app(0);
        let doors = app.stage.ways_in();
        assert_eq!(doors.len(), 3, "the simulated cluster has no outside, so its ingresses are the ways in");
        let ingress = keys(&app, diorama_kube::INGRESS);
        assert!(doors.iter().all(|door| ingress.contains(door)));
        app.press(Press::Letter('x'));
        assert_eq!(app.stage.selected.as_ref(), Some(&doors[0]));
        let pod = keys(&app, POD).remove(0);
        let (steps, way) = app.stage.reached(&pod).unwrap();
        assert!(
            steps >= 3 && way.first().is_some_and(|first| ingress.contains(first)),
            "a pod is reached through an ingress: {way:?}"
        );
        let rack = app.stage.world.parent(&pod).unwrap().key.clone();
        let near = app.stage.reached(&rack).map(|(near, _)| near);
        assert!(near.is_some_and(|near| near <= steps), "its rack is as near as its nearest pod: {near:?}");
        let cluster = app.stage.world.roots().next().unwrap().key.clone();
        let (nearest, way) = app.stage.reached(&cluster).unwrap();
        assert_eq!((nearest, way.len()), (1, 1), "and the cluster as near as its ingresses: {way:?}");
        assert!(ingress.contains(&way[0]));
    }

    #[test]
    fn v_lays_the_same_world_out_as_a_country_and_back() {
        let mut app = app(0);
        let drawn = |app: &App| app.frame.solids.iter().map(Vec::len).sum::<usize>();
        // Every namespace is an island, and so is the group of machines.
        let islands = keys(&app, diorama_kube::NAMESPACE).len() + keys(&app, diorama_kube::MACHINES).len();
        let pod = keys(&app, POD).remove(0);
        let rack = app.stage.world.parent(&pod).unwrap().key.clone();
        let (things, city, stood) = (app.stage.world.len(), app.stage.reach().1, app.stage.place(&rack).unwrap().0);
        assert_eq!(
            (app.stage.view(), drawn(&app)),
            (View::City, app.stage.solids()),
            "in the city all that is shown is drawn"
        );

        app.press(Press::Letter('v'));
        assert!(!app.stage.settled(), "the world has yet to move");
        run(&mut app, 40);
        assert!(app.stage.view() == View::Country && app.stage.settled());
        assert_eq!(app.stage.world.len(), things, "it is the same world");
        let country = app.stage.reach().1;
        assert!(country > 1.15 * city, "and a wider one: {country} against {city}");
        assert!(app.stage.place(&rack).unwrap().0.distance(stood) > 0.5, "its things have moved");
        assert_eq!(drawn(&app), app.stage.solids() - islands, "the islands are open ground: shown, and not drawn");
        let seen = app.eye();
        let (middle, reach) = app.stage.reach();
        let spot = seen.project.project_point3(middle);
        assert!(spot.x.abs() < 0.35 && spot.y.abs() < 0.5, "the camera has gone home in it: {spot:?} for {reach}");

        app.press(Press::Letter('v'));
        run(&mut app, 40);
        assert!(app.stage.view() == View::City && (app.stage.reach().1 - city).abs() < 1e-3, "and back again");
        assert!(app.stage.place(&rack).unwrap().0.distance(stood) < 1e-3);
    }

    /// The figures of the simulated cluster as it stands when the program is started with
    /// `--plain`: twelve nodes, the seed seven, at rest. Documents and frames quote them.
    #[test]
    fn the_simulated_cluster_at_rest_has_the_figures_that_are_quoted_of_it() {
        let sim = Sim::new("demo", 12, 7).every(Duration::from_secs(3600));
        let mut app = App::new(Atlas::build(26.0).font, Field::build().script, vec![Box::new(sim)]);
        (app.screen, app.scale) = ([1600.0, 1000.0], 2.0);
        assert!(app.feeds.wait(&mut app.stage.world, Duration::from_secs(10)));
        run(&mut app, 60);
        let count = |kind: &str| keys(&app, kind).len();
        // A frame that is drawn a step or two later shows a few more: the simulation has moved.
        assert_eq!(app.stage.world.len(), 348, "things");
        let workloads: usize = diorama_kube::WORKLOADS.iter().map(|kind| count(kind)).sum();
        assert_eq!(
            (workloads, count(diorama_kube::NAMESPACE), count(NODE)),
            (15, 6, 12),
            "workloads, namespaces, nodes"
        );
        // Four single points, and all four are machines: each carries the only pod of a
        // workload, which no count of replicas shows. What each would take with it, by name.
        let singles = app.stage.singles();
        assert_eq!(singles.len(), 4, "single points");
        let machine =
            |single: &diorama_model::Single| app.stage.world.get(&single.key).is_some_and(|thing| thing.kind == NODE);
        assert!(singles.iter().all(machine), "every single point is a machine");
        let named = |key: &Key| app.stage.world.get(key).map(|thing| thing.label().to_string());
        let mut lost: Vec<String> = singles.iter().flat_map(|single| single.cut.iter().filter_map(named)).collect();
        lost.sort();
        assert_eq!(lost, ["coredns", "grafana", "ingress-nginx", "ops", "prometheus"], "what would be lost");
        assert_eq!(app.stage.ways_in().len(), 3, "ways in");
        assert_eq!(app.stage.world.broken().count(), 0, "at rest no link is broken");
    }

    /// A source that knows of time: it tells a count through a quarter of an hour, and passes
    /// on what it is asked.
    struct Timed(std::sync::mpsc::Sender<Request>, diorama_model::Tally);

    impl Source for Timed {
        fn name(&self) -> String {
            "logs".into()
        }

        fn run(self: Box<Self>, port: diorama_model::Port) {
            let told = port.state("logs", diorama_model::SourceState::Live) && port.tally("logs", self.1.clone());
            for request in port.requests.iter().take_while(|_| told) {
                if self.0.send(request).is_err() {
                    return;
                }
            }
        }
    }

    #[test]
    fn the_keys_of_time_ask_the_sources_for_another_stretch_and_the_strip_is_a_panel() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        let (from, to) = (now - 3_600_000, now - 2_700_000);
        let tally = diorama_model::Tally {
            what: "lines that may announce a fault".into(),
            from,
            step: 10_000,
            steps: 90,
            of: vec![("k8s/demo/elsewhere".into(), vec![3; 90])],
            stretch: (from, to),
            ..Default::default()
        };
        let (asked, heard) = std::sync::mpsc::channel();
        let sim = Sim::new("demo", 6, 7).every(Duration::from_secs(3600));
        let sources: Vec<Box<dyn Source>> = vec![Box::new(sim), Box::new(Timed(asked, tally))];
        let mut app = App::new(Atlas::build(26.0).font, Field::build().script, sources);
        (app.screen, app.scale) = ([1600.0, 1000.0], 2.0);
        assert!(app.feeds.wait(&mut app.stage.world, Duration::from_secs(10)));
        // Before a source has told of time, the keys ask for nothing.
        let mut told = false;
        for _ in 0..200 {
            if !app.feeds.tallies.is_empty() {
                told = true;
                break;
            }
            if app.feeds.tallies.is_empty() {
                app.press(Press::Letter('['));
            }
            run(&mut app, 1);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(told, "the count through time came");
        run(&mut app, 2);
        let windows = |heard: &std::sync::mpsc::Receiver<Request>| -> Vec<(i64, Option<i64>)> {
            std::thread::sleep(Duration::from_millis(50));
            let asked = heard.try_iter().filter_map(|request| match request {
                Request::Window { from, to } => Some((from, to)),
                _ => None,
            });
            asked.collect()
        };
        assert_eq!(windows(&heard), [], "nothing was asked while there was no time to move through");
        // The strip lies over the foot of the screen and is a panel: the pointer on it is not
        // on the stage.
        assert!(app.hud.covers([60.0, 880.0]) && !app.hud.covers([800.0, 500.0]));
        // Half a stretch back, half a stretch on, and to now.
        app.press(Press::Letter('['));
        assert_eq!(windows(&heard), [(from - 450_000, Some(to - 450_000))]);
        app.press(Press::Letter(']'));
        assert_eq!(windows(&heard), [(from + 450_000, Some(to + 450_000))]);
        app.press(Press::Letter('\\'));
        let ended_now = windows(&heard);
        assert_eq!(ended_now.len(), 1);
        let (began, ends) = ended_now[0];
        assert!(ends.is_none() && (now - 900_000 - began).abs() < 5000, "a quarter of an hour that ends now: {began}");
    }
}
