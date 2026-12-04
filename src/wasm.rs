use std::collections::HashSet;
use std::f64::consts::PI;

use js_sys::Array;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Document, Element, HtmlCanvasElement, Window};

use crate::game::{
    GamePhase, GameState, SoundEvent, DEFAULT_ARENA_HEIGHT, DEFAULT_ARENA_WIDTH, TOTAL_WAVES,
};
use crate::geometry::{
    ColorRgba, Vec2, ARENA_FLOOR_DARK, ARENA_FLOOR_LIGHT, ARENA_WALL_BASE, ARENA_WALL_TRIM,
    CRIMSON, GOLD, ORANGE, REVIVE_GREEN, TURQUOISE, WALL_THICKNESS, WHITE,
};
use crate::hammer::{HAMMER_HEAD_RADIUS, HAMMER_REACH};
use crate::input::{InputState, PlayerInput};
use crate::monster::{BossChargeState, Monster, MonsterKind};
use crate::player::{Player, PLAYER_REVIVE_RADIUS};

const TILE_SIZE: f64 = 48.0;

#[wasm_bindgen]
pub struct WasmGame {
    ctx: CanvasRenderingContext2d,
    game: GameState,
    pressed_keys: HashSet<String>,
    virtual_stick: Vec2,
    virtual_swing: bool,
}

#[wasm_bindgen]
impl WasmGame {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas_id: &str) -> Result<WasmGame, JsValue> {
        let window: Window =
            web_sys::window().ok_or_else(|| JsValue::from_str("Missing browser window"))?;
        let document: Document = window
            .document()
            .ok_or_else(|| JsValue::from_str("Missing browser document"))?;
        let element: Element = document
            .get_element_by_id(canvas_id)
            .ok_or_else(|| JsValue::from_str(&format!("Canvas '{}' not found", canvas_id)))?;
        let canvas: HtmlCanvasElement = element
            .dyn_into::<HtmlCanvasElement>()
            .map_err(|_| JsValue::from_str("Target element is not an HTMLCanvasElement"))?;

        canvas.set_width(DEFAULT_ARENA_WIDTH as u32);
        canvas.set_height(DEFAULT_ARENA_HEIGHT as u32);

        let raw_ctx: js_sys::Object = canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("Could not acquire 2D canvas context"))?;
        let ctx: CanvasRenderingContext2d = raw_ctx
            .dyn_into::<CanvasRenderingContext2d>()
            .map_err(|_| JsValue::from_str("Context is not CanvasRenderingContext2d"))?;

        let game: GameState = GameState::with_default_arena();
        let instance: WasmGame = WasmGame {
            ctx,
            game,
            pressed_keys: HashSet::new(),
            virtual_stick: Vec2::zero(),
            virtual_swing: false,
        };
        instance.render();
        Ok(instance)
    }

    pub fn set_key(&mut self, code: &str, pressed: bool) {
        if pressed {
            self.pressed_keys.insert(code.to_string());
        } else {
            self.pressed_keys.remove(code);
        }
    }

    pub fn set_virtual_stick(&mut self, x: f32, y: f32) {
        let clamped_x: f32 = if x.is_finite() {
            x.max(-1.0).min(1.0)
        } else {
            0.0
        };
        let clamped_y: f32 = if y.is_finite() {
            y.max(-1.0).min(1.0)
        } else {
            0.0
        };
        self.virtual_stick = Vec2::new(clamped_x, clamped_y);
    }

    pub fn set_virtual_swing(&mut self, pressed: bool) {
        self.virtual_swing = pressed;
    }

    pub fn clear_keys(&mut self) {
        self.pressed_keys.clear();
        self.virtual_stick = Vec2::zero();
        self.virtual_swing = false;
    }

    pub fn step(&mut self, dt_seconds: f32) {
        let input: InputState = self.build_input_state();
        self.game.update(dt_seconds, input);
        self.render();
    }

    pub fn start(&mut self) {
        self.game.start_game();
        self.render();
    }

    pub fn restart(&mut self) {
        self.game.restart();
        self.render();
    }

    pub fn toggle_pause(&mut self) {
        self.game.toggle_pause();
        self.render();
    }

    pub fn toggle_p2_ai(&mut self) {
        self.game.toggle_p2_ai();
        self.render();
    }

    pub fn set_p2_ai(&mut self, enabled: bool) {
        self.game.set_p2_ai(enabled);
        self.render();
    }

    pub fn is_p2_ai(&self) -> bool {
        self.game.p2_ai_enabled
    }

    pub fn set_mobile_mode(&mut self, enabled: bool) {
        self.game.set_mobile_mode(enabled);
        self.render();
    }

    pub fn is_mobile_mode(&self) -> bool {
        self.game.is_mobile_mode()
    }

    pub fn phase_name(&self) -> String {
        self.game.phase.as_str().to_string()
    }

    pub fn wave(&self) -> u32 {
        self.game.wave as u32
    }

    pub fn total_waves(&self) -> u32 {
        TOTAL_WAVES as u32
    }

    pub fn team_score(&self) -> u32 {
        self.game.team_score()
    }

    pub fn p1_score(&self) -> u32 {
        self.game.players[0].score
    }

    pub fn p2_score(&self) -> u32 {
        self.game.players[1].score
    }

    pub fn monsters_remaining(&self) -> u32 {
        self.game.monsters_remaining() as u32
    }

    pub fn drain_sound_events(&mut self) -> Array {
        let events: Vec<SoundEvent> = self.game.drain_sound_events();
        let output: Array = Array::new();
        for event in events {
            output.push(&JsValue::from_str(event.as_str()));
        }
        output
    }
}

impl WasmGame {
    fn is_pressed(&self, code: &str) -> bool {
        self.pressed_keys.contains(code)
    }

