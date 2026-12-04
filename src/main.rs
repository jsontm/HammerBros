use std::f32::consts::PI;

use ggez::conf::{WindowMode, WindowSetup};
use ggez::event::{self, EventHandler};
use ggez::glam::Vec2 as GlamVec2;
use ggez::graphics::{
    Canvas, Color, DrawMode, DrawParam, Mesh, MeshBuilder, PxScale, Rect, Text, TextAlign,
    TextFragment, TextLayout,
};
use ggez::winit::event_loop::EventLoop;
use ggez::winit::keyboard::{KeyCode, PhysicalKey};
use ggez::{Context, ContextBuilder, GameResult};

use hammer_bros::game::{
    GamePhase, GameState, DEFAULT_ARENA_HEIGHT, DEFAULT_ARENA_WIDTH, TOTAL_WAVES,
};
use hammer_bros::geometry::{
    ColorRgba, Vec2, ARENA_FLOOR_DARK, ARENA_FLOOR_LIGHT, ARENA_WALL_BASE, ARENA_WALL_TRIM,
    CRIMSON, GOLD, ORANGE, REVIVE_GREEN, TURQUOISE, WALL_THICKNESS, WHITE,
};
use hammer_bros::hammer::{HAMMER_HEAD_RADIUS, HAMMER_REACH};
use hammer_bros::input::{InputState, PlayerInput};
use hammer_bros::monster::{BossChargeState, Monster, MonsterKind};
use hammer_bros::player::{Player, PLAYER_REVIVE_RADIUS};

const TILE_SIZE: f32 = 48.0;

fn to_ggez_color(color: ColorRgba) -> Color {
    Color::new(color.r, color.g, color.b, color.a)
}

fn main() {
    let window_mode: WindowMode =
        WindowMode::default().dimensions(DEFAULT_ARENA_WIDTH, DEFAULT_ARENA_HEIGHT);

    let window_setup: WindowSetup = WindowSetup::default().title("Hammer Bros");

    let (mut context, event_loop): (Context, EventLoop<()>) =
        ContextBuilder::new("hammer_bros", "We Dem Boiz Games")
            .window_mode(window_mode)
            .window_setup(window_setup)
            .build()
            .expect("Hã!? Could not create ggez context!");

    // Create an instance of your event handler.
    // Usually, you should provide it with the Context object to
    // use when setting your game up.
    let my_game: MyGame = MyGame::new(&mut context).unwrap();

    // Run!
    match event::run(context, event_loop, my_game) {
        Ok(_) => println!("Exited cleanly."),
        Err(e) => println!("Error occured: {}", e),
    }
}

pub struct MyGame {
    game: GameState,
    background_mesh: Mesh,
}

impl MyGame {
    pub fn new(context: &mut Context) -> GameResult<MyGame> {
        let game: GameState = GameState::with_default_arena();
        let background_mesh: Mesh =
            Self::create_background_mesh(context, game.arena_width, game.arena_height)?;

        Ok(MyGame {
            game,
            background_mesh,
        })
    }

