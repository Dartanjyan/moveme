use avian2d::{
  math::{RVector, Real},
  prelude::*,
};
use bevy::{
  asset::RenderAssetUsages,
  mesh::{Indices, PrimitiveTopology},
  prelude::*,
};

#[derive(Component)]
pub struct Creature;

#[derive(Component)]
pub struct BodyPart;

#[derive(Component)]
pub struct BelongsToCreature(Entity);

#[derive(Component)]
pub struct Limb {
  /// The first BodyPart!
  root: Entity,
  joints: Vec<Entity>,
  tip_local: Vec2
}

pub fn spawn_creature(
  commands: &mut Commands,
  meshes: &mut Assets<Mesh>,
  materials: &mut Assets<ColorMaterial>,
) -> Entity {
  let creature = commands.spawn(Creature).id();
  let bias = Vec2::new(100.0, -250.0);
  let green = materials.add(Color::srgb(0.4, 0.8, 0.6));
  let white = materials.add(Color::WHITE);

  let body = spawn_body_part(
    commands,
    creature,
    BodyPartShape::Polygon(vec![
      Vec2::new(40.0, -20.0) + bias,
      Vec2::new(140.0, -20.0) + bias,
      Vec2::new(120.0, -50.0) + bias,
    ]),
    green,
    meshes,
  );
  // commands.entity(body).remove::<RigidBody>();
  // commands.entity(body).insert(RigidBody::Static);

  let bones = [
    (Vec2::new(40.0, -20.0) + bias, Vec2::new(80.0, -40.0) + bias), // left leg 1.
    (Vec2::new(80.0, -40.0) + bias, Vec2::new(40.0, -60.0) + bias), // left leg 2
    (Vec2::new(40.0, -60.0) + bias, Vec2::new(60.0, -80.0) + bias), // left leg 3
    (Vec2::new(140.0, -20.0) + bias, Vec2::new(160.0, -40.0) + bias), // right leg 1
    (Vec2::new(160.0, -40.0) + bias, Vec2::new(140.0, -60.0) + bias), // right leg 2
    (Vec2::new(140.0, -60.0) + bias, Vec2::new(160.0, -60.0) + bias), // right leg 3
    (Vec2::new(40.0, -20.0) + bias, Vec2::new(0.0, -0.0) + bias), // tail
    (Vec2::new(140.0, -20.0) + bias, Vec2::new(160.0, -0.0) + bias), // head
  ];

  let mut body_parts: Vec<Entity> = Vec::new();
  for (start, end) in bones {
    body_parts.push(
      spawn_body_part(
        commands,
        creature,
        BodyPartShape::Capsule {
          start: Vec2::new(start.x, start.y),
          end: Vec2::new(end.x, end.y),
          radius: 2.0,
        },
        white.clone(),
        meshes,
      )
    );
  }

  spawn_joint(commands, creature, body, body_parts[6], bones[6].0); // tail to body
  spawn_joint(commands, creature, body, body_parts[7], bones[7].0); // head do body

  let left_joints = vec![
    spawn_joint(commands, creature, body, body_parts[0], bones[0].0),
    spawn_joint(commands, creature, body_parts[0], body_parts[1], bones[0].1),
    spawn_joint(commands, creature, body_parts[1], body_parts[2], bones[1].1),
  ];
  make_limb(commands, creature, body_parts[0], left_joints);

  let right_joints = vec![
    spawn_joint(commands, creature, body, body_parts[3], bones[3].0),
    spawn_joint(commands, creature, body_parts[3], body_parts[4], bones[3].1),
    spawn_joint(commands, creature, body_parts[4], body_parts[5], bones[4].1),
  ];
  make_limb(commands, creature, body_parts[3], right_joints);

  creature
}

enum BodyPartShape {
  Polygon(Vec<Vec2>),
  Capsule {
    start: Vec2,
    end: Vec2,
    radius: f32,
  },
}

fn spawn_body_part(
  commands: &mut Commands,
  creature: Entity,
  shape: BodyPartShape,
  material: Handle<ColorMaterial>,
  meshes: &mut Assets<Mesh>,
) -> Entity {
  let (collider, mesh, transform) = match shape {
    BodyPartShape::Polygon(vertices) => {
      let center = vertices.iter().copied().sum::<Vec2>() / vertices.len() as f32;
      let local: Vec<Vec2> = vertices.iter().map(|vertex| *vertex - center).collect();
      let triangles = triangulate_polygon(&local)
        .expect("BodyPart polygons must be non-degenerate and simple");
      let mut polygon_mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
      );
      polygon_mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        local
          .iter()
          .map(|vertex| [vertex.x, vertex.y, 0.0])
          .collect::<Vec<_>>(),
      );
      polygon_mesh.insert_indices(Indices::U32(
        triangles
          .iter()
          .flat_map(|triangle| triangle.iter().copied())
          .collect(),
      ));

      let collider = Collider::trimesh(
        local
          .iter()
          .map(|vertex| RVector::new(vertex.x as Real, vertex.y as Real))
          .collect(),
        triangles.clone(),
      );
      (
        collider,
        meshes.add(polygon_mesh),
        Transform::from_translation(center.extend(0.0)),
      )
    }
    BodyPartShape::Capsule { start, end, radius } => {
      let center = (start + end) / 2.0;
      let direction = end - start;
      let rotation = direction.to_angle() - std::f32::consts::FRAC_PI_2;

      (
        Collider::capsule(radius, direction.length()),
        meshes.add(Capsule2d::new(radius, direction.length())),
        Transform::from_translation(center.extend(0.0))
          .with_rotation(Quat::from_rotation_z(rotation)),
      )
    }
  };

  commands
    .spawn((
      BodyPart,
      BelongsToCreature(creature),
      RigidBody::Dynamic,
      collider,
      Mesh2d(mesh),
      MeshMaterial2d(material),
      transform,
    ))
    .id()
}

