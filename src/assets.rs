use crate::mesh::{Mesh, Vertex};
use gltf::accessor::{Accessor, DataType};

pub fn load_glb_mesh(bytes: &[u8], target_height: f32) -> Result<Mesh, String> {
    let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| format!("gltf parse error: {e}"))?;
    let blob = gltf
        .blob
        .as_ref()
        .ok_or("external buffer data is not supported")?;
    let mesh = gltf
        .document
        .meshes()
        .next()
        .ok_or("no mesh found in gltf")?;
    let prim = mesh
        .primitives()
        .next()
        .ok_or("no primitive found in mesh")?;
    let pos_acc = prim
        .get(&gltf::Semantic::Positions)
        .ok_or("primitive has no positions")?;
    let positions = read_f32_triples(blob, &pos_acc)?;
    let indices = match prim.indices() {
        Some(acc) => read_indices(blob, &acc)?,
        None => (0..positions.len() as u32).collect(),
    };

    let mut min = [f32::MAX; 3];
    let mut max = [f32::MIN; 3];
    for p in &positions {
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            max[i] = max[i].max(p[i]);
        }
    }
    let height = max[1] - min[1];
    let scale = if height > 1e-8 {
        target_height / height
    } else {
        1.0
    };
    let cx = (min[0] + max[0]) * 0.5;
    let cz = (min[2] + max[2]) * 0.5;

    let mut out = Mesh::new();
    for p in &positions {
        out.vertices.push(Vertex {
            pos: [(p[0] - cx) * scale, (p[1] - min[1]) * scale, (p[2] - cz) * scale],
            normal: [0.0, 1.0, 0.0],
            color: [1.0, 1.0, 1.0, 1.0],
        });
    }
    out.indices = indices;
    out.compute_smooth_normals();
    Ok(out)
}

fn read_f32_triples(blob: &[u8], acc: &Accessor) -> Result<Vec<[f32; 3]>, String> {
    if acc.data_type() != DataType::F32 {
        return Err("positions accessor is not F32".to_string());
    }
    let view = acc.view().ok_or("positions accessor has no buffer view")?;
    let stride = view.stride().unwrap_or(12);
    let base = view.offset() + acc.offset();
    let count = acc.count();
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let o = base + i * stride;
        if o + 12 > blob.len() {
            return Err("positions out of buffer bounds".to_string());
        }
        out.push([
            f32::from_le_bytes(blob[o..o + 4].try_into().unwrap()),
            f32::from_le_bytes(blob[o + 4..o + 8].try_into().unwrap()),
            f32::from_le_bytes(blob[o + 8..o + 12].try_into().unwrap()),
        ]);
    }
    Ok(out)
}

fn read_indices(blob: &[u8], acc: &Accessor) -> Result<Vec<u32>, String> {
    let view = acc.view().ok_or("indices accessor has no buffer view")?;
    let base = view.offset() + acc.offset();
    let count = acc.count();
    let (elem_size, stride) = match acc.data_type() {
        DataType::U16 => (2, view.stride().unwrap_or(2)),
        DataType::U32 => (4, view.stride().unwrap_or(4)),
        dt => return Err(format!("unsupported index data type: {dt:?}")),
    };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let o = base + i * stride;
        if o + elem_size > blob.len() {
            return Err("indices out of buffer bounds".to_string());
        }
        let v = if elem_size == 2 {
            u16::from_le_bytes(blob[o..o + 2].try_into().unwrap()) as u32
        } else {
            u32::from_le_bytes(blob[o..o + 4].try_into().unwrap())
        };
        out.push(v);
    }
    Ok(out)
}