    fn create_background_mesh(
        context: &Context,
        arena_width: f32,
        arena_height: f32,
    ) -> GameResult<Mesh> {
        let mut builder: MeshBuilder = MeshBuilder::new();

        // Outer dungeon stone wall backdrop.
        builder.rectangle(
            DrawMode::fill(),
            Rect::new(0.0, 0.0, arena_width, arena_height),
            to_ggez_color(ARENA_WALL_BASE),
        )?;

        // Checkerboard stone floor tiles inside the arena walls.
        let inner_w: f32 = arena_width - WALL_THICKNESS * 2.0;
        let inner_h: f32 = arena_height - WALL_THICKNESS * 2.0;
        let cols: usize = (inner_w / TILE_SIZE).ceil() as usize;
        let rows: usize = (inner_h / TILE_SIZE).ceil() as usize;

        for row in 0..rows {
            for col in 0..cols {
                let x: f32 = WALL_THICKNESS + col as f32 * TILE_SIZE;
                let y: f32 = WALL_THICKNESS + row as f32 * TILE_SIZE;
                let w: f32 = TILE_SIZE.min(arena_width - WALL_THICKNESS - x);
                let h: f32 = TILE_SIZE.min(arena_height - WALL_THICKNESS - y);
                let tile_color: Color = if (row + col) % 2 == 0 {
                    to_ggez_color(ARENA_FLOOR_DARK)
                } else {
                    to_ggez_color(ARENA_FLOOR_LIGHT)
                };
                builder.rectangle(DrawMode::fill(), Rect::new(x, y, w, h), tile_color)?;
            }
        }

        // Inner wall stone trim border.
        builder.rectangle(
            DrawMode::stroke(4.0),
            Rect::new(WALL_THICKNESS, WALL_THICKNESS, inner_w, inner_h),
            to_ggez_color(ARENA_WALL_TRIM),
        )?;

        // Corner brazier pedestals.
        let brazier_offset: f32 = WALL_THICKNESS + 24.0;
        let braziers: [(f32, f32); 4] = [
            (brazier_offset, brazier_offset),
            (arena_width - brazier_offset, brazier_offset),
            (brazier_offset, arena_height - brazier_offset),
            (arena_width - brazier_offset, arena_height - brazier_offset),
        ];
        for &(bx, by) in &braziers {
            builder.circle(
                DrawMode::fill(),
                GlamVec2::new(bx, by),
                13.0,
                0.5,
                Color::new(0.22, 0.20, 0.24, 1.0),
            )?;
            builder.circle(
                DrawMode::stroke(2.0),
                GlamVec2::new(bx, by),
                13.0,
                0.5,
                Color::new(0.45, 0.36, 0.24, 1.0),
            )?;
        }

        Ok(Mesh::from_data(context, builder.build()))
    }

    fn read_input(context: &Context) -> InputState {
        fn is_pressed(context: &Context, code: KeyCode) -> bool {
            context
                .keyboard
                .is_physical_key_pressed(&PhysicalKey::Code(code))
        }

        let player1: PlayerInput = PlayerInput {
            up: is_pressed(context, KeyCode::KeyW),
            down: is_pressed(context, KeyCode::KeyS),
            left: is_pressed(context, KeyCode::KeyA),
            right: is_pressed(context, KeyCode::KeyD),
            swing: is_pressed(context, KeyCode::Space) || is_pressed(context, KeyCode::KeyF),
            analog_axis: None,
        };

        let player2: PlayerInput = PlayerInput {
            up: is_pressed(context, KeyCode::ArrowUp),
            down: is_pressed(context, KeyCode::ArrowDown),
            left: is_pressed(context, KeyCode::ArrowLeft),
            right: is_pressed(context, KeyCode::ArrowRight),
            swing: is_pressed(context, KeyCode::Enter)
                || is_pressed(context, KeyCode::ShiftRight)
                || is_pressed(context, KeyCode::Slash),
            analog_axis: None,
        };

        InputState {
            player1,
            player2,
            start: is_pressed(context, KeyCode::Space) || is_pressed(context, KeyCode::Enter),
            restart: is_pressed(context, KeyCode::KeyR),
            toggle_ai: is_pressed(context, KeyCode::KeyB),
            pause: is_pressed(context, KeyCode::KeyP) || is_pressed(context, KeyCode::Escape),
        }
    }

    fn draw_torches(&self, context: &Context, canvas: &mut Canvas, offset: Vec2) -> GameResult<()> {
        let brazier_offset: f32 = WALL_THICKNESS + 24.0;
        let braziers: [(f32, f32); 4] = [
            (brazier_offset, brazier_offset),
            (self.game.arena_width - brazier_offset, brazier_offset),
            (brazier_offset, self.game.arena_height - brazier_offset),
            (
                self.game.arena_width - brazier_offset,
                self.game.arena_height - brazier_offset,
            ),
        ];

        let mut builder: MeshBuilder = MeshBuilder::new();
        for (index, &(bx, by)) in braziers.iter().enumerate() {
            let phase: f32 = self.game.elapsed_time * 9.0 + index as f32 * 1.7;
            let flicker: f32 = phase.sin() * 2.0 + (phase * 1.9).cos() * 1.2;
            let cx: f32 = bx + offset.x;
            let cy: f32 = by + offset.y;

            builder.circle(
                DrawMode::fill(),
                GlamVec2::new(cx, cy),
                32.0 + flicker * 2.0,
                1.0,
                Color::new(1.0, 0.55, 0.12, 0.12),
            )?;
            builder.circle(
                DrawMode::fill(),
                GlamVec2::new(cx, cy),
                7.5 + flicker * 0.4,
                0.5,
                Color::new(1.0, 0.52, 0.10, 0.92),
            )?;
            builder.circle(
                DrawMode::fill(),
                GlamVec2::new(cx, cy),
                4.0 + flicker * 0.2,
                0.5,
                Color::new(1.0, 0.92, 0.48, 0.98),
            )?;
        }

        let mesh: Mesh = Mesh::from_data(context, builder.build());
        canvas.draw(&mesh, DrawParam::default());
        Ok(())
    }

