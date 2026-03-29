use bevy::prelude::*;
use rand::prelude::*;

use crate::grid::{
    CellType, GridMap, TrailCell, Car, COLOR_AGENT, COLOR_AGENT_CRASH, COLOR_TRAIL,
};
use crate::qlearning::{pick_action, update_qtable, Action, QTable, State, Q_ALPHA, Q_GAMMA, EPSILON_START, EPSILON_MIN, EPSILON_DECAY};

#[derive(Resource)]
pub struct AgentStats {
    pub episode: u32,
    pub steps: u32,
    pub total_reward: f32,
    pub best_steps: u32,
    pub last_event: AgentEvent,
    pub crash_flash: f32,
    pub epsilon_converged_at: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AgentEvent {
    Normal,
    Crashed,
    GoalReached,
}

impl Default for AgentStats {
    fn default() -> Self {
        AgentStats {
            episode: 1,
            steps: 0,
            total_reward: 0.0,
            best_steps: u32::MAX,
            last_event: AgentEvent::Normal,
            crash_flash: 0.0,
            epsilon_converged_at: None,
        }
    }
}

#[derive(Resource)]
pub struct StepTimer(pub Timer);
#[derive(Resource)]
pub struct TurboMode(pub u32);
#[derive(Resource)]
pub struct Paused(pub bool);

#[derive(Resource)]
pub struct HyperParams {
    pub alpha: f32,
    pub gamma: f32,
    pub epsilon_start: f32,
    pub epsilon_min: f32,
    pub epsilon_decay: f32,
    pub selected: usize,
    pub visible: bool,
}

impl Default for HyperParams {
    fn default() -> Self {
        HyperParams {
            alpha: Q_ALPHA,
            gamma: Q_GAMMA,
            epsilon_start: EPSILON_START,
            epsilon_min: EPSILON_MIN,
            epsilon_decay: EPSILON_DECAY,
            selected: 0,
            visible: false,
        }
    }
}

#[derive(Component)]
pub struct AgentMarker {
    pub x: usize,
    pub y: usize,
}

// Recompensas ajustadas para incentivar o avanço
const STEP_INTERVAL_NORMAL: f32 = 0.12;
const REWARD_GOAL: f32 = 800.0;   
const REWARD_CRASH: f32 = -60.0;  
const REWARD_STEP: f32 = -1.5;    
const REWARD_FORWARD: f32 = 5.0;  

pub struct AgentPlugin;

impl Plugin for AgentPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AgentStats>()
            .init_resource::<HyperParams>()
            .insert_resource(StepTimer(Timer::from_seconds(STEP_INTERVAL_NORMAL, TimerMode::Repeating)))
            .insert_resource(TurboMode(0))
            .insert_resource(Paused(false))
            .add_systems(Startup, spawn_agent)
            .add_systems(Update, (handle_input, agent_step.run_if(|p: Res<Paused>| !p.0), update_agent_color));
    }
}

fn spawn_agent(mut commands: Commands, grid: Res<GridMap>) {
    let pos = grid.to_world(0, 0);
    commands.spawn((
        Sprite {
            color: COLOR_AGENT,
            custom_size: Some(Vec2::splat(grid.cell_size * 0.7)),
            ..default()
        },
        Transform::from_translation(pos.with_z(5.0)),
        AgentMarker { x: 0, y: 0 },
    ));
}

fn handle_input(
    keys: Res<ButtonInput<KeyCode>>,
    mut turbo: ResMut<TurboMode>,
    mut paused: ResMut<Paused>,
    mut timer: ResMut<StepTimer>,
    mut qtable: ResMut<QTable>,
    mut stats: ResMut<AgentStats>,
    mut agent_q: Query<(&mut AgentMarker, &mut Transform)>,
    grid: Res<GridMap>,
) {
    if keys.just_pressed(KeyCode::KeyT) {
        turbo.0 = (turbo.0 + 1) % 9;
        let interval = match turbo.0 {
            0 => STEP_INTERVAL_NORMAL,
            1 => STEP_INTERVAL_NORMAL / 8.0,
            2 => STEP_INTERVAL_NORMAL / 16.0,
            3 => STEP_INTERVAL_NORMAL / 32.0,
            4 => STEP_INTERVAL_NORMAL / 64.0,
            5 => 0.001,
            6 => 0.0005,
            7 => 0.0001,
            8 => 0.0,
            _ => STEP_INTERVAL_NORMAL,
        };
        timer.0 = Timer::from_seconds(interval, TimerMode::Repeating);
    }

    if keys.just_pressed(KeyCode::Space) { paused.0 = !paused.0; }

    if keys.just_pressed(KeyCode::KeyR) {
        *qtable = QTable::default();
        *stats = AgentStats::default();
        if let Ok((mut agent, mut transform)) = agent_q.get_single_mut() {
            agent.x = 0; agent.y = 0;
            transform.translation = grid.to_world(0, 0).with_z(5.0);
        }
    }
}

