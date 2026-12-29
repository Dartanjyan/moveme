/*
  Adding new cell id:
    1. Add to enum CellId
    2. Add a match case to `impl CellId`
*/

use avian2d::prelude::*;
use bevy::{
  image::ImageSampler,
  prelude::*,
  render::render_resource::{Extent3d, TextureDimension, TextureFormat},
  sprite::Anchor,
};

const CELL_SIZE: f32 = 4.0;
const SIDE: u32 = 64;
const CHUNK_SIZE: f32 = SIDE as f32 * CELL_SIZE;
const SURFACE_Y: f32 = -332.0;
const DIG_RADIUS: f32 = 24.0;

// ----- Claude ------
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum CellId {
  #[default]
  Air,
  Dirt,
  Stone,
}

pub struct CellDef {
  pub texture: Option<&'static str>,
  pub hardness: Option<f32>, // None = can't be mined
}

impl CellId {
  pub const fn def(self) -> CellDef {
    match self {
      Self::Air => CellDef { texture: None, hardness: None },
      Self::Dirt => CellDef { texture: Some("dirt.png"), hardness: Some(1.0) },
      Self::Stone => CellDef { texture: Some("stone.png"), hardness: Some(4.0) },
    }
  }
}

#[derive(Resource)]
pub struct Grid {
  pub width: u32,
  pub height: u32,
  pub cells: Vec<CellId>,
}

impl Grid {
  fn new(width: u32, height: u32) -> Self {
    Self { 
      width,
      height,
      cells: (0..height)
        .flat_map(|_| (0..width).map(move |_| CellId::default()))
        .collect()
    }
  }

  fn get_flat_index(&self, p: UVec2) -> Option<u64> {
    (p.x >= 0 && p.y >= 0 && p.x < self.width && p.y < self.height)
      .then(|| (p.y * self.width + p.x) as u64)
  }

  fn pos_from_index(&self, idx: u64) -> Option<UVec2> {
     if idx < (self.cells.len() as u64) {
      Some(UVec2 { x: (idx % self.width as u64) as u32, y: (idx / self.width as u64) as u32 })
     } else {
      None
     }
  }

  pub fn get_id(&self, p: UVec2) -> Option<CellId> {
    self.get_flat_index(p).map(|i| self.cells[i as usize])
  }

  pub fn set_id(&mut self, p: UVec2, kind: CellId) {
    if let Some(i) = self.get_flat_index(p) {
      self.cells[i as usize] = kind;
    }
  }
}

fn mine(grid: &mut Grid, p: UVec2, damage: f32) {
  let Some(kind) = grid.get_id(p) else { return };
  if kind.def().hardness.is_some_and(|h| damage >= h) {
    grid.set_id(p, CellId::Air);
  }
}

// ----- Claude ------

#[derive(Component)]
pub struct Terrain {
  grid: Grid,
}

impl Terrain {
  /// Create empty grid filled with Air
  fn solid() -> Self {
    Self { grid: Grid::new(SIDE, SIDE) }
  }

  fn dig_circle(&mut self, center: Vec2, radius: f32) {
    for i in 0..self.grid.cells.len() {
      let Some(upos) = self.grid.pos_from_index(i as u64) else { continue; };
      let pos = (Vec2 {x: upos.x as f32, y: upos.y as f32 } + 0.5) * CELL_SIZE;
      if pos.distance_squared(center) <= radius * radius {
        self.grid.cells[i] = CellId::Air;
      }
    }
  }

  fn collider(&self) -> Collider {
    let positions: Vec<IVec2> = 
        self.grid.cells
        .iter()
        .enumerate()
        .filter(|&(i, cell)| cell != CellId::Air)
        .map(|&(i, cell)| {
            let Some(upos) = self.grid.pos_from_index(i) else { return; };
        })
        .collect();
    Collider::voxels(Vec2::splat(CELL_SIZE), &positions)
  }