    fn build_input_state(&self) -> InputState {
        let analog_axis: Option<Vec2> = if self.virtual_stick.length_squared() > 0.0 {
            Some(self.virtual_stick)
        } else {
            None
        };

        let player1: PlayerInput = PlayerInput {
            up: self.is_pressed("KeyW"),
            down: self.is_pressed("KeyS"),
            left: self.is_pressed("KeyA"),
            right: self.is_pressed("KeyD"),
            swing: self.is_pressed("Space") || self.is_pressed("KeyF") || self.virtual_swing,
            analog_axis,
        };

        let player2: PlayerInput = if self.game.mobile_mode {
            PlayerInput::default()
        } else {
            PlayerInput {
                up: self.is_pressed("ArrowUp"),
                down: self.is_pressed("ArrowDown"),
                left: self.is_pressed("ArrowLeft"),
                right: self.is_pressed("ArrowRight"),
                swing: self.is_pressed("Enter")
                    || self.is_pressed("ShiftRight")
                    || self.is_pressed("Slash"),
                analog_axis: None,
            }
        };

        InputState {
            player1,
            player2,
            start: self.is_pressed("Space") || self.is_pressed("Enter"),
            restart: self.is_pressed("KeyR"),
            toggle_ai: !self.game.mobile_mode && self.is_pressed("KeyB"),
            pause: self.is_pressed("KeyP") || self.is_pressed("Escape"),
        }
    }

    fn render(&self) {
        let width: f64 = self.game.arena_width as f64;
        let height: f64 = self.game.arena_height as f64;
        let shake: Vec2 = self.game.shake_offset;

        self.ctx.save();
        self.ctx.set_fill_style_str(&ARENA_WALL_BASE.to_css_rgba());
        self.ctx.fill_rect(0.0, 0.0, width, height);

        let _ = self.ctx.translate(shake.x as f64, shake.y as f64);

        self.draw_arena(width, height);
        self.draw_torches(width, height);

        for monster in self.game.monsters.iter() {
            self.draw_monster(monster);
        }

        for player in self.game.players.iter() {
            self.draw_player(player);
        }

        self.draw_particles();
        self.draw_floating_texts();

        self.ctx.restore();

        self.draw_hud(width, height);
        self.draw_overlay(width, height);
    }

    fn draw_arena(&self, width: f64, height: f64) {
        let wall: f64 = WALL_THICKNESS as f64;
        let inner_w: f64 = width - wall * 2.0;
        let inner_h: f64 = height - wall * 2.0;

        // Outer stone brick seams.
        self.ctx.set_stroke_style_str("rgba(255, 255, 255, 0.05)");
        self.ctx.set_line_width(1.5);
        let mut x: f64 = 0.0;
        while x < width {
            self.ctx.begin_path();
            self.ctx.move_to(x, 0.0);
            self.ctx.line_to(x, wall);
            self.ctx.move_to(x, height - wall);
            self.ctx.line_to(x, height);
            self.ctx.stroke();
            x += 54.0;
        }
        let mut y: f64 = 0.0;
        while y < height {
            self.ctx.begin_path();
            self.ctx.move_to(0.0, y);
            self.ctx.line_to(wall, y);
            self.ctx.move_to(width - wall, y);
            self.ctx.line_to(width, y);
            self.ctx.stroke();
            y += 48.0;
        }

        // Checkerboard dungeon stone floor.
        let dark_css: String = ARENA_FLOOR_DARK.to_css_rgba();
        let light_css: String = ARENA_FLOOR_LIGHT.to_css_rgba();
        let cols: usize = (inner_w / TILE_SIZE).ceil() as usize;
        let rows: usize = (inner_h / TILE_SIZE).ceil() as usize;

        for row in 0..rows {
            for col in 0..cols {
                let tx: f64 = wall + col as f64 * TILE_SIZE;
                let ty: f64 = wall + row as f64 * TILE_SIZE;
                let tw: f64 = TILE_SIZE.min(width - wall - tx);
                let th: f64 = TILE_SIZE.min(height - wall - ty);
                if (row + col) % 2 == 0 {
                    self.ctx.set_fill_style_str(&dark_css);
                } else {
                    self.ctx.set_fill_style_str(&light_css);
                }
                self.ctx.fill_rect(tx, ty, tw, th);
            }
        }

        // Subtle center dungeon crest ring.
        self.ctx.save();
        self.ctx.set_stroke_style_str("rgba(255, 214, 56, 0.08)");
        self.ctx.set_line_width(3.0);
        self.ctx.begin_path();
        let _ = self
            .ctx
            .arc(width * 0.5, height * 0.5, 118.0, 0.0, PI * 2.0);
        self.ctx.stroke();
        self.ctx.begin_path();
        let _ = self.ctx.arc(width * 0.5, height * 0.5, 62.0, 0.0, PI * 2.0);
        self.ctx.stroke();
        self.ctx.restore();

        // Inner wall trim + drop shadow onto floor.
        self.ctx.set_stroke_style_str("rgba(0, 0, 0, 0.45)");
        self.ctx.set_line_width(8.0);
        self.ctx
            .stroke_rect(wall + 2.0, wall + 2.0, inner_w - 4.0, inner_h - 4.0);

        self.ctx
            .set_stroke_style_str(&ARENA_WALL_TRIM.to_css_rgba());
        self.ctx.set_line_width(4.0);
        self.ctx.stroke_rect(wall, wall, inner_w, inner_h);
    }

