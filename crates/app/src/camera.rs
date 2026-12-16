use diorama_render::Eye;
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    target: Vec3,
    distance: f32,
    turn: f32,
    tilt: f32,
}

impl Pose {
    fn offset(&self) -> Vec3 {
        Vec3::new(self.tilt.cos() * self.turn.sin(), self.tilt.sin(), self.tilt.cos() * self.turn.cos()) * self.distance
    }
}

pub struct Camera {
    now: Pose,
    aim: Pose,
    field: f32,
    reach: f32,
}

impl Camera {
    pub fn new() -> Camera {
        let pose = Pose { target: Vec3::ZERO, distance: 40.0, turn: 0.5, tilt: 0.56 };
        Camera { now: pose, aim: pose, field: 0.75, reach: 100.0 }
    }

    pub fn position(&self) -> Vec3 {
        self.now.target + self.now.offset()
    }

    #[cfg(test)]
    fn target(&self) -> Vec3 {
        self.now.target
    }

    #[cfg(test)]
    fn distance(&self) -> f32 {
        self.now.distance
    }

    /// What the eye looks at, on the ground.
    pub fn focus(&self) -> Vec3 {
        Vec3::new(self.now.target.x, 0.0, self.now.target.z)
    }

    /// How far around the focus the eye can see things worth a shadow.
    pub fn span(&self) -> f32 {
        (self.now.distance * 1.25).min(self.reach * 1.2).max(2.0)
    }

    pub fn focal(&self, height: f32) -> f32 {
        height / (2.0 * (self.field / 2.0).tan())
    }

    pub fn step(&mut self, dt: f32) {
        let ease = 1.0 - (-dt * 9.0).exp();
        self.now.target = self.now.target.lerp(self.aim.target, ease);
        self.now.distance += (self.aim.distance - self.now.distance) * ease;
        self.now.turn += (self.aim.turn - self.now.turn) * ease;
        self.now.tilt += (self.aim.tilt - self.now.tilt) * ease;
    }

    pub fn settle(&mut self) {
        self.now = self.aim;
    }

    pub fn world(&mut self, reach: f32) {
        self.reach = reach.max(1.0);
    }

    pub fn orbit(&mut self, across: f32, down: f32) {
        self.aim.turn -= across * 0.005;
        self.aim.tilt = (self.aim.tilt + down * 0.005).clamp(0.08, 1.5);
    }

    pub fn turn_to(&mut self, turn: f32, tilt: f32) {
        self.aim.turn = turn;
        self.aim.tilt = tilt.clamp(0.08, 1.5);
    }

    pub fn pan(&mut self, across: f32, down: f32, height: f32) {
        let scale = self.aim.distance / self.focal(height);
        let right = Vec3::new(self.aim.turn.cos(), 0.0, -self.aim.turn.sin());
        let ahead = Vec3::new(-self.aim.turn.sin(), 0.0, -self.aim.turn.cos());
        self.aim.target += (ahead * down / self.aim.tilt.sin().max(0.3) - right * across) * scale;
    }

    pub fn zoom(&mut self, factor: f32, toward: Option<Vec3>) {
        let before = self.aim.distance;
        self.aim.distance = (before * factor).clamp(0.6, self.reach * 6.0);
        if let Some(point) = toward {
            self.aim.target += (point - self.aim.target) * (1.0 - self.aim.distance / before);
        }
    }

    pub fn frame(&mut self, center: Vec3, radius: f32) {
        self.aim.target = center;
        self.aim.distance = (radius.max(0.3) / (self.field / 2.0).tan() * 1.35).clamp(0.6, self.reach * 6.0);
    }

    pub fn eye(&self, screen: [f32; 2], time: f32) -> Eye {
        let near = (self.now.distance * 0.03).clamp(0.02, 20.0);
        let lens = Eye::lens(self.field, screen[0] / screen[1].max(1.0), near, near * 30000.0);
        Eye {
            project: lens * Eye::toward(self.position(), self.now.target),
            position: self.position(),
            time,
            screen,
            haze: 0.45 / (self.now.distance * 2.0 + self.reach),
        }
    }

    /// Which way is right and which way is up, as the eye sees it.
    pub fn frame_of_sight(&self) -> (Vec3, Vec3) {
        let forward = (self.now.target - self.position()).normalize();
        let right = forward.cross(Vec3::Y).normalize();
        (right, right.cross(forward))
    }