fn spawn_joint(
  commands: &mut Commands,
  creature: Entity,
  body1: Entity,
  body2: Entity,
  anchor: Vec2
) -> Entity {
  commands.spawn((
    RevoluteJoint::new(body1, body2)
      .with_anchor(anchor)
      // Use the spawn pose as the motor's zero angle.
      .with_basis(Rot2::IDENTITY)
      .with_angle_limits(-std::f32::consts::PI, std::f32::consts::PI)
      .with_motor(AngularMotor::new(MotorModel::SpringDamper {
        frequency: 50.0,
        damping_ratio: 0.0,
      })),
    JointCollisionDisabled,
    BelongsToCreature(creature)
  )).id()
}

fn make_limb(
  commands: &mut Commands,
  creature: Entity,
  root: Entity,
  joints: Vec<Entity>
) -> Entity {
  commands.spawn((
    Limb {
      root,
      joints,
      tip_local: Vec2::ZERO
    },
    BelongsToCreature(creature)
  )).id()
}

fn triangulate_polygon(vertices: &[Vec2]) -> Option<Vec<[u32; 3]>> {
  if vertices.len() < 3 {
    return None;
  }

  let signed_area = vertices
    .iter()
    .zip(vertices.iter().cycle().skip(1))
    .take(vertices.len())
    .map(|(a, b)| a.perp_dot(*b))
    .sum::<f32>();
  if signed_area.abs() <= f32::EPSILON {
    return None;
  }

  let mut remaining: Vec<usize> = (0..vertices.len()).collect();
  if signed_area < 0.0 {
    remaining.reverse();
  }

  let mut triangles = Vec::with_capacity(vertices.len() - 2);
  while remaining.len() > 3 {
    let mut ear = None;
    for i in 0..remaining.len() {
      let prev = remaining[(i + remaining.len() - 1) % remaining.len()];
      let current = remaining[i];
      let next = remaining[(i + 1) % remaining.len()];
      let (a, b, c) = (vertices[prev], vertices[current], vertices[next]);

      if (b - a).perp_dot(c - b) <= f32::EPSILON {
        continue;
      }

      let contains_vertex = remaining.iter().copied().any(|candidate| {
        candidate != prev
          && candidate != current
          && candidate != next
          && point_in_triangle(vertices[candidate], a, b, c)
      });
      if !contains_vertex {
        ear = Some((i, [prev as u32, current as u32, next as u32]));
        break;
      }
    }

    let (ear_index, triangle) = ear?;
    triangles.push(triangle);
    remaining.remove(ear_index);
  }

  triangles.push([
    remaining[0] as u32,
    remaining[1] as u32,
    remaining[2] as u32,
  ]);
  Some(triangles)
}

fn point_in_triangle(point: Vec2, a: Vec2, b: Vec2, c: Vec2) -> bool {
  let ab = (b - a).perp_dot(point - a);
  let bc = (c - b).perp_dot(point - b);
  let ca = (a - c).perp_dot(point - c);
  ab >= -f32::EPSILON && bc >= -f32::EPSILON && ca >= -f32::EPSILON
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn triangulates_concave_polygons() {
    let polygon = [
      Vec2::new(0.0, 0.0),
      Vec2::new(2.0, 0.0),
      Vec2::new(2.0, 2.0),
      Vec2::new(1.0, 1.0),
      Vec2::new(0.0, 2.0),
    ];

    let triangles = triangulate_polygon(&polygon).unwrap();
    assert_eq!(triangles.len(), polygon.len() - 2);

    let triangulated_area = triangles
      .iter()
      .map(|[a, b, c]| {
        let a = polygon[*a as usize];
        let b = polygon[*b as usize];
        let c = polygon[*c as usize];
        (b - a).perp_dot(c - a) / 2.0
      })
      .sum::<f32>();
    assert!((triangulated_area - 3.0).abs() < f32::EPSILON);
  }
}

pub fn inspect_joints(
  keyboard: Res<ButtonInput<KeyCode>>,
  joints: Query<&RevoluteJoint>,
  parts: Query<&Transform, With<BodyPart>>,
) {
  if !keyboard.just_pressed(KeyCode::Space) {
    return;
  }

  for joint in &joints {
    let Ok(part1) = parts.get(joint.body1) else {
      continue;
    };

    let Ok(part2) = parts.get(joint.body2) else {
      continue;
    };

    println!(
      "{:?} -> {:?}",
      part1.translation,
      part2.translation,
    );
  }
}