    fn draw_torches(&self, width: f64, height: f64) {
        let offset: f64 = WALL_THICKNESS as f64 + 26.0;
        let positions: [(f64, f64); 4] = [
            (offset, offset),
            (width - offset, offset),
            (offset, height - offset),
            (width - offset, height - offset),
        ];

        for (idx, &(tx, ty)) in positions.iter().enumerate() {
            let phase: f64 = self.game.elapsed_time as f64 * 9.5 + idx as f64 * 1.9;
            let flicker: f64 = phase.sin() * 2.4 + (phase * 1.8).cos() * 1.4;

            // Layered warm ambient torch glow.
            self.ctx.set_fill_style_str("rgba(255, 148, 38, 0.08)");
            self.ctx.begin_path();
            let _ = self.ctx.arc(tx, ty, 54.0 + flicker * 3.0, 0.0, PI * 2.0);
            self.ctx.fill();

            self.ctx.set_fill_style_str("rgba(255, 170, 48, 0.14)");
            self.ctx.begin_path();
            let _ = self.ctx.arc(tx, ty, 30.0 + flicker * 1.8, 0.0, PI * 2.0);
            self.ctx.fill();

            // Iron brazier bowl.
            self.ctx.set_fill_style_str("#26222c");
            self.ctx.begin_path();
            let _ = self.ctx.arc(tx, ty, 13.0, 0.0, PI * 2.0);
            self.ctx.fill();
            self.ctx.set_stroke_style_str("#7a6244");
            self.ctx.set_line_width(2.5);
            self.ctx.stroke();

            // Outer orange flame.
            self.ctx.set_fill_style_str("rgba(255, 122, 24, 0.92)");
            self.ctx.begin_path();
            let _ = self
                .ctx
                .arc(tx, ty - 1.0, 7.6 + flicker * 0.45, 0.0, PI * 2.0);
            self.ctx.fill();

            // Inner bright core.
            self.ctx.set_fill_style_str("rgba(255, 238, 130, 0.98)");
            self.ctx.begin_path();
            let _ = self
                .ctx
                .arc(tx, ty - 2.0, 4.0 + flicker * 0.25, 0.0, PI * 2.0);
            self.ctx.fill();
        }
    }

    fn draw_player(&self, player: &Player) {
        let loc: Vec2 = player.get_location();
        let (w, h): (f32, f32) = player.get_dimensions();
        let center: Vec2 = player.center();
        let cx: f64 = center.x as f64;
        let cy: f64 = center.y as f64;
        let half_w: f64 = (w * 0.5) as f64;
        let half_h: f64 = (h * 0.5) as f64;

        // Revive zone ring when downed.
        if player.is_downed() {
            let pulse: f64 = 0.42 + 0.18 * (self.game.elapsed_time as f64 * 5.0).sin();
            self.ctx.save();
            self.ctx
                .set_fill_style_str(&format!("rgba(82, 245, 143, {:.3})", pulse * 0.25));
            self.ctx.begin_path();
            let _ = self
                .ctx
                .arc(cx, cy, PLAYER_REVIVE_RADIUS as f64, 0.0, PI * 2.0);
            self.ctx.fill();

            self.ctx
                .set_stroke_style_str(&REVIVE_GREEN.with_alpha(pulse as f32).to_css_rgba());
            self.ctx.set_line_width(2.5);
            self.ctx.stroke();

            let ratio: f64 = player.revive_ratio() as f64;
            if ratio > 0.0 {
                self.ctx.set_stroke_style_str(&REVIVE_GREEN.to_css_rgba());
                self.ctx.set_line_width(5.5);
                self.ctx.begin_path();
                let _ = self.ctx.arc(
                    cx,
                    cy,
                    PLAYER_REVIVE_RADIUS as f64,
                    -PI * 0.5,
                    -PI * 0.5 + PI * 2.0 * ratio,
                );
                self.ctx.stroke();
            }

            self.ctx.set_font("bold 12px monospace");
            self.ctx.set_text_align("center");
            self.ctx.set_fill_style_str("#7dffb0");
            let _ = self.ctx.fill_text("REVIVE!", cx, (loc.y - 12.0) as f64);
            self.ctx.restore();
        }

        // Ground shadow.
        self.ctx.save();
        self.ctx.set_fill_style_str("rgba(0, 0, 0, 0.36)");
        self.ctx.begin_path();
        let _ = self.ctx.ellipse(
            cx,
            cy + half_h + 2.0,
            half_w * 0.92,
            6.5,
            0.0,
            0.0,
            PI * 2.0,
        );
        self.ctx.fill();
        self.ctx.restore();

        // Active hammer swoosh + weapon drawn behind/around player.
        if player.is_alive() {
            self.draw_player_hammer(player, cx, cy);
        }

        let alpha: f64 = if player.is_downed() {
            0.52
        } else if player.is_invulnerable() && ((self.game.elapsed_time * 16.0) as i32 % 2 == 0) {
            0.52
        } else {
            1.0
        };

        let bob_y: f64 = if player.is_alive() {
            (player.walk_cycle as f64).sin().abs() * -2.2
        } else {
            3.0
        };

        self.ctx.save();
        self.ctx.set_global_alpha(alpha);
        let _ = self.ctx.translate(cx, cy + bob_y);

        // Armored tunic body.
        let body_css: String = if player.hit_flash_timer > 0.0 {
            WHITE.to_css_rgba()
        } else {
            player.color.to_css_rgba()
        };
        self.ctx.set_fill_style_str(&body_css);
        self.ctx.begin_path();
        self.ctx
            .rect(-half_w, -half_h + 4.0, w as f64, (h - 4.0) as f64);
        self.ctx.fill();
        self.ctx.set_stroke_style_str("#10131c");
        self.ctx.set_line_width(2.5);
        self.ctx.stroke();

        // Leather belt + gold buckle.
        self.ctx.set_fill_style_str("#261b16");
        self.ctx
            .fill_rect(-half_w + 1.0, 4.0, (w - 2.0) as f64, 5.0);
        self.ctx.set_fill_style_str(&GOLD.to_css_rgba());
        self.ctx.fill_rect(-3.5, 4.0, 7.0, 5.0);

        // Domed metallic bro helmet.
        self.ctx.set_fill_style_str("#cfd7e6");
        self.ctx.begin_path();
        let _ = self.ctx.arc(0.0, -4.0, half_w * 0.92, PI, PI * 2.0);
        self.ctx.close_path();
        self.ctx.fill();
        self.ctx.set_stroke_style_str("#10131c");
        self.ctx.set_line_width(2.0);
        self.ctx.stroke();

        // Helmet crest stripe matching bro color.
        self.ctx.set_fill_style_str(&player.color.to_css_rgba());
        self.ctx.fill_rect(-4.0, -half_h - 1.0, 8.0, 10.0);

        // Visor + directional eyes.
        let face: Vec2 = player.facing.normalized();
        let perp: Vec2 = Vec2::new(-face.y, face.x);
        let eye_x: f64 = (face.x * 5.0) as f64;
        let eye_y: f64 = (face.y * 4.0) as f64 - 1.0;
        let lx: f64 = eye_x + (perp.x * 5.0) as f64;
        let ly: f64 = eye_y + (perp.y * 5.0) as f64;
        let rx: f64 = eye_x - (perp.x * 5.0) as f64;
        let ry: f64 = eye_y - (perp.y * 5.0) as f64;

        if player.is_downed() {
            self.ctx.set_stroke_style_str(&CRIMSON.to_css_rgba());
            self.ctx.set_line_width(2.0);
            for &(ex, ey) in &[(lx, ly), (rx, ry)] {
                self.ctx.begin_path();
                self.ctx.move_to(ex - 2.5, ey - 2.5);
                self.ctx.line_to(ex + 2.5, ey + 2.5);
                self.ctx.move_to(ex + 2.5, ey - 2.5);
                self.ctx.line_to(ex - 2.5, ey + 2.5);
                self.ctx.stroke();
            }
        } else {
            self.ctx.set_fill_style_str("#ffffff");
            self.ctx.begin_path();
            let _ = self.ctx.arc(lx, ly, 3.2, 0.0, PI * 2.0);
            let _ = self.ctx.arc(rx, ry, 3.2, 0.0, PI * 2.0);
            self.ctx.fill();

            self.ctx.set_fill_style_str("#0c0f16");
            self.ctx.begin_path();
            let _ = self.ctx.arc(
                lx + (face.x * 1.1) as f64,
                ly + (face.y * 1.1) as f64,
                1.7,
                0.0,
                PI * 2.0,
            );
            let _ = self.ctx.arc(
                rx + (face.x * 1.1) as f64,
                ry + (face.y * 1.1) as f64,
                1.7,
                0.0,
                PI * 2.0,
            );
            self.ctx.fill();
        }

        self.ctx.restore();
    }