    fn draw_player(
        &self,
        context: &Context,
        canvas: &mut Canvas,
        player: &Player,
        offset: Vec2,
    ) -> GameResult<()> {
        let mut builder: MeshBuilder = MeshBuilder::new();
        let loc: Vec2 = player.get_location() + offset;
        let (w, h): (f32, f32) = player.get_dimensions();
        let center: Vec2 = player.center() + offset;

        // Buddy revive aura around downed bro.
        if player.is_downed() {
            builder.circle(
                DrawMode::stroke(2.5),
                GlamVec2::new(center.x, center.y),
                PLAYER_REVIVE_RADIUS,
                1.0,
                to_ggez_color(REVIVE_GREEN.with_alpha(0.55)),
            )?;

            let ratio: f32 = player.revive_ratio();
            if ratio > 0.0 {
                let bar_w: f32 = 54.0;
                let bar_x: f32 = center.x - bar_w * 0.5;
                let bar_y: f32 = loc.y - 14.0;
                builder.rectangle(
                    DrawMode::fill(),
                    Rect::new(bar_x, bar_y, bar_w, 7.0),
                    Color::new(0.08, 0.08, 0.12, 0.85),
                )?;
                builder.rectangle(
                    DrawMode::fill(),
                    Rect::new(bar_x + 1.0, bar_y + 1.0, (bar_w - 2.0) * ratio, 5.0),
                    to_ggez_color(REVIVE_GREEN),
                )?;
            }
        }

        // Ground shadow.
        builder.circle(
            DrawMode::fill(),
            GlamVec2::new(center.x, loc.y + h + 2.0),
            w * 0.45,
            0.5,
            Color::new(0.0, 0.0, 0.0, 0.35),
        )?;

        let blink_alpha: f32 = if player.is_downed() {
            0.48
        } else if player.is_invulnerable() && ((self.game.elapsed_time * 16.0) as i32 % 2 == 0) {
            0.55
        } else {
            1.0
        };

        let body_color: Color = if player.hit_flash_timer > 0.0 {
            to_ggez_color(WHITE)
        } else {
            to_ggez_color(player.color.with_alpha(blink_alpha))
        };

        // Tunic body & metallic helmet cap.
        builder.rectangle(DrawMode::fill(), Rect::new(loc.x, loc.y, w, h), body_color)?;
        builder.rectangle(
            DrawMode::stroke(2.0),
            Rect::new(loc.x, loc.y, w, h),
            Color::new(0.08, 0.09, 0.12, blink_alpha),
        )?;
        builder.rectangle(
            DrawMode::fill(),
            Rect::new(loc.x + 3.0, loc.y + 2.0, w - 6.0, 9.0),
            Color::new(0.75, 0.80, 0.88, blink_alpha),
        )?;

        // Directional eyes.
        let face: Vec2 = player.facing.normalized();
        let perp: Vec2 = Vec2::new(-face.y, face.x);
        let eye_base: Vec2 = center + face * 6.0;
        let left_eye: Vec2 = eye_base + perp * 5.0;
        let right_eye: Vec2 = eye_base - perp * 5.0;
        let eye_color: Color = if player.is_downed() {
            to_ggez_color(CRIMSON)
        } else {
            Color::new(0.06, 0.06, 0.09, 1.0)
        };
        builder.circle(
            DrawMode::fill(),
            GlamVec2::new(left_eye.x, left_eye.y),
            2.6,
            0.3,
            eye_color,
        )?;
        builder.circle(
            DrawMode::fill(),
            GlamVec2::new(right_eye.x, right_eye.y),
            2.6,
            0.3,
            eye_color,
        )?;

        // Active hammer swing arc, shaft, and heavy hammer head.
        if player.is_alive() && player.hammer.is_swinging() {
            let start_ang: f32 = player.hammer.start_angle();
            let curr_ang: f32 = player.hammer.current_angle();
            let steps: usize = 10;
            let mut arc_points: Vec<GlamVec2> = Vec::with_capacity(steps + 1);
            for idx in 0..=steps {
                let t: f32 = idx as f32 / steps as f32;
                let ang: f32 = start_ang + (curr_ang - start_ang) * t;
                let pt: Vec2 = center + Vec2::from_angle(ang) * HAMMER_REACH;
                arc_points.push(GlamVec2::new(pt.x, pt.y));
            }
            if arc_points.len() >= 2 {
                builder.line(
                    &arc_points,
                    12.0,
                    to_ggez_color(player.color.with_alpha(0.32)),
                )?;
            }

            let head_pos: Vec2 = player.hammer.head_position(center);
            builder.line(
                &[
                    GlamVec2::new(center.x, center.y),
                    GlamVec2::new(head_pos.x, head_pos.y),
                ],
                6.0,
                Color::new(0.55, 0.36, 0.18, 1.0),
            )?;
            builder.circle(
                DrawMode::fill(),
                GlamVec2::new(head_pos.x, head_pos.y),
                HAMMER_HEAD_RADIUS,
                0.5,
                Color::new(0.76, 0.80, 0.86, 1.0),
            )?;
            builder.circle(
                DrawMode::stroke(2.5),
                GlamVec2::new(head_pos.x, head_pos.y),
                HAMMER_HEAD_RADIUS,
                0.5,
                to_ggez_color(player.color),
            )?;
        } else if player.is_alive() {
            // Resting hammer held at side.
            let rest_angle: f32 = player.facing.angle() + 0.55;
            let rest_pos: Vec2 = center + Vec2::from_angle(rest_angle) * 26.0;
            builder.line(
                &[
                    GlamVec2::new(center.x, center.y),
                    GlamVec2::new(rest_pos.x, rest_pos.y),
                ],
                4.0,
                Color::new(0.55, 0.36, 0.18, 1.0),
            )?;
            builder.circle(
                DrawMode::fill(),
                GlamVec2::new(rest_pos.x, rest_pos.y),
                8.0,
                0.5,
                Color::new(0.72, 0.76, 0.82, 1.0),
            )?;
        }

        let mesh: Mesh = Mesh::from_data(context, builder.build());
        canvas.draw(&mesh, DrawParam::default());
        Ok(())
    }

