use bevy::prelude::*;
use rand::Rng;

pub const GRID_W: usize = 20; 
pub const GRID_H: usize = 7; 

pub const COLOR_SAFE: Color = Color::srgb(0.1, 0.4, 0.1);  
pub const COLOR_ROAD: Color = Color::srgb(0.1, 0.1, 0.1);  
pub const COLOR_GOAL: Color = Color::srgb(0.9, 0.8, 0.1);  
pub const COLOR_AGENT: Color = Color::srgb(0.2, 0.9, 0.2); 
pub const COLOR_TRAIL: Color = Color::srgba(1.0, 1.0, 1.0, 0.1);
pub const COLOR_AGENT_CRASH: Color = Color::srgb(1.0, 0.2, 0.2);
pub const COLOR_CAR: Color = Color::srgb(0.8, 0.2, 0.2); // Cor dos carros

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CellType { Safe, Road, Goal }

#[derive(Component)]
pub struct Car { pub speed: f32, pub direction: f32 }

#[derive(Resource)]
pub struct GridMap {
    pub width: usize, pub height: usize, pub cell_size: f32,
    pub offset_x: f32, pub offset_y: f32, pub cells: Vec<Vec<CellType>>,
}

impl Default for GridMap {
    fn default() -> Self {
        let cell_size = 40.0;
        let total_w = cell_size * GRID_W as f32;
        let total_h = cell_size * GRID_H as f32;
        let offset_x = -(total_w / 2.0) + (cell_size / 2.0);
        let offset_y = -(total_h / 2.0) + (cell_size / 2.0);
        let mut cells = vec![vec![CellType::Road; GRID_W]; GRID_H];
        for y in 0..GRID_H {
            for x in 0..GRID_W {
                if y == 0 { cells[y][x] = CellType::Safe; }
                else if y == GRID_H - 1 { cells[y][x] = CellType::Goal; }
                else { cells[y][x] = CellType::Road; }
            }
        }
        Self { width: GRID_W, height: GRID_H, cell_size, offset_x, offset_y, cells }
    }
}

impl GridMap {
    pub fn cell(&self, x: usize, y: usize) -> CellType { self.cells[y][x] }
    pub fn to_world(&self, x: usize, y: usize) -> Vec3 {
        Vec3::new(self.offset_x + x as f32 * self.cell_size, self.offset_y + y as f32 * self.cell_size, 0.0)
    }
}

#[derive(Component)]
pub struct GridCell { pub x: usize, pub y: usize }
#[derive(Component)]
pub struct TrailCell;

pub struct GridPlugin;

impl Plugin for GridPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GridMap>()
            .add_systems(Startup, (setup_grid, spawn_cars))
            .add_systems(Update, (fade_trails, move_cars));
    }
}

fn setup_grid(mut commands: Commands, grid: Res<GridMap>) {
    for y in 0..grid.height {
        for x in 0..grid.width {
            let color = match grid.cell(x, y) {
                CellType::Safe => COLOR_SAFE,
                CellType::Road => COLOR_ROAD,
                CellType::Goal => COLOR_GOAL,
            };
            commands.spawn((
                Sprite { color, custom_size: Some(Vec2::splat(grid.cell_size - 2.0)), ..default() },
                Transform::from_translation(grid.to_world(x, y)),
                GridCell { x, y },
            ));
        }
    }
}

fn spawn_cars(mut commands: Commands, grid: Res<GridMap>) {
    let mut rng = rand::thread_rng();
    // Spawna carros nas linhas 1 a 5 
    for y in 1..(GRID_H - 1) {
        let direction = if y % 2 == 0 { 1.0 } else { -1.0 };
        let speed = rng.gen_range(50.0..125.0);
        
        for _ in 0..3 { 
            let start_x = rng.gen_range(0..GRID_W);
            commands.spawn((
                Sprite { color: COLOR_CAR, custom_size: Some(Vec2::splat(grid.cell_size * 0.8)), ..default() },
                Transform::from_translation(grid.to_world(start_x, y).with_z(2.0)),
                Car { speed, direction },
            ));
        }
    }
}

fn move_cars(time: Res<Time>, grid: Res<GridMap>, mut query: Query<(&mut Transform, &Car)>) {
    let limit = (grid.width as f32 * grid.cell_size) / 2.0 + 50.0;
    for (mut transform, car) in &mut query {
        transform.translation.x += car.speed * car.direction * time.delta_secs();
        if transform.translation.x > limit && car.direction > 0.0 { transform.translation.x = -limit; }
        else if transform.translation.x < -limit && car.direction < 0.0 { transform.translation.x = limit; }
    }
}

fn fade_trails(time: Res<Time>, mut commands: Commands, mut query: Query<(Entity, &mut Sprite), With<TrailCell>>) {
    for (entity, mut sprite) in &mut query {
        let alpha = sprite.color.alpha() - time.delta_secs() * 1.5;
        if alpha <= 0.01 { commands.entity(entity).despawn(); }
        else { sprite.color.set_alpha(alpha); }
    }
}