    fn draw_player_hammer(&self, player: &Player, cx: f64, cy: f64) {
        if player.hammer.is_swinging() {
            let start_ang: f64 = player.hammer.start_angle() as f64;
            let curr_ang: f64 = player.hammer.current_angle() as f64;
            let anticlockwise: bool = player.hammer.swing_direction() < 0.0;
            let progress: f64 = player.hammer.swing_progress() as f64;
            let swoosh_alpha: f32 = (0.48 * (1.0 - progress * 0.65)) as f32;

            // Translucent swing swoosh ribbon.
            self.ctx.save();
            self.ctx
                .set_stroke_style_str(&player.color.with_alpha(swoosh_alpha).to_css_rgba());
            self.ctx.set_line_width(24.0);
            self.ctx.set_line_cap("round");
            self.ctx.begin_path();
            let _ = self.ctx.arc_with_anticlockwise(
                cx,
                cy,
                HAMMER_REACH as f64 * 0.92,
                start_ang,
                curr_ang,
                anticlockwise,
            );
            self.ctx.stroke();

            // Bright outer edge highlight on swoosh.
            self.ctx
                .set_stroke_style_str(&WHITE.with_alpha(swoosh_alpha * 0.75).to_css_rgba());
            self.ctx.set_line_width(5.0);
            self.ctx.begin_path();
            let _ = self.ctx.arc_with_anticlockwise(
                cx,
                cy,
                HAMMER_REACH as f64 + 6.0,
                start_ang,
                curr_ang,
                anticlockwise,
            );
            self.ctx.stroke();

            // Hammer shaft & forged iron mallet head.
            let _ = self.ctx.translate(cx, cy);
            let _ = self.ctx.rotate(curr_ang);

            self.ctx.set_fill_style_str("#7d4f28");
            self.ctx
                .fill_rect(8.0, -3.5, HAMMER_REACH as f64 - 8.0, 7.0);
            self.ctx.set_stroke_style_str("#26150a");
            self.ctx.set_line_width(1.5);
            self.ctx
                .stroke_rect(8.0, -3.5, HAMMER_REACH as f64 - 8.0, 7.0);

            let head_w: f64 = 24.0;
            let head_h: f64 = HAMMER_HEAD_RADIUS as f64 * 2.0;
            let head_x: f64 = HAMMER_REACH as f64 - head_w * 0.5;
            self.ctx.set_fill_style_str("#b6c2d4");
            self.ctx.fill_rect(head_x, -head_h * 0.5, head_w, head_h);
            self.ctx.set_fill_style_str("#e7eef8");
            self.ctx
                .fill_rect(head_x + 3.0, -head_h * 0.5 + 3.0, 6.0, head_h - 6.0);
            self.ctx.set_stroke_style_str(&player.color.to_css_rgba());
            self.ctx.set_line_width(2.5);
            self.ctx.stroke_rect(head_x, -head_h * 0.5, head_w, head_h);
            self.ctx.restore();
        } else {
            // Resting hammer tucked at the bro's flank.
            let rest_angle: f64 = player.facing.angle() as f64 + 0.62;
            self.ctx.save();
            let _ = self.ctx.translate(cx, cy);
            let _ = self.ctx.rotate(rest_angle);
            self.ctx.set_fill_style_str("#7d4f28");
            self.ctx.fill_rect(8.0, -2.5, 22.0, 5.0);
            self.ctx.set_fill_style_str("#adb8ca");
            self.ctx.fill_rect(23.0, -9.0, 12.0, 18.0);
            self.ctx.set_stroke_style_str("#141720");
            self.ctx.set_line_width(1.5);
            self.ctx.stroke_rect(23.0, -9.0, 12.0, 18.0);
            self.ctx.restore();
        }
    }

