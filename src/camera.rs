use crate::math::{
    look_at_rh, mat_mul, perspective_rh, vec3_add, vec3_cross, vec3_dot, vec3_normalize,
    vec3_scale, vec3_sub, Mat4, Vec3,
};
use std::f32::consts::PI;

pub struct OrbitCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
    pub fov: f32,
}

impl OrbitCamera {
    pub fn new(for_white: bool) -> Self {
        Self {
            yaw: if for_white { PI } else { 0.0 },
            pitch: 0.85,
            distance: 11.0,
            target: [0.0, 0.0, 0.0],
            fov: 45.0_f32.to_radians(),
        }
    }

    pub fn eye(&self) -> Vec3 {
        let cp = self.pitch.cos();
        vec3_add(
            self.target,
            [
                self.yaw.sin() * cp * self.distance,
                self.pitch.sin() * self.distance,
                self.yaw.cos() * cp * self.distance,
            ],
        )
    }

    pub fn view_matrix(&self) -> Mat4 {
        look_at_rh(self.eye(), self.target, [0.0, 1.0, 0.0])
    }

    pub fn projection(&self, aspect: f32) -> Mat4 {
        perspective_rh(self.fov, aspect, 0.1, 100.0)
    }

    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        mat_mul(&self.projection(aspect), &self.view_matrix())
    }

    pub fn ray_from_screen(&self, ndc_x: f32, ndc_y: f32, aspect: f32) -> (Vec3, Vec3) {
        let eye = self.eye();
        let forward = vec3_normalize(vec3_sub(self.target, eye));
        let right = vec3_normalize(vec3_cross(forward, [0.0, 1.0, 0.0]));
        let up = vec3_cross(right, forward);
        let tan = (self.fov * 0.5).tan();
        let dir = vec3_normalize(vec3_add(
            forward,
            vec3_add(
                vec3_scale(right, ndc_x * aspect * tan),
                vec3_scale(up, ndc_y * tan),
            ),
        ));
        (eye, dir)
    }

    pub fn rotate(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.006;
        self.pitch = (self.pitch + dy * 0.006).clamp(0.15, 1.45);
    }

    pub fn zoom(&mut self, delta: f32) {
        self.distance = (self.distance * (1.0 + delta * 0.0012)).clamp(4.0, 20.0);
    }

    pub fn screen_to_board(&self, px: f32, py: f32, width: f32, height: f32) -> Option<(f32, f32)> {
        let aspect = width / height;
        let ndc_x = 2.0 * px / width - 1.0;
        let ndc_y = 1.0 - 2.0 * py / height;
        let (origin, dir) = self.ray_from_screen(ndc_x, ndc_y, aspect);
        if dir[1].abs() < 1e-6 {
            return None;
        }
        let t = -origin[1] / dir[1];
        if t <= 0.0 {
            return None;
        }
        let point = vec3_add(origin, vec3_scale(dir, t));
        Some((point[0], point[2]))
    }
}

#[allow(dead_code)]
fn _unused_dot(a: Vec3, b: Vec3) -> f32 {
    vec3_dot(a, b)
}