    fn draw_monster(
        &self,
        context: &Context,
        canvas: &mut Canvas,
        monster: &Monster,
        offset: Vec2,
    ) -> GameResult<()> {
        let mut builder: MeshBuilder = MeshBuilder::new();
        let loc: Vec2 = monster.get_location() + offset;
        let center: Vec2 = monster.center() + offset;
        let radius: f32 = monster.radius();

        // Boss charge telegraph line and glow.
        if let BossChargeState::Windup { target_dir, .. } = monster.charge_state {
            let line_end: Vec2 = center + target_dir * 260.0;
            builder.line(
                &[
                    GlamVec2::new(center.x, center.y),
                    GlamVec2::new(line_end.x, line_end.y),
                ],
                5.0,
                to_ggez_color(GOLD.with_alpha(0.65)),
            )?;
            builder.circle(
                DrawMode::stroke(3.5),
                GlamVec2::new(center.x, center.y),
                radius + 10.0,
                0.8,
                to_ggez_color(GOLD),
            )?;
        }

        let base_color: Color = if monster.hit_flash_timer > 0.0 {
            to_ggez_color(WHITE)
        } else {
            to_ggez_color(monster.kind.color())
        };

        // Shadow.
        builder.circle(
            DrawMode::fill(),
            GlamVec2::new(center.x, loc.y + monster.height + 2.0),
            radius * 0.85,
            0.6,
            Color::new(0.0, 0.0, 0.0, 0.35),
        )?;

        match monster.kind {
            MonsterKind::Slime => {
                builder.circle(
                    DrawMode::fill(),
                    GlamVec2::new(center.x, center.y),
                    radius,
                    0.5,
                    base_color,
                )?;
                builder.circle(
                    DrawMode::stroke(2.0),
                    GlamVec2::new(center.x, center.y),
                    radius,
                    0.5,
                    Color::new(0.08, 0.22, 0.12, 1.0),
                )?;
            }
            MonsterKind::Goblin => {
                let top: GlamVec2 = GlamVec2::new(center.x, loc.y);
                let right: GlamVec2 = GlamVec2::new(loc.x + monster.width, center.y + 4.0);
                let bottom: GlamVec2 = GlamVec2::new(center.x, loc.y + monster.height);
                let left: GlamVec2 = GlamVec2::new(loc.x, center.y + 4.0);
                builder.polygon(DrawMode::fill(), &[top, right, bottom, left], base_color)?;
                builder.polygon(
                    DrawMode::stroke(2.0),
                    &[top, right, bottom, left],
                    Color::new(0.20, 0.05, 0.10, 1.0),
                )?;
            }
            MonsterKind::Brute => {
                builder.rectangle(
                    DrawMode::fill(),
                    Rect::new(loc.x, loc.y, monster.width, monster.height),
                    base_color,
                )?;
                builder.rectangle(
                    DrawMode::stroke(3.0),
                    Rect::new(loc.x, loc.y, monster.width, monster.height),
                    Color::new(0.16, 0.08, 0.28, 1.0),
                )?;
            }
            MonsterKind::Boss => {
                builder.rectangle(
                    DrawMode::fill(),
                    Rect::new(loc.x, loc.y, monster.width, monster.height),
                    base_color,
                )?;
                builder.rectangle(
                    DrawMode::stroke(4.0),
                    Rect::new(loc.x, loc.y, monster.width, monster.height),
                    to_ggez_color(GOLD),
                )?;
                // Dread Ogre horns.
                let left_horn: [GlamVec2; 3] = [
                    GlamVec2::new(loc.x + 8.0, loc.y + 6.0),
                    GlamVec2::new(loc.x - 10.0, loc.y - 16.0),
                    GlamVec2::new(loc.x + 22.0, loc.y + 2.0),
                ];
                let right_horn: [GlamVec2; 3] = [
                    GlamVec2::new(loc.x + monster.width - 8.0, loc.y + 6.0),
                    GlamVec2::new(loc.x + monster.width + 10.0, loc.y - 16.0),
                    GlamVec2::new(loc.x + monster.width - 22.0, loc.y + 2.0),
                ];
                builder.polygon(DrawMode::fill(), &left_horn, to_ggez_color(GOLD))?;
                builder.polygon(DrawMode::fill(), &right_horn, to_ggez_color(GOLD))?;
            }
        }

        // Monster eyes.
        let face: Vec2 = monster.facing.normalized();
        let perp: Vec2 = Vec2::new(-face.y, face.x);
        let eye_offset: f32 = radius * 0.28;
        let eye_spread: f32 = radius * 0.30;
        let eye_radius: f32 = (radius * 0.14).max(2.4);
        let eye_left: Vec2 = center + face * eye_offset + perp * eye_spread;
        let eye_right: Vec2 = center + face * eye_offset - perp * eye_spread;
        let eye_color: Color = if monster.kind == MonsterKind::Boss {
            to_ggez_color(GOLD)
        } else {
            Color::new(0.08, 0.06, 0.08, 1.0)
        };
        builder.circle(
            DrawMode::fill(),
            GlamVec2::new(eye_left.x, eye_left.y),
            eye_radius,
            0.3,
            eye_color,
        )?;
        builder.circle(
            DrawMode::fill(),
            GlamVec2::new(eye_right.x, eye_right.y),
            eye_radius,
            0.3,
            eye_color,
        )?;

        // Overhead health bar for any damaged non-boss monster (including Bot Bro chip damage).
        if monster.kind != MonsterKind::Boss && monster.health < monster.max_health {
            let bar_w: f32 = monster.width.max(32.0);
            let bar_x: f32 = center.x - bar_w * 0.5;
            let bar_y: f32 = loc.y - 10.0;
            let ratio: f32 = monster.health_ratio();
            builder.rectangle(
                DrawMode::fill(),
                Rect::new(bar_x, bar_y, bar_w, 5.0),
                Color::new(0.08, 0.08, 0.10, 0.85),
            )?;
            builder.rectangle(
                DrawMode::fill(),
                Rect::new(bar_x, bar_y, bar_w * ratio, 5.0),
                to_ggez_color(CRIMSON),
            )?;
        }

        let mesh: Mesh = Mesh::from_data(context, builder.build());
        canvas.draw(&mesh, DrawParam::default());
        Ok(())
    }