  fn image(&self) -> Image {
    let mut pixels = vec![0; (SIDE * SIDE * 4) as usize];
    for cell in &self.grid.cells {
      // Image rows run downwards, world Y runs upwards.
      let depth = SIDE - 1 - cell.pos.y;
      let color = match depth {
        0..=1 => [145, 190, 96, 255],
        2..=4 => [91, 137, 71, 255],
        5..=8 => [138, 93, 65, 255], //rgb(139, 93, 65)
        _ => [104, 70, 56, 255],
      };
      let index = ((depth * SIDE + cell.pos.x) * 4) as usize;
      pixels[index..index + 4].copy_from_slice(&color);
    }
    let mut image = Image::new(
      Extent3d {
        width: SIDE as u32,
        height: SIDE as u32,
        depth_or_array_layers: 1,
      },
      TextureDimension::D2,
      pixels,
      TextureFormat::Rgba8UnormSrgb,
      default(),
    );
    image.sampler = ImageSampler::nearest();
    image
  }
}

pub fn spawn_terrain(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
  for x in -4..4 {
    let terrain = Terrain::solid();
    commands.spawn((
      RigidBody::Static,
      terrain.collider(),
      Sprite {
        image: images.add(terrain.image()),
        custom_size: Some(Vec2::splat(CHUNK_SIZE)),
        ..default()
      },
      Anchor::BOTTOM_LEFT,
      Transform::from_xyz(x as f32 * CHUNK_SIZE, SURFACE_Y - CHUNK_SIZE, -1.0),
      terrain,
    ));
  }
}

#[derive(Event)]
pub struct DigCircle {
  pub center: Vec2,
  pub radius: f32,
}

pub fn dig_with_mouse(
  mut commands: Commands,
  mouse: Res<ButtonInput<MouseButton>>,
  window: Single<&Window>,
  camera: Single<(&Camera, &GlobalTransform), With<Camera2d>>,
) {
  if !mouse.pressed(MouseButton::Left) {
    return;
  }
  let Some(cursor) = window.cursor_position() else {
    return;
  };
  let (camera, transform) = *camera;
  if let Ok(center) = camera.viewport_to_world_2d(transform, cursor) {
    commands.trigger(DigCircle {
      center,
      radius: DIG_RADIUS,
    });
  }
}

pub fn dig(
  dig: On<DigCircle>,
  mut commands: Commands,
  mut images: ResMut<Assets<Image>>,
  mut chunks: Query<(Entity, &Transform, &mut Terrain, &Sprite)>,
) {
  for (entity, transform, mut terrain, sprite) in &mut chunks {
    let center = dig.center - transform.translation.truncate();
    let closest = center.clamp(Vec2::ZERO, Vec2::splat(CHUNK_SIZE));
    if center.distance_squared(closest) > dig.radius * dig.radius {
      continue;
    }
    if !terrain.dig_circle(center, dig.radius) {
      continue;
    }
    if terrain.grid.cells.is_empty() {
      commands.entity(entity).despawn();
    } else {
      // Removing the old collider clears contacts and wakes bodies resting on it.
      commands
        .entity(entity)
        .remove::<Collider>()
        .insert(terrain.collider());
      *images.get_mut(&sprite.image).unwrap() = terrain.image();
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use bevy::time::TimeUpdateStrategy;
  use std::time::Duration;

  #[test]
  fn digging_across_chunks_removes_support_for_sleeping_body() {
    let mut app = App::new();
    app
      .add_plugins((
        MinimalPlugins,
        TransformPlugin,
        PhysicsPlugins::default().with_length_unit(100.0),
      ))
      .init_resource::<Assets<Image>>()
      .insert_resource(Gravity(Vec2::new(0.0, -981.0)))
      .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
        1.0 / 64.0,
      )))
      .add_systems(Startup, spawn_terrain)
      .add_observer(dig);
    app.finish();
    app.cleanup();

    // The ball straddles the seam at x = 0.
    let ball = app
      .world_mut()
      .spawn((
        RigidBody::Dynamic,
        Collider::circle(6.0),
        Transform::from_xyz(0.0, SURFACE_Y + 20.0, 0.0),
      ))
      .id();
    for _ in 0..96 {
      app.update();
    }
    assert!(app.world().get::<Sleeping>(ball).is_some());
    app.world_mut().trigger(DigCircle {
      center: Vec2::new(0.0, SURFACE_Y),
      radius: 24.0,
    });
    for _ in 0..32 {
      app.update();
    }
    let y = app.world().get::<Position>(ball).unwrap().y;
    assert!((y - (SURFACE_Y - 24.0 + 6.0)).abs() < 1.0);
  }
}