    fn draw_monster(&self, monster: &Monster) {
        let loc: Vec2 = monster.get_location();
        let center: Vec2 = monster.center();
        let cx: f64 = center.x as f64;
        let cy: f64 = center.y as f64;
        let r: f64 = monster.radius() as f64;

        // Boss charge telegraph.
        if let BossChargeState::Windup { target_dir, .. } = monster.charge_state {
            let pulse: f64 = 0.55 + 0.4 * (self.game.elapsed_time as f64 * 20.0).sin().abs();
            self.ctx.save();
            let dash: Array = Array::new();
            dash.push(&JsValue::from_f64(12.0));
            dash.push(&JsValue::from_f64(8.0));
            let _ = self.ctx.set_line_dash(&dash);
            self.ctx
                .set_stroke_style_str(&format!("rgba(255, 214, 56, {:.3})", pulse));
            self.ctx.set_line_width(6.0);
            self.ctx.begin_path();
            self.ctx.move_to(cx, cy);
            self.ctx.line_to(
                cx + target_dir.x as f64 * 320.0,
                cy + target_dir.y as f64 * 320.0,
            );
            self.ctx.stroke();

            let empty_dash: Array = Array::new();
            let _ = self.ctx.set_line_dash(&empty_dash);
            self.ctx.set_stroke_style_str(&CRIMSON.to_css_rgba());
            self.ctx.set_line_width(4.0);
            self.ctx.begin_path();
            let _ = self.ctx.arc(cx, cy, r + 10.0, 0.0, PI * 2.0);
            self.ctx.stroke();
            self.ctx.restore();
        } else if let BossChargeState::Charging { dir, .. } = monster.charge_state {
            self.ctx.save();
            self.ctx.set_fill_style_str("rgba(255, 86, 48, 0.25)");
            self.ctx.begin_path();
            let _ = self.ctx.arc(
                cx - dir.x as f64 * 22.0,
                cy - dir.y as f64 * 22.0,
                r * 0.95,
                0.0,
                PI * 2.0,
            );
            self.ctx.fill();
            self.ctx.restore();
        }

        // Shadow.
        self.ctx.save();
        self.ctx.set_fill_style_str("rgba(0, 0, 0, 0.35)");
        self.ctx.begin_path();
        let _ = self
            .ctx
            .ellipse(cx, cy + r + 2.0, r * 0.9, r * 0.32, 0.0, 0.0, PI * 2.0);
        self.ctx.fill();
        self.ctx.restore();

        let fill_css: String = if monster.hit_flash_timer > 0.0 {
            WHITE.to_css_rgba()
        } else {
            monster.kind.color().to_css_rgba()
        };

        self.ctx.save();
        let _ = self.ctx.translate(cx, cy);

        match monster.kind {
            MonsterKind::Slime => {
                let wobble: f64 = (monster.anim_time as f64 * 7.5).sin() * 0.10;
                let rx: f64 = r * (1.0 + wobble);
                let ry: f64 = r * (1.0 - wobble);
                self.ctx.set_fill_style_str(&fill_css);
                self.ctx.begin_path();
                let _ = self.ctx.ellipse(0.0, 2.0, rx, ry, 0.0, 0.0, PI * 2.0);
                self.ctx.fill();
                self.ctx.set_stroke_style_str("#0f3a1c");
                self.ctx.set_line_width(2.2);
                self.ctx.stroke();

                // Glossy slime sheen.
                self.ctx.set_fill_style_str("rgba(255, 255, 255, 0.42)");
                self.ctx.begin_path();
                let _ = self.ctx.ellipse(
                    -r * 0.32,
                    -r * 0.28,
                    r * 0.26,
                    r * 0.15,
                    -0.45,
                    0.0,
                    PI * 2.0,
                );
                self.ctx.fill();
            }
            MonsterKind::Goblin => {
                // Nimble pointy-eared goblin silhouette.
                self.ctx.set_fill_style_str(&fill_css);
                self.ctx.begin_path();
                self.ctx.move_to(0.0, -r - 2.0);
                self.ctx.line_to(r + 5.0, -r * 0.25);
                self.ctx.line_to(r * 0.82, r * 0.82);
                self.ctx.line_to(0.0, r + 1.0);
                self.ctx.line_to(-r * 0.82, r * 0.82);
                self.ctx.line_to(-r - 5.0, -r * 0.25);
                self.ctx.close_path();
                self.ctx.fill();
                self.ctx.set_stroke_style_str("#2d0b18");
                self.ctx.set_line_width(2.2);
                self.ctx.stroke();
            }
            MonsterKind::Brute => {
                // Bulky armored dungeon brute with iron pauldrons.
                self.ctx.set_fill_style_str(&fill_css);
                self.ctx.fill_rect(-r, -r, r * 2.0, r * 2.0);
                self.ctx.set_stroke_style_str("#1f0f36");
                self.ctx.set_line_width(3.0);
                self.ctx.stroke_rect(-r, -r, r * 2.0, r * 2.0);

                self.ctx.set_fill_style_str("#3a2858");
                self.ctx.fill_rect(-r - 3.0, -r + 2.0, 10.0, 16.0);
                self.ctx.fill_rect(r - 7.0, -r + 2.0, 10.0, 16.0);
            }
            MonsterKind::Boss => {
                // Dread Ogre massive body + golden horns + spiked armor.
                self.ctx.set_fill_style_str(&fill_css);
                self.ctx.fill_rect(-r, -r, r * 2.0, r * 2.0);
                self.ctx.set_stroke_style_str(&GOLD.to_css_rgba());
                self.ctx.set_line_width(3.5);
                self.ctx.stroke_rect(-r, -r, r * 2.0, r * 2.0);

                // Curved golden horns.
                self.ctx.set_fill_style_str(&GOLD.to_css_rgba());
                self.ctx.begin_path();
                self.ctx.move_to(-r + 8.0, -r + 4.0);
                self.ctx.line_to(-r - 12.0, -r - 18.0);
                self.ctx.line_to(-r + 22.0, -r + 2.0);
                self.ctx.close_path();
                self.ctx.fill();

                self.ctx.begin_path();
                self.ctx.move_to(r - 8.0, -r + 4.0);
                self.ctx.line_to(r + 12.0, -r - 18.0);
                self.ctx.line_to(r - 22.0, -r + 2.0);
                self.ctx.close_path();
                self.ctx.fill();

                // Fanged grin.
                self.ctx.set_fill_style_str("#21090d");
                self.ctx.fill_rect(-16.0, 12.0, 32.0, 9.0);
                self.ctx.set_fill_style_str("#fff6dc");
                self.ctx.fill_rect(-13.0, 12.0, 5.0, 6.0);
                self.ctx.fill_rect(8.0, 12.0, 5.0, 6.0);
            }
        }

        // Monster eyes pointing along facing direction.
        let face: Vec2 = monster.facing.normalized();
        let perp: Vec2 = Vec2::new(-face.y, face.x);
        let eye_offset: f64 = r * 0.25;
        let eye_spread: f64 = r * 0.30;
        let eye_r: f64 = (r * 0.16).max(2.6);
        let lx: f64 = face.x as f64 * eye_offset + perp.x as f64 * eye_spread;
        let ly: f64 = face.y as f64 * eye_offset + perp.y as f64 * eye_spread - r * 0.08;
        let rx: f64 = face.x as f64 * eye_offset - perp.x as f64 * eye_spread;
        let ry: f64 = face.y as f64 * eye_offset - perp.y as f64 * eye_spread - r * 0.08;

        let eye_fill: &str = if monster.kind == MonsterKind::Boss {
            "#ffde4d"
        } else {
            "#ffffff"
        };
        self.ctx.set_fill_style_str(eye_fill);
        self.ctx.begin_path();
        let _ = self.ctx.arc(lx, ly, eye_r, 0.0, PI * 2.0);
        let _ = self.ctx.arc(rx, ry, eye_r, 0.0, PI * 2.0);
        self.ctx.fill();

        self.ctx.set_fill_style_str("#12090e");
        self.ctx.begin_path();
        let _ = self.ctx.arc(
            lx + face.x as f64 * 1.2,
            ly + face.y as f64 * 1.2,
            eye_r * 0.55,
            0.0,
            PI * 2.0,
        );
        let _ = self.ctx.arc(
            rx + face.x as f64 * 1.2,
            ry + face.y as f64 * 1.2,
            eye_r * 0.55,
            0.0,
            PI * 2.0,
        );
        self.ctx.fill();
        self.ctx.restore();

        // Overhead health bar for any damaged non-boss enemy (including Bot Bro chip damage).
        if monster.kind != MonsterKind::Boss && monster.health < monster.max_health {
            let bar_w: f64 = (monster.width.max(32.0)) as f64;
            let bar_x: f64 = cx - bar_w * 0.5;
            let bar_y: f64 = loc.y as f64 - 11.0;
            let ratio: f64 = monster.health_ratio() as f64;

            self.ctx.set_fill_style_str("rgba(10, 10, 16, 0.85)");
            self.ctx
                .fill_rect(bar_x - 1.0, bar_y - 1.0, bar_w + 2.0, 7.0);
            self.ctx.set_fill_style_str(&CRIMSON.to_css_rgba());
            self.ctx.fill_rect(bar_x, bar_y, bar_w * ratio, 5.0);
        }
    }

