use bevy::prelude::*;
use rand::Rng;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Action {
    Up, Down, Left, Right, Stay, // Adicionamos 'Stay' para ele aprender a esperar
}

impl Action {
    pub const ALL: [Action; 5] = [Action::Up, Action::Down, Action::Left, Action::Right, Action::Stay];
}

// NOVO ESTADO: (Linha, Distância do carro mais próximo, Direção desse carro)
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct State {
    pub y: usize,
    pub car_dist: i32, // Distância em blocos (-3 a 3, por exemplo)
    pub car_dir: i32,  // -1 esquerda, 1 direita, 0 nenhum
}

pub const Q_ALPHA: f32 = 0.2;
pub const Q_GAMMA: f32 = 0.9;
pub const EPSILON_START: f32 = 1.0;
pub const EPSILON_MIN: f32 = 0.05;
pub const EPSILON_DECAY: f32 = 0.001;

#[derive(Resource)]
pub struct QTable {
    pub table: HashMap<(State, Action), f32>,
    pub epsilon: f32,
}

impl Default for QTable {
    fn default() -> Self {
        QTable {
            table: HashMap::new(),
            epsilon: EPSILON_START,
        }
    }
}

impl QTable {
    pub fn get(&self, state: State, action: Action) -> f32 {
        *self.table.get(&(state, action)).unwrap_or(&0.0)
    }

    pub fn set(&mut self, state: State, action: Action, value: f32) {
        self.table.insert((state, action), value);
    }

    pub fn best_action(&self, state: State) -> Action {
        Action::ALL.iter().copied()
            .max_by(|&a, &b| self.get(state, a).partial_cmp(&self.get(state, b)).unwrap())
            .unwrap_or(Action::Up)
    }

    pub fn best_value(&self, state: State) -> f32 {
        Action::ALL.iter().map(|&a| self.get(state, a))
            .fold(f32::NEG_INFINITY, f32::max)
    }

    pub fn decay_epsilon(&mut self) {
        self.epsilon = (self.epsilon - EPSILON_DECAY).max(EPSILON_MIN);
    }
}

pub fn pick_action(qtable: &QTable, state: State) -> Action {
    let mut rng = rand::thread_rng();
    if rng.r#gen::<f32>() < qtable.epsilon {
        Action::ALL[rng.r#gen_range(0..Action::ALL.len())]
    } else {
        qtable.best_action(state)
    }
}

pub fn update_qtable(qtable: &mut QTable, state: State, action: Action, reward: f32, next_state: State) {
    let current_q = qtable.get(state, action);
    let best_next = qtable.best_value(next_state);
    let new_q = current_q + Q_ALPHA * (reward + Q_GAMMA * best_next - current_q);
    qtable.set(state, action, new_q);
}

pub struct QLearningPlugin;
impl Plugin for QLearningPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<QTable>();
    }
}