    fn draw_particles_and_text(
        &self,
        context: &Context,
        canvas: &mut Canvas,
        offset: Vec2,
    ) -> GameResult<()> {
        if !self.game.particles.is_empty() {
            let mut builder: MeshBuilder = MeshBuilder::new();
            for particle in self.game.particles.iter() {
                let pos: Vec2 = particle.position + offset;
                let alpha: f32 = particle.alpha();
                builder.circle(
                    DrawMode::fill(),
                    GlamVec2::new(pos.x, pos.y),
                    particle.radius * (0.5 + 0.5 * alpha),
                    0.5,
                    to_ggez_color(particle.color.with_alpha(alpha)),
                )?;
            }
            let mesh: Mesh = Mesh::from_data(context, builder.build());
            canvas.draw(&mesh, DrawParam::default());
        }

        for floating in self.game.floating_texts.iter() {
            let pos: Vec2 = floating.position + offset;
            let color: Color = to_ggez_color(floating.color.with_alpha(floating.alpha()));
            let mut text: Text = Text::new(
                TextFragment::new(floating.text.as_str())
                    .color(color)
                    .scale(PxScale::from(18.0 * floating.scale)),
            );
            text.set_layout(TextLayout::center());
            canvas.draw(
                &text,
                DrawParam::default().dest(GlamVec2::new(pos.x, pos.y)),
            );
        }

        Ok(())
    }

