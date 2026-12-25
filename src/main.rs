mod creature;
mod moveme;
mod terrain;
use bevy::prelude::*;

fn main() {
  App::new()
  .add_plugins((
    DefaultPlugins,
    moveme::Moveme,
  ))
  .run();
}
