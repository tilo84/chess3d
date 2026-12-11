pub struct Button {
    pub id: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub label: String,
}

pub fn button(id: usize, x: f32, y: f32, w: f32, h: f32, label: &str) -> Button {
    Button {
        id,
        x,
        y,
        w,
        h,
        label: label.to_string(),
    }
}

pub fn hit(b: &Button, mx: f32, my: f32) -> bool {
    mx >= b.x && mx <= b.x + b.w && my >= b.y && my <= b.y + b.h
}