    fn draw_hud(&self, context: &Context, canvas: &mut Canvas) -> GameResult<()> {
        let mut builder: MeshBuilder = MeshBuilder::new();
        builder.rectangle(
            DrawMode::fill(),
            Rect::new(0.0, 0.0, self.game.arena_width, 54.0),
            Color::new(0.06, 0.07, 0.10, 0.86),
        )?;

        // Bro 1 & Bro 2 HP pips.
        for (idx, player) in self.game.players.iter().enumerate() {
            let base_x: f32 = if idx == 0 {
                20.0
            } else {
                self.game.arena_width - 20.0 - (player.max_health as f32 * 20.0 - 6.0)
            };
            for hp in 0..player.max_health {
                let pip_x: f32 = base_x + hp as f32 * 20.0;
                let filled: bool = hp < player.health;
                let pip_color: Color = if filled {
                    to_ggez_color(player.color)
                } else {
                    Color::new(0.24, 0.25, 0.30, 0.9)
                };
                builder.rectangle(
                    DrawMode::fill(),
                    Rect::new(pip_x, 30.0, 14.0, 12.0),
                    pip_color,
                )?;
            }
        }

        // Boss health bar at bottom of arena when Dread Ogre(s) are active.
        if let Some((boss_hp, boss_max_hp, _)) = self.game.boss_health_summary() {
            let bar_w: f32 = 480.0;
            let bar_x: f32 = (self.game.arena_width - bar_w) * 0.5;
            let bar_y: f32 = self.game.arena_height - 38.0;
            let ratio: f32 = if boss_max_hp > 0.0 {
                (boss_hp / boss_max_hp).max(0.0).min(1.0)
            } else {
                0.0
            };
            builder.rectangle(
                DrawMode::fill(),
                Rect::new(bar_x - 3.0, bar_y - 3.0, bar_w + 6.0, 22.0),
                Color::new(0.07, 0.07, 0.10, 0.92),
            )?;
            builder.rectangle(
                DrawMode::fill(),
                Rect::new(bar_x, bar_y, bar_w * ratio, 16.0),
                to_ggez_color(CRIMSON),
            )?;
        }

        let mesh: Mesh = Mesh::from_data(context, builder.build());
        canvas.draw(&mesh, DrawParam::default());

        // Left: Bro 1 label + score.
        let p1: &Player = &self.game.players[0];
        let p1_label: String = if p1.combo_multiplier() > 1 {
            format!("BRO 1  {}  x{}", p1.score, p1.combo_multiplier())
        } else {
            format!("BRO 1  {}", p1.score)
        };
        let p1_text: Text = Text::new(
            TextFragment::new(p1_label)
                .color(to_ggez_color(TURQUOISE))
                .scale(PxScale::from(18.0)),
        );
        canvas.draw(
            &p1_text,
            DrawParam::default().dest(GlamVec2::new(20.0, 8.0)),
        );

        // Center: Wave + Team Score.
        let center_label: String = format!(
            "WAVE {}/{}  |  TEAM {}  |  FOES {}",
            self.game.wave,
            TOTAL_WAVES,
            self.game.team_score(),
            self.game.monsters_remaining()
        );
        let mut center_text: Text = Text::new(
            TextFragment::new(center_label)
                .color(to_ggez_color(GOLD))
                .scale(PxScale::from(20.0)),
        );
        center_text
            .set_bounds(GlamVec2::new(self.game.arena_width, f32::INFINITY))
            .set_layout(TextLayout {
                h_align: TextAlign::Middle,
                v_align: TextAlign::Begin,
            });
        canvas.draw(
            &center_text,
            DrawParam::default().dest(GlamVec2::new(self.game.arena_width * 0.5, 15.0)),
        );

        // Right: Bro 2 label + mode badge + score.
        let p2: &Player = &self.game.players[1];
        let p2_mode: &str = if self.game.p2_ai_enabled { "BOT" } else { "2P" };
        let p2_label: String = if p2.combo_multiplier() > 1 {
            format!(
                "x{}  {}  [{}] BRO 2",
                p2.combo_multiplier(),
                p2.score,
                p2_mode
            )
        } else {
            format!("{}  [{}] BRO 2", p2.score, p2_mode)
        };
        let mut p2_text: Text = Text::new(
            TextFragment::new(p2_label)
                .color(to_ggez_color(ORANGE))
                .scale(PxScale::from(18.0)),
        );
        p2_text.set_layout(TextLayout {
            h_align: TextAlign::End,
            v_align: TextAlign::Begin,
        });
        canvas.draw(
            &p2_text,
            DrawParam::default().dest(GlamVec2::new(self.game.arena_width - 20.0, 8.0)),
        );

        if let Some((boss_hp, boss_max_hp, boss_count)) = self.game.boss_health_summary() {
            let prefix: String = if boss_count > 1 {
                format!("TWIN DREAD OGRES (x{})", boss_count)
            } else {
                String::from("DREAD OGRE")
            };
            let mut boss_label: Text = Text::new(
                TextFragment::new(format!(
                    "{}  {}/{}",
                    prefix,
                    boss_hp.ceil() as i32,
                    boss_max_hp.round() as i32
                ))
                .color(to_ggez_color(GOLD))
                .scale(PxScale::from(16.0)),
            );
            boss_label
                .set_bounds(GlamVec2::new(self.game.arena_width, f32::INFINITY))
                .set_layout(TextLayout {
                    h_align: TextAlign::Middle,
                    v_align: TextAlign::Begin,
                });
            canvas.draw(
                &boss_label,
                DrawParam::default().dest(GlamVec2::new(
                    self.game.arena_width * 0.5,
                    self.game.arena_height - 58.0,
                )),
            );
        }

        Ok(())
    }

