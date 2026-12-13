use crate::common::{advance, stage, view};
use exact_game_2d::Sprite;
use exact_game_render_core::*;
use exact_gpu_device::{Buffer, BufferUsage, Capabilities, Command, Frame, Handle};
use std::{cell::RefCell, rc::Rc};

type Kept = Rc<RefCell<Option<(GeometryId, PayloadId)>>>;
struct Reserved(Kept);
impl Producer for Reserved {
    fn register(&mut self, r: &mut Registrar<'_>) {
        r.name("reserved");
        r.look::<Sprite>();
        r.payload(16);
        let p = r.payload_record(&[0; 16]);
        let g = r.geometry_capacity(&[VertexFormat::Float32x3], 3, 3);
        *self.0.borrow_mut() = Some((g, p));
        r.shader("@vertex fn v(@location(0) p:vec3f)->@builtin(position) vec4f{return vec4f(p,1);}@fragment fn f()->@location(0) vec4f{return vec4f(1);}");
        r.pipeline(Pipeline::new(Role::Color, "v", &[VertexFormat::Float32x3]).fragment("f"));
    }
    fn sync(&mut self, _: &Changes<'_>, out: &mut Records<'_>) {
        let (g, _) = self.0.borrow().unwrap();
        out.vertices(g, 2, &[4; 12]);
    }
    fn draw(&self, _: Role, _: &mut Pass<'_>) {}
    fn report(&self, _: &ViewMath, _: &mut Reported<'_>) {}
}

#[test]
fn capacity_is_not_uploaded_until_arrival_and_replays_afterwards() {
    let ids = Kept::default();
    let mut r = Renderer::new(Capabilities::default(), 1, 17);
    r.add(Reserved(ids.clone()));
    let (g, p) = ids.borrow().unwrap();
    r.write_payload(p, &[1; 16]);
    let initial = r.upload();
    let (vertex, _) = allocation(&initial, BufferUsage::VERTEX);
    let (index, size) = allocation(&initial, BufferUsage::INDEX);
    assert_eq!(size, 12);
    assert!(writes(&initial, vertex).is_empty());
    assert!(writes(&initial, index).is_empty());
    let vertices = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect::<Vec<_>>();
    r.write_vertices(g, 0, &vertices);
    r.write_indices(g, 0, &[0, 1, 2]);
    let frame = r.upload();
    let indices = [0u32, 1, 2].map(u32::to_le_bytes).concat();
    assert_eq!(writes(&frame, vertex), [(0, vertices.as_slice())]);
    assert_eq!(writes(&frame, index), [(0, indices.as_slice())]);
    assert!(r.upload().commands.is_empty());
    r.rebuild(2);
    let replay = r.upload();
    let (vertex, _) = allocation(&replay, BufferUsage::VERTEX);
    let (index, _) = allocation(&replay, BufferUsage::INDEX);
    assert_eq!(writes(&replay, vertex), [(0, vertices.as_slice())]);
    assert_eq!(writes(&replay, index), [(0, indices.as_slice())]);
}

#[test]
fn a_rebuild_during_arrival_replays_only_the_ranges_that_arrived() {
    let ids = Kept::default();
    let mut r = Renderer::new(Capabilities::default(), 1, 18);
    r.add(Reserved(ids.clone()));
    let (g, _) = ids.borrow().unwrap();
    r.write_vertices(g, 1, &[0; 12]);
    // The producer writes the next vertex through Records during sync.
    advance(&mut r, &mut stage(1), &mut [&mut view(8, 8)], 1);
    r.write_indices(g, 1, &[1]);
    r.upload();
    r.write_indices(g, 1, &[2]);
    r.write_indices(g, 2, &[0]);
    r.rebuild(2);
    let frame = r.upload();
    let (vertex, _) = allocation(&frame, BufferUsage::VERTEX);
    let (index, _) = allocation(&frame, BufferUsage::INDEX);
    let arrived = [[0; 12], [4; 12]].concat();
    assert_eq!(writes(&frame, vertex), [(12, arrived.as_slice())]);
    assert_eq!(writes(&frame, index), [(4, &[2, 0, 0, 0, 0, 0, 0, 0][..])]);
}

fn allocation(frame: &Frame, usage: BufferUsage) -> (Handle<Buffer>, u64) {
    frame
        .commands
        .iter()
        .find_map(|c| match c {
            Command::CreateBuffer(h, d) if d.usage.contains(usage) => Some((*h, d.size)),
            _ => None,
        })
        .unwrap()
}

type Writes<'a> = Vec<(u64, &'a [u8])>;

fn writes(frame: &Frame, handle: Handle<Buffer>) -> Writes<'_> {
    frame
        .commands
        .iter()
        .filter_map(|c| match c {
            Command::WriteBuffer {
                buffer,
                offset,
                bytes,
            } if *buffer == handle => {
                let start = bytes.offset as usize;
                Some((*offset, &frame.bytes[start..start + bytes.length as usize]))
            }
            _ => None,
        })
        .collect()
}