fn agent_step(
    time: Res<Time>,
    mut timer: ResMut<StepTimer>,
    mut qtable: ResMut<QTable>,
    mut stats: ResMut<AgentStats>,
    grid: Res<GridMap>,
    mut commands: Commands,
    mut agent_q: Query<(&mut AgentMarker, &mut Transform)>,
    car_q: Query<(&Transform, &Car), Without<AgentMarker>>,
) {
    timer.0.tick(time.delta());
    let ticks = timer.0.times_finished_this_tick();
    if ticks == 0 { return; }

    let (mut agent, mut transform) = agent_q.single_mut();

    for _ in 0..ticks {
      
        let mut dist_current: i32 = 10; 
        let mut dist_above: i32 = 10;

        for (car_trans, _) in car_q.iter() {
            let car_y = ((car_trans.translation.y - grid.offset_y) / grid.cell_size).round() as usize;
            let car_x = ((car_trans.translation.x - grid.offset_x) / grid.cell_size).round() as i32;
            let d = car_x - agent.x as i32;
            
            if car_y == agent.y {
                if d.abs() < dist_current.abs() { dist_current = d; }
            } else if car_y == agent.y + 1 {
                if d.abs() < dist_above.abs() { dist_above = d; }
            }
        }

        let current_state = State {
            y: agent.y,
            car_dist: if dist_current.abs() < 4 { dist_current } else { 10 },
            car_dir: if dist_above.abs() < 3 { dist_above } else { 0 }, 
        };

        let action = pick_action(&qtable, current_state);
        let (nx, ny) = apply_action(agent.x, agent.y, action, &grid);

        // Verificação de limites sem usar is_walkable inexistente (image_6d980b.png)
        let valid = nx < grid.width && ny < grid.height;

        let (reward, done) = if !valid {
            (REWARD_CRASH, false)
        } else {
            let new_pos = grid.to_world(nx, ny).with_z(5.0);
            let mut hit_car = false;
            for (car_trans, _) in car_q.iter() {
                if new_pos.distance(car_trans.translation) < grid.cell_size * 0.75 {
                    hit_car = true;
                    break;
                }
            }

            if hit_car {
                stats.last_event = AgentEvent::Crashed;
                stats.crash_flash = 0.35;
                (REWARD_CRASH, true)
            } else {
                if nx != agent.x || ny != agent.y {
                    commands.spawn((
                        Sprite { color: COLOR_TRAIL, custom_size: Some(Vec2::splat(grid.cell_size * 0.95)), ..default() },
                        Transform::from_translation(grid.to_world(agent.x, agent.y).with_z(0.5)),
                        TrailCell,
                    ));
                }

                let old_y = agent.y;
                agent.x = nx;
                agent.y = ny;
                transform.translation = new_pos;

                if grid.cell(nx, ny) == CellType::Goal {
                    stats.last_event = AgentEvent::GoalReached;
                    (REWARD_GOAL, true)
                } else {
                    stats.last_event = AgentEvent::Normal;
                    let step_reward = if ny > old_y { REWARD_FORWARD } else { REWARD_STEP };
                    (step_reward, false)
                }
            }
        };

        // Escaneamento para o próximo estado (Next State)
        let mut n_dist_curr: i32 = 10;
        let mut n_dist_above: i32 = 10;
        for (car_trans, _) in car_q.iter() {
            let cy = ((car_trans.translation.y - grid.offset_y) / grid.cell_size).round() as usize;
            let cx = ((car_trans.translation.x - grid.offset_x) / grid.cell_size).round() as i32;
            let d = cx - agent.x as i32;
            if cy == agent.y { if d.abs() < n_dist_curr.abs() { n_dist_curr = d; } }
            else if cy == agent.y + 1 { if d.abs() < n_dist_above.abs() { n_dist_above = d; } }
        }

        let next_state = State { 
            y: agent.y, 
            car_dist: if n_dist_curr.abs() < 4 { n_dist_curr } else { 10 }, 
            car_dir: if n_dist_above.abs() < 3 { n_dist_above } else { 0 }
        };

        update_qtable(&mut qtable, current_state, action, reward, next_state);
        stats.total_reward += reward;
        stats.steps += 1;

        if done || stats.steps >= 120 { 
            stats.episode += 1;
            stats.steps = 0;
            stats.total_reward = 0.0;
            agent.x = 0; agent.y = 0;
            transform.translation = grid.to_world(0, 0).with_z(5.0);
            qtable.decay_epsilon();
            break; 
        }
    }
}

fn update_agent_color(time: Res<Time>, mut stats: ResMut<AgentStats>, mut agent_q: Query<&mut Sprite, With<AgentMarker>>) {
    if let Ok(mut sprite) = agent_q.get_single_mut() {
        if stats.crash_flash > 0.0 {
            stats.crash_flash -= time.delta_secs();
            sprite.color = COLOR_AGENT_CRASH;
        } else {
            sprite.color = COLOR_AGENT;
        }
    }
}

pub fn apply_action(x: usize, y: usize, action: Action, grid: &GridMap) -> (usize, usize) {
    match action {
        Action::Up => (x, (y + 1).min(grid.height - 1)),
        Action::Down => (x, y.saturating_sub(1)),
        Action::Left => (x.saturating_sub(1), y),
        Action::Right => ((x + 1).min(grid.width - 1), y),
        Action::Stay => (x, y),
    }
}