    fn draw_overlay(&self, context: &Context, canvas: &mut Canvas) -> GameResult<()> {
        let (title, subtitle, hint, accent): (String, String, String, ColorRgba) = match self
            .game
            .phase
        {
            GamePhase::Playing => return Ok(()),
            GamePhase::Title => {
                let mode: &str = if self.game.p2_ai_enabled {
                    "1P + Bot Bro (press B for 2P Local)"
                } else {
                    "2P Local Co-op (press B for Bot Bro)"
                };
                (
                    String::from("HAMMER BROS"),
                    format!("2-Player Dungeon Wave Survival  |  {}", mode),
                    String::from(
                        "P1: WASD + Space/F   |   P2: Arrows + Enter   |   Press SPACE or ENTER to Start",
                    ),
                    GOLD,
                )
            }
            GamePhase::WaveBanner => (
                format!("WAVE {} OF {}", self.game.wave, TOTAL_WAVES),
                self.game.wave_title().to_string(),
                String::from("Grab your hammers!"),
                GOLD,
            ),
            GamePhase::Paused => (
                String::from("PAUSED"),
                String::from("Catch your breath, bros."),
                String::from(
                    "Press P / ESC to Resume   |   R to Restart   |   B to Toggle Bot Bro",
                ),
                TURQUOISE,
            ),
            GamePhase::Victory => (
                String::from("VICTORY!"),
                format!(
                    "All {} Waves Cleared!   Team Score: {}   (Bro 1: {}  |  Bro 2: {})",
                    TOTAL_WAVES,
                    self.game.team_score(),
                    self.game.players[0].score,
                    self.game.players[1].score
                ),
                String::from("Press R to Play Again"),
                GOLD,
            ),
            GamePhase::GameOver => (
                String::from("GAME OVER"),
                format!(
                    "Fell on Wave {}   |   Team Score: {}   (Bro 1: {}  |  Bro 2: {})",
                    self.game.wave,
                    self.game.team_score(),
                    self.game.players[0].score,
                    self.game.players[1].score
                ),
                String::from("Press R to Retry"),
                CRIMSON,
            ),
        };

        let dim_alpha: f32 = if self.game.phase == GamePhase::WaveBanner {
            0.35
        } else {
            0.68
        };
        let panel_h: f32 = if self.game.phase == GamePhase::WaveBanner {
            150.0
        } else {
            240.0
        };
        let panel_y: f32 = (self.game.arena_height - panel_h) * 0.5;
        let center_x: f32 = self.game.arena_width * 0.5;
        let centered_layout: TextLayout = TextLayout {
            h_align: TextAlign::Middle,
            v_align: TextAlign::Begin,
        };

        let mut builder: MeshBuilder = MeshBuilder::new();
        builder.rectangle(
            DrawMode::fill(),
            Rect::new(0.0, 0.0, self.game.arena_width, self.game.arena_height),
            Color::new(0.03, 0.04, 0.06, dim_alpha),
        )?;
        builder.rectangle(
            DrawMode::fill(),
            Rect::new(160.0, panel_y, self.game.arena_width - 320.0, panel_h),
            Color::new(0.09, 0.10, 0.14, 0.94),
        )?;
        builder.rectangle(
            DrawMode::stroke(3.0),
            Rect::new(160.0, panel_y, self.game.arena_width - 320.0, panel_h),
            to_ggez_color(accent),
        )?;
        let mesh: Mesh = Mesh::from_data(context, builder.build());
        canvas.draw(&mesh, DrawParam::default());

        let mut title_text: Text = Text::new(
            TextFragment::new(title)
                .color(to_ggez_color(accent))
                .scale(PxScale::from(52.0)),
        );
        title_text
            .set_bounds(GlamVec2::new(self.game.arena_width - 360.0, f32::INFINITY))
            .set_layout(centered_layout);
        canvas.draw(
            &title_text,
            DrawParam::default().dest(GlamVec2::new(center_x, panel_y + 24.0)),
        );

        let mut subtitle_text: Text = Text::new(
            TextFragment::new(subtitle)
                .color(to_ggez_color(WHITE))
                .scale(PxScale::from(22.0)),
        );
        subtitle_text
            .set_bounds(GlamVec2::new(self.game.arena_width - 360.0, f32::INFINITY))
            .set_layout(centered_layout);
        canvas.draw(
            &subtitle_text,
            DrawParam::default().dest(GlamVec2::new(center_x, panel_y + 92.0)),
        );

        let pulse: f32 = 0.72 + 0.28 * (self.game.elapsed_time * PI * 1.4).sin().abs();
        let mut hint_text: Text = Text::new(
            TextFragment::new(hint)
                .color(to_ggez_color(WHITE.with_alpha(pulse)))
                .scale(PxScale::from(18.0)),
        );
        hint_text
            .set_bounds(GlamVec2::new(self.game.arena_width - 360.0, f32::INFINITY))
            .set_layout(centered_layout);
        canvas.draw(
            &hint_text,
            DrawParam::default().dest(GlamVec2::new(center_x, panel_y + panel_h - 52.0)),
        );

        Ok(())
    }
}

impl EventHandler for MyGame {
    fn update(&mut self, context: &mut Context) -> GameResult {
        let dt: f32 = context.time.delta().as_secs_f32();
        let input: InputState = Self::read_input(context);
        self.game.update(dt, input);
        let _ = self.game.drain_sound_events();
        Ok(())
    }

    fn draw(&mut self, context: &mut Context) -> GameResult {
        let mut canvas: Canvas = Canvas::from_frame(context, to_ggez_color(ARENA_WALL_BASE));
        let offset: Vec2 = self.game.shake_offset;

        canvas.draw(
            &self.background_mesh,
            DrawParam::default().dest(GlamVec2::new(offset.x, offset.y)),
        );
        self.draw_torches(context, &mut canvas, offset)?;

        for monster in self.game.monsters.iter() {
            self.draw_monster(context, &mut canvas, monster, offset)?;
        }

        for player in self.game.players.iter() {
            self.draw_player(context, &mut canvas, player, offset)?;
        }

        self.draw_particles_and_text(context, &mut canvas, offset)?;
        self.draw_hud(context, &mut canvas)?;
        self.draw_overlay(context, &mut canvas)?;

        canvas.finish(context)?;
        Ok(())
    }
}