    fn draw_particles(&self) {
        for particle in self.game.particles.iter() {
            let alpha: f32 = particle.alpha();
            let radius: f64 = (particle.radius * (0.45 + 0.55 * alpha)) as f64;
            self.ctx
                .set_fill_style_str(&particle.color.with_alpha(alpha).to_css_rgba());
            self.ctx.begin_path();
            let _ = self.ctx.arc(
                particle.position.x as f64,
                particle.position.y as f64,
                radius,
                0.0,
                PI * 2.0,
            );
            self.ctx.fill();
        }
    }

    fn draw_floating_texts(&self) {
        self.ctx.save();
        self.ctx.set_text_align("center");
        self.ctx.set_text_baseline("middle");

        for floating in self.game.floating_texts.iter() {
            let alpha: f32 = floating.alpha();
            let font_size: u32 = (16.0 * floating.scale).round() as u32;
            self.ctx.set_font(&format!("900 {}px monospace", font_size));
            self.ctx
                .set_stroke_style_str(&format!("rgba(10, 12, 18, {:.3})", alpha));
            self.ctx.set_line_width(4.0);
            let _ = self.ctx.stroke_text(
                &floating.text,
                floating.position.x as f64,
                floating.position.y as f64,
            );
            self.ctx
                .set_fill_style_str(&floating.color.with_alpha(alpha).to_css_rgba());
            let _ = self.ctx.fill_text(
                &floating.text,
                floating.position.x as f64,
                floating.position.y as f64,
            );
        }

        self.ctx.restore();
    }

