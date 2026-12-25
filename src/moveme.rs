use crate::creature::{self, spawn_creature};
use crate::terrain;
use avian2d::prelude::*;
use bevy::prelude::*;

pub struct Moveme;

impl Plugin for Moveme {
  fn build(&self, app: &mut bevy::app::App) {
    app.add_plugins(PhysicsPlugins::default().with_length_unit(100.0));
    app.insert_resource(Gravity(Vec2::new(0.0, -981.0)));
    app.add_systems(Startup, (setup, terrain::spawn_terrain));
    app.add_systems(Update, (creature::inspect_joints, terrain::dig_with_mouse));
    app.add_observer(terrain::dig);
  }
}

fn setup(
  mut commands: Commands,
  mut meshes: ResMut<Assets<Mesh>>,
  mut materials: ResMut<Assets<ColorMaterial>>,
) {
  commands.spawn((Camera2d, Transform::from_xyz(0.0, -160.0, 0.0)));

  spawn_creature(&mut commands, &mut meshes, &mut materials);
}