    pub fn ray(&self, cursor: [f32; 2], screen: [f32; 2]) -> (Vec3, Vec3) {
        let forward = (self.now.target - self.position()).normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward);
        let half = (self.field / 2.0).tan();
        let across = (cursor[0] / screen[0] * 2.0 - 1.0) * half * screen[0] / screen[1];
        let rise = (1.0 - cursor[1] / screen[1] * 2.0) * half;
        (self.position(), (forward + right * across + up * rise).normalize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: [f32; 2] = [1600.0, 1000.0];

    fn settled() -> Camera {
        let mut camera = Camera::new();
        camera.world(50.0);
        camera.frame(Vec3::new(3.0, 1.0, -2.0), 10.0);
        camera.settle();
        camera
    }

    #[test]
    fn the_ray_through_the_middle_of_the_screen_meets_the_target() {
        let camera = settled();
        let (origin, direction) = camera.ray([800.0, 500.0], SCREEN);
        let nearest = origin + direction * camera.distance();
        assert!(nearest.distance(camera.target()) < 1e-3);
    }

    #[test]
    fn a_ray_agrees_with_the_projection() {
        let camera = settled();
        let eye = camera.eye(SCREEN, 0.0);
        for cursor in [[200.0, 150.0], [1400.0, 900.0], [800.0, 20.0]] {
            let (origin, direction) = camera.ray(cursor, SCREEN);
            let seen = eye.project.project_point3(origin + direction * 30.0);
            let pixel = [(seen.x * 0.5 + 0.5) * SCREEN[0], (0.5 - seen.y * 0.5) * SCREEN[1]];
            assert!(
                (pixel[0] - cursor[0]).abs() < 0.5 && (pixel[1] - cursor[1]).abs() < 0.5,
                "{pixel:?} for {cursor:?}"
            );
        }
    }

    #[test]
    fn zooming_toward_a_point_keeps_it_under_the_cursor() {
        let mut camera = settled();
        let cursor = [1200.0, 700.0];
        let (origin, direction) = camera.ray(cursor, SCREEN);
        let point = origin + direction * (-origin.y / direction.y);
        camera.zoom(0.5, Some(point));
        camera.settle();
        let seen = camera.eye(SCREEN, 0.0).project.project_point3(point);
        let pixel = [(seen.x * 0.5 + 0.5) * SCREEN[0], (0.5 - seen.y * 0.5) * SCREEN[1]];
        assert!((pixel[0] - cursor[0]).abs() < 2.0 && (pixel[1] - cursor[1]).abs() < 2.0, "{pixel:?}");
    }

    #[test]
    fn panning_drags_the_ground_with_the_cursor() {
        let mut camera = settled();
        let grab = [800.0, 500.0];
        let (origin, direction) = camera.ray(grab, SCREEN);
        let point = origin + direction * ((1.0 - origin.y) / direction.y);
        camera.pan(120.0, 0.0, SCREEN[1]);
        camera.settle();
        let seen = camera.eye(SCREEN, 0.0).project.project_point3(point);
        assert!(((seen.x * 0.5 + 0.5) * SCREEN[0] - 920.0).abs() < 3.0);
    }

    #[test]
    fn the_eye_stays_above_the_ground_and_inside_the_world() {
        let mut camera = settled();
        camera.orbit(0.0, -100_000.0);
        camera.zoom(1e9, None);
        camera.settle();
        assert!(camera.position().y > camera.target().y);
        assert!(camera.distance() <= 300.0);
        camera.orbit(0.0, 100_000.0);
        camera.zoom(1e-9, None);
        camera.settle();
        assert!(camera.distance() >= 0.6);
        assert!(camera.eye(SCREEN, 0.0).project.is_finite());
    }

    #[test]
    fn the_camera_eases_to_where_it_is_sent() {
        let mut camera = settled();
        camera.frame(Vec3::new(40.0, 0.0, 40.0), 2.0);
        let start = camera.target();
        camera.step(1.0 / 60.0);
        let moved = camera.target().distance(start);
        assert!(moved > 0.0 && moved < 20.0);
        (0..240).for_each(|_| camera.step(1.0 / 60.0));
        assert!(camera.target().distance(Vec3::new(40.0, 0.0, 40.0)) < 0.01);
    }
}