    fn draw_hud(&self, width: f64, height: f64) {
        self.ctx.save();

        // Top translucent arcade HUD bar.
        self.ctx.set_fill_style_str("rgba(12, 14, 22, 0.86)");
        self.ctx.fill_rect(0.0, 0.0, width, 56.0);
        self.ctx.set_fill_style_str("rgba(255, 255, 255, 0.08)");
        self.ctx.fill_rect(0.0, 55.0, width, 1.5);

        // Bro 1 (left).
        let p1: &Player = &self.game.players[0];
        self.ctx.set_text_align("left");
        self.ctx.set_text_baseline("top");
        self.ctx.set_font("bold 16px monospace");
        self.ctx.set_fill_style_str(&TURQUOISE.to_css_rgba());
        let p1_title: String = if p1.combo_multiplier() > 1 {
            format!("BRO 1  {}  x{}", p1.score, p1.combo_multiplier())
        } else {
            format!("BRO 1  {}", p1.score)
        };
        let _ = self.ctx.fill_text(&p1_title, 22.0, 8.0);
        self.draw_hp_pips(22.0, 32.0, p1.health, p1.max_health, TURQUOISE);

        // Center Wave & Team Score.
        self.ctx.set_text_align("center");
        self.ctx.set_font("bold 18px monospace");
        self.ctx.set_fill_style_str(&GOLD.to_css_rgba());
        let center_top: String = format!(
            "WAVE {}/{}  •  {}",
            self.game.wave,
            TOTAL_WAVES,
            self.game.wave_title().to_uppercase()
        );
        let _ = self.ctx.fill_text(&center_top, width * 0.5, 8.0);

        self.ctx.set_font("bold 14px monospace");
        self.ctx.set_fill_style_str("#d7dfee");
        let center_bottom: String = format!(
            "TEAM SCORE: {}    |    FOES LEFT: {}",
            self.game.team_score(),
            self.game.monsters_remaining()
        );
        let _ = self.ctx.fill_text(&center_bottom, width * 0.5, 32.0);

        // Bro 2 (right).
        let p2: &Player = &self.game.players[1];
        let p2_badge: &str = if self.game.p2_ai_enabled { "BOT" } else { "2P" };
        self.ctx.set_text_align("right");
        self.ctx.set_font("bold 16px monospace");
        self.ctx.set_fill_style_str(&ORANGE.to_css_rgba());
        let p2_title: String = if p2.combo_multiplier() > 1 {
            format!(
                "x{}  {}  [{}] BRO 2",
                p2.combo_multiplier(),
                p2.score,
                p2_badge
            )
        } else {
            format!("{}  [{}] BRO 2", p2.score, p2_badge)
        };
        let _ = self.ctx.fill_text(&p2_title, width - 22.0, 8.0);
        let p2_pips_x: f64 = width - 22.0 - (p2.max_health as f64 * 22.0 - 6.0);
        self.draw_hp_pips(p2_pips_x, 32.0, p2.health, p2.max_health, ORANGE);

        // Boss health bar across bottom when Dread Ogre(s) are active.
        if let Some((boss_hp, boss_max_hp, boss_count)) = self.game.boss_health_summary() {
            let bar_w: f64 = 520.0;
            let bar_h: f64 = 18.0;
            let bar_x: f64 = (width - bar_w) * 0.5;
            let bar_y: f64 = height - 42.0;
            let ratio: f64 = if boss_max_hp > 0.0 {
                (boss_hp / boss_max_hp).max(0.0).min(1.0) as f64
            } else {
                0.0
            };

            self.ctx.set_fill_style_str("rgba(10, 10, 16, 0.90)");
            self.ctx
                .fill_rect(bar_x - 4.0, bar_y - 4.0, bar_w + 8.0, bar_h + 8.0);
            self.ctx.set_fill_style_str(&CRIMSON.to_css_rgba());
            self.ctx.fill_rect(bar_x, bar_y, bar_w * ratio, bar_h);
            self.ctx.set_stroke_style_str(&GOLD.to_css_rgba());
            self.ctx.set_line_width(2.0);
            self.ctx
                .stroke_rect(bar_x - 4.0, bar_y - 4.0, bar_w + 8.0, bar_h + 8.0);

            self.ctx.set_text_align("center");
            self.ctx.set_font("bold 14px monospace");
            self.ctx.set_fill_style_str(&GOLD.to_css_rgba());
            let title_prefix: String = if boss_count > 1 {
                format!("TWIN DREAD OGRES (x{})", boss_count)
            } else {
                String::from("DREAD OGRE")
            };
            let label: String = format!(
                "{}  {}/{} HP",
                title_prefix,
                boss_hp.ceil() as i32,
                boss_max_hp.round() as i32
            );
            let _ = self.ctx.fill_text(&label, width * 0.5, bar_y - 22.0);
        }

        self.ctx.restore();
    }

    fn draw_hp_pips(&self, start_x: f64, y: f64, health: i32, max_health: i32, color: ColorRgba) {
        let filled_css: String = color.to_css_rgba();
        for idx in 0..max_health {
            let px: f64 = start_x + idx as f64 * 22.0;
            if idx < health {
                self.ctx.set_fill_style_str(&filled_css);
            } else {
                self.ctx.set_fill_style_str("rgba(70, 74, 92, 0.72)");
            }
            self.ctx.fill_rect(px, y, 16.0, 12.0);
            self.ctx.set_stroke_style_str("#0a0c12");
            self.ctx.set_line_width(1.5);
            self.ctx.stroke_rect(px, y, 16.0, 12.0);
        }
    }

