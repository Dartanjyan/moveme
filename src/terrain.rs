use avian2d::prelude::*;
use bevy::{
  image::ImageSampler,
  prelude::*,
  render::render_resource::{Extent3d, TextureDimension, TextureFormat},
  sprite::Anchor,
};

const CELL_SIZE: f32 = 4.0;
const SIDE: i32 = 64;
const CHUNK_SIZE: f32 = SIDE as f32 * CELL_SIZE;
const SURFACE_Y: f32 = -332.0;
const DIG_RADIUS: f32 = 24.0;

#[derive(Component)]
pub struct Terrain {
  // Solid cells in this chunk, measured from its bottom left corner.
  cells: Vec<IVec2>,
}

impl Terrain {
  fn solid() -> Self {
    let cells = (0..SIDE)
      .flat_map(|y| (0..SIDE).map(move |x| IVec2::new(x, y)))
      .collect();
    Self { cells }
  }

  fn dig_circle(&mut self, center: Vec2, radius: f32) -> bool {
    let before = self.cells.len();
    self.cells.retain(|cell| {
      let pos = (cell.as_vec2() + 0.5) * CELL_SIZE;
      pos.distance_squared(center) > radius * radius
    });
    self.cells.len() != before
  }

  fn collider(&self) -> Collider {
    Collider::voxels(Vec2::splat(CELL_SIZE), &self.cells)
  }

  fn image(&self) -> Image {
    let mut pixels = vec![0; (SIDE * SIDE * 4) as usize];
    for cell in &self.cells {
      // Image rows run downwards, world Y runs upwards.
      let depth = SIDE - 1 - cell.y;
      let color = match depth {
        0..=1 => [145, 190, 96, 255],
        2..=4 => [91, 137, 71, 255],
        5..=8 => [139, 93, 65, 255],
        _ => [104, 70, 56, 255],
      };
      let index = ((depth * SIDE + cell.x) * 4) as usize;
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
    if terrain.cells.is_empty() {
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