    fn draw_overlay(&self, width: f64, height: f64) {
        let is_mobile: bool = self.game.mobile_mode;
        let (title, subtitle, detail, hint, accent, dim_alpha, box_h): (
            String,
            String,
            String,
            String,
            ColorRgba,
            f64,
            f64,
        ) = match self.game.phase {
            GamePhase::Playing => return,
            GamePhase::Title => {
                if is_mobile {
                    (
                        String::from("HAMMER BROS"),
                        String::from("1P + Bot Bro Dungeon Wave Survival"),
                        String::from(
                            "Drag left thumbstick to move   •   Tap SMASH to swing   •   Revive Bot Bro!",
                        ),
                        String::from("TAP START OR SMASH TO PLAY"),
                        GOLD,
                        0.66,
                        270.0,
                    )
                } else {
                    let mode_text: &str = if self.game.p2_ai_enabled {
                        "Mode: 1P + Bot Bro  (press B or touch Arrow keys for 2P Local)"
                    } else {
                        "Mode: 2P Local Co-op  (press B for 1P + Bot Bro)"
                    };
                    (
                        String::from("HAMMER BROS"),
                        String::from("2-Player Dungeon Wave Survival"),
                        String::from(
                            "Bro 1: WASD + Space/F   •   Bro 2: Arrows + Enter/RShift   •   Revive downed buddy!",
                        ),
                        format!("{}   •   PRESS SPACE OR ENTER TO START", mode_text),
                        GOLD,
                        0.66,
                        290.0,
                    )
                }
            }
            GamePhase::WaveBanner => (
                format!("WAVE {} OF {}", self.game.wave, TOTAL_WAVES),
                self.game.wave_title().to_uppercase(),
                String::from("Stand close to a downed bro to revive them"),
                String::from("SMASH EVERYTHING!"),
                GOLD,
                0.32,
                176.0,
            ),
            GamePhase::Paused => (
                String::from("PAUSED"),
                String::from("Take five, Hammer Bros"),
                if is_mobile {
                    String::from("1P + Bot Bro Mode Active")
                } else {
                    String::from("P / ESC: Resume   •   R: Restart   •   B: Toggle Bot Bro")
                },
                if is_mobile {
                    String::from("TAP RESUME OR RESTART ABOVE")
                } else {
                    String::from("PRESS P OR ESC TO CONTINUE")
                },
                TURQUOISE,
                0.62,
                220.0,
            ),
            GamePhase::Victory => (
                String::from("VICTORY!"),
                format!("Team Score: {}", self.game.team_score()),
                format!(
                    "Bro 1 (Turquoise): {}   •   {} (Orange): {}",
                    self.game.players[0].score,
                    if is_mobile { "Bot Bro" } else { "Bro 2" },
                    self.game.players[1].score
                ),
                if is_mobile {
                    String::from("TAP RESTART ABOVE TO PLAY AGAIN")
                } else {
                    String::from("PRESS R TO PLAY AGAIN")
                },
                GOLD,
                0.70,
                260.0,
            ),
            GamePhase::GameOver => (
                String::from("GAME OVER"),
                format!(
                    "Fell on Wave {}   •   Team Score: {}",
                    self.game.wave,
                    self.game.team_score()
                ),
                format!(
                    "Bro 1 (Turquoise): {}   •   {} (Orange): {}",
                    self.game.players[0].score,
                    if is_mobile { "Bot Bro" } else { "Bro 2" },
                    self.game.players[1].score
                ),
                if is_mobile {
                    String::from("TAP RESTART ABOVE TO RETRY")
                } else {
                    String::from("PRESS R TO RETRY")
                },
                CRIMSON,
                0.72,
                260.0,
            ),
        };

        let box_w: f64 = width - 220.0;
        let box_x: f64 = 110.0;
        let box_y: f64 = (height - box_h) * 0.5;

        self.ctx.save();
        self.ctx
            .set_fill_style_str(&format!("rgba(6, 8, 14, {:.3})", dim_alpha));
        self.ctx.fill_rect(0.0, 0.0, width, height);

        self.ctx.set_fill_style_str("rgba(16, 19, 28, 0.94)");
        self.ctx.fill_rect(box_x, box_y, box_w, box_h);
        self.ctx.set_stroke_style_str(&accent.to_css_rgba());
        self.ctx.set_line_width(3.5);
        self.ctx.stroke_rect(box_x, box_y, box_w, box_h);

        self.ctx.set_text_align("center");
        self.ctx.set_text_baseline("middle");

        self.ctx.set_font("900 52px monospace");
        self.ctx.set_fill_style_str(&accent.to_css_rgba());
        let _ = self.ctx.fill_text(&title, width * 0.5, box_y + 62.0);

        self.ctx.set_font("bold 22px monospace");
        self.ctx.set_fill_style_str("#f4f7ff");
        let _ = self.ctx.fill_text(&subtitle, width * 0.5, box_y + 118.0);

        self.ctx.set_font("15px monospace");
        self.ctx.set_fill_style_str("#b6c0d8");
        let _ = self
            .ctx
            .fill_text(&detail, width * 0.5, box_y + box_h - 86.0);

        let pulse: f64 = 0.65 + 0.35 * (self.game.elapsed_time as f64 * 4.5).sin().abs();
        self.ctx.set_font("bold 15px monospace");
        self.ctx
            .set_fill_style_str(&format!("rgba(255, 255, 255, {:.3})", pulse));
        let _ = self.ctx.fill_text(&hint, width * 0.5, box_y + box_h - 38.0);

        self.ctx.restore();
    }
}
