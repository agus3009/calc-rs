use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Clone, Copy, PartialEq)]
enum BtnKind {
    Digit,
    Action,
    Operator,
    Equals,
}

struct ButtonDef {
    label: &'static str,
    kind: BtnKind,
    col: usize,
    row: usize,
    col_span: usize,
}

struct CalcState {
    display: String,
    accumulator: Option<f64>,
    pending_op: Option<Op>,
    reset_on_next_digit: bool,
    expression_hint: String,
    pressed_idx: Option<usize>,
    press_anim: Vec<f32>,
}

impl CalcState {
    fn new(btn_count: usize) -> Self {
        Self {
            display: "0".to_string(),
            accumulator: None,
            pending_op: None,
            reset_on_next_digit: false,
            expression_hint: String::new(),
            pressed_idx: None,
            press_anim: vec![0.0; btn_count],
        }
    }

    fn current_val(&self) -> f64 {
        self.display.parse::<f64>().unwrap_or(0.0)
    }

    fn format_num(v: f64) -> String {
        if v.is_nan() || v.is_infinite() {
            return "Error".to_string();
        }
        let s = if (v - v.round()).abs() < 1e-10 && v.abs() < 1e12 {
            format!("{}", v.round() as i64)
        } else {
            let raw = format!("{:.8}", v);
            raw.trim_end_matches('0').trim_end_matches('.').to_string()
        };
        if s.len() > 12 {
            format!("{:.5e}", v)
        } else {
            s
        }
    }

    fn apply_op(a: f64, b: f64, op: Op) -> f64 {
        match op {
            Op::Add => a + b,
            Op::Sub => a - b,
            Op::Mul => a * b,
            Op::Div => {
                if b.abs() < f64::EPSILON {
                    f64::NAN
                } else {
                    a / b
                }
            }
        }
    }

    fn op_symbol(op: Op) -> &'static str {
        match op {
            Op::Add => "+",
            Op::Sub => "-",
            Op::Mul => "×",
            Op::Div => "÷",
        }
    }

    fn on_button(&mut self, label: &str) {
        if self.display == "Error" && label != "AC" {
            self.on_button("AC");
        }

        match label {
            "AC" => {
                self.display = "0".to_string();
                self.accumulator = None;
                self.pending_op = None;
                self.reset_on_next_digit = false;
                self.expression_hint.clear();
            }
            "⌫" => {
                if self.reset_on_next_digit {
                    self.display = "0".to_string();
                    self.reset_on_next_digit = false;
                } else if self.display.len() > 1 {
                    self.display.pop();
                    if self.display == "-" {
                        self.display = "0".to_string();
                    }
                } else {
                    self.display = "0".to_string();
                }
            }
            "±" => {
                let v = -self.current_val();
                self.display = Self::format_num(v);
            }
            "%" => {
                let v = self.current_val() / 100.0;
                self.display = Self::format_num(v);
                self.reset_on_next_digit = true;
            }
            "." => {
                if self.reset_on_next_digit {
                    self.display = "0.".to_string();
                    self.reset_on_next_digit = false;
                } else if !self.display.contains('.') {
                    self.display.push('.');
                }
            }
            "+" | "-" | "×" | "÷" => {
                let new_op = match label {
                    "+" => Op::Add,
                    "-" => Op::Sub,
                    "×" => Op::Mul,
                    _ => Op::Div,
                };
                let val = self.current_val();
                if let (Some(acc), Some(prev_op)) = (self.accumulator, self.pending_op) {
                    if !self.reset_on_next_digit {
                        let res = Self::apply_op(acc, val, prev_op);
                        self.display = Self::format_num(res);
                        self.accumulator = Some(res);
                    }
                } else {
                    self.accumulator = Some(val);
                }
                self.pending_op = Some(new_op);
                if let Some(acc) = self.accumulator {
                    self.expression_hint =
                        format!("{} {}", Self::format_num(acc), Self::op_symbol(new_op));
                }
                self.reset_on_next_digit = true;
            }
            "=" => {
                if let (Some(acc), Some(op)) = (self.accumulator, self.pending_op) {
                    let b = self.current_val();
                    let res = Self::apply_op(acc, b, op);
                    self.expression_hint = format!(
                        "{} {} {} =",
                        Self::format_num(acc),
                        Self::op_symbol(op),
                        Self::format_num(b)
                    );
                    self.display = Self::format_num(res);
                    self.accumulator = None;
                    self.pending_op = None;
                    self.reset_on_next_digit = true;
                }
            }
            digit => {
                if self.reset_on_next_digit || self.display == "0" {
                    self.display = digit.to_string();
                    self.reset_on_next_digit = false;
                } else if self.display.len() < 12 {
                    self.display.push_str(digit);
                }
            }
        }
    }
}

fn draw_rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let r = r.min(w * 0.5).min(h * 0.5);
    draw_rectangle(x + r, y, w - 2.0 * r, h, color);
    draw_rectangle(x, y + r, w, h - 2.0 * r, color);
    draw_circle(x + r, y + r, r, color);
    draw_circle(x + w - r, y + r, r, color);
    draw_circle(x + r, y + h - r, r, color);
    draw_circle(x + w - r, y + h - r, r, color);
}

fn draw_capsule_line(x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, color: Color) {
    draw_line(x1, y1, x2, y2, thickness, color);
    let r = thickness * 0.5;
    draw_circle(x1, y1, r, color);
    draw_circle(x2, y2, r, color);
}

fn draw_button_icon(label: &str, cx: f32, cy: f32, size: f32, color: Color, bg_color: Color) -> bool {
    let t = (size * 0.14).max(2.6);

    match label {
        "+" => {
            let r = size * 0.38;
            draw_capsule_line(cx - r, cy, cx + r, cy, t, color);
            draw_capsule_line(cx, cy - r, cx, cy + r, t, color);
            true
        }
        "-" => {
            let r = size * 0.36;
            draw_capsule_line(cx - r, cy, cx + r, cy, t, color);
            true
        }
        "×" => {
            let r = size * 0.29;
            draw_capsule_line(cx - r, cy - r, cx + r, cy + r, t, color);
            draw_capsule_line(cx - r, cy + r, cx + r, cy - r, t, color);
            true
        }
        "÷" => {
            let r = size * 0.38;
            let dot_off = size * 0.28;
            let dot_r = t * 0.62;
            draw_capsule_line(cx - r, cy, cx + r, cy, t, color);
            draw_circle(cx, cy - dot_off, dot_r, color);
            draw_circle(cx, cy + dot_off, dot_r, color);
            true
        }
        "=" => {
            let r = size * 0.36;
            let off = size * 0.15;
            draw_capsule_line(cx - r, cy - off, cx + r, cy - off, t, color);
            draw_capsule_line(cx - r, cy + off, cx + r, cy + off, t, color);
            true
        }
        "±" => {
            let arm = size * 0.26;
            let plus_cy = cy - size * 0.15;
            let minus_y = cy + size * 0.30;
            let t_sub = t * 0.88;
            draw_capsule_line(cx - arm, plus_cy, cx + arm, plus_cy, t_sub, color);
            draw_capsule_line(cx, plus_cy - arm, cx, plus_cy + arm, t_sub, color);
            draw_capsule_line(cx - arm, minus_y, cx + arm, minus_y, t_sub, color);
            true
        }
        "%" => {
            let s = size * 0.32;
            draw_capsule_line(cx - s, cy + s, cx + s, cy - s, t * 0.85, color);
            let outer_r = size * 0.175;
            let inner_r = size * 0.085;
            let off_x = size * 0.26;
            let off_y = size * 0.24;
            draw_circle(cx - off_x, cy - off_y, outer_r, color);
            draw_circle(cx - off_x, cy - off_y, inner_r, bg_color);
            draw_circle(cx + off_x, cy + off_y, outer_r, color);
            draw_circle(cx + off_x, cy + off_y, inner_r, bg_color);
            true
        }
        "⌫" => {
            let hw = size * 0.50;
            let hh = size * 0.35;
            let shoulder = cx - hw * 0.34;
            let right = cx + hw;
            let r = hh * 0.30;

            draw_triangle(
                vec2(cx - hw, cy),
                vec2(shoulder, cy - hh),
                vec2(shoulder, cy + hh),
                color,
            );
            draw_rectangle(shoulder - 0.5, cy - hh, (right - r) - (shoulder - 0.5), hh * 2.0, color);
            draw_rectangle(right - r, cy - hh + r, r, (hh - r) * 2.0, color);
            draw_circle(right - r, cy - hh + r, r, color);
            draw_circle(right - r, cy + hh - r, r, color);

            let x_cx = (shoulder + right) * 0.50;
            let xr = hh * 0.38;
            let xt = (t * 0.78).max(2.0);
            draw_capsule_line(x_cx - xr, cy - xr, x_cx + xr, cy + xr, xt, bg_color);
            draw_capsule_line(x_cx - xr, cy + xr, x_cx + xr, cy - xr, xt, bg_color);
            true
        }
        _ => false,
    }
}

#[macroquad::main("CalcExpressive")]
async fn main() {
    // Paleta Material 3 Expressive (Dark Tonal)
    let bg_surface = Color::from_rgba(18, 17, 24, 255);
    let display_container = Color::from_rgba(29, 27, 38, 255);
    let digit_bg = Color::from_rgba(39, 36, 52, 255);
    let action_bg = Color::from_rgba(74, 62, 108, 255); // Tertiary/Secondary container
    let operator_bg = Color::from_rgba(116, 86, 178, 255); // Primary tonal vibrante
    let equals_bg = Color::from_rgba(208, 188, 255, 255); // Primary Expressive pastel
    let text_on_dark = Color::from_rgba(238, 234, 250, 255);
    let text_muted = Color::from_rgba(176, 168, 200, 255);
    let text_on_primary = Color::from_rgba(33, 21, 61, 255);

    let buttons = vec![
        ButtonDef { label: "AC", kind: BtnKind::Action, col: 0, row: 0, col_span: 1 },
        ButtonDef { label: "±", kind: BtnKind::Action, col: 1, row: 0, col_span: 1 },
        ButtonDef { label: "%", kind: BtnKind::Action, col: 2, row: 0, col_span: 1 },
        ButtonDef { label: "÷", kind: BtnKind::Operator, col: 3, row: 0, col_span: 1 },

        ButtonDef { label: "7", kind: BtnKind::Digit, col: 0, row: 1, col_span: 1 },
        ButtonDef { label: "8", kind: BtnKind::Digit, col: 1, row: 1, col_span: 1 },
        ButtonDef { label: "9", kind: BtnKind::Digit, col: 2, row: 1, col_span: 1 },
        ButtonDef { label: "×", kind: BtnKind::Operator, col: 3, row: 1, col_span: 1 },

        ButtonDef { label: "4", kind: BtnKind::Digit, col: 0, row: 2, col_span: 1 },
        ButtonDef { label: "5", kind: BtnKind::Digit, col: 1, row: 2, col_span: 1 },
        ButtonDef { label: "6", kind: BtnKind::Digit, col: 2, row: 2, col_span: 1 },
        ButtonDef { label: "-", kind: BtnKind::Operator, col: 3, row: 2, col_span: 1 },

        ButtonDef { label: "1", kind: BtnKind::Digit, col: 0, row: 3, col_span: 1 },
        ButtonDef { label: "2", kind: BtnKind::Digit, col: 1, row: 3, col_span: 1 },
        ButtonDef { label: "3", kind: BtnKind::Digit, col: 2, row: 3, col_span: 1 },
        ButtonDef { label: "+", kind: BtnKind::Operator, col: 3, row: 3, col_span: 1 },

        ButtonDef { label: "0", kind: BtnKind::Digit, col: 0, row: 4, col_span: 1 },
        ButtonDef { label: ".", kind: BtnKind::Digit, col: 1, row: 4, col_span: 1 },
        ButtonDef { label: "⌫", kind: BtnKind::Action, col: 2, row: 4, col_span: 1 },
        ButtonDef { label: "=", kind: BtnKind::Equals, col: 3, row: 4, col_span: 1 },
    ];

    let mut state = CalcState::new(buttons.len());

    loop {
        clear_background(bg_surface);

        let w = screen_width();
        let h = screen_height();
        let pad = (w * 0.045).clamp(12.0, 28.0);
        let gap = (w * 0.03).clamp(8.0, 18.0);

        // Panel superior (pantalla de resultados)
        let top_safe = (h * 0.04).max(16.0);
        let display_h = (h * 0.30).max(160.0);
        let display_w = w - pad * 2.0;
        draw_rounded_rect(pad, top_safe, display_w, display_h, 36.0, display_container);

        // Expresión previa (hint)
        if !state.expression_hint.is_empty() {
            let hint_size = (w * 0.065).clamp(20.0, 36.0);
            let m = measure_text(&state.expression_hint, None, hint_size as u16, 1.0);
            draw_text(
                &state.expression_hint,
                pad + display_w - m.width - 24.0,
                top_safe + display_h * 0.40,
                hint_size,
                text_muted,
            );
        }

        // Número principal
        let base_font = (w * 0.16).clamp(42.0, 92.0);
        let scale = if state.display.len() > 8 {
            (8.0 / state.display.len() as f32).clamp(0.55, 1.0)
        } else {
            1.0
        };
        let num_size = base_font * scale;
        let m_num = measure_text(&state.display, None, num_size as u16, 1.0);
        draw_text(
            &state.display,
            pad + display_w - m_num.width - 24.0,
            top_safe + display_h * 0.78,
            num_size,
            text_on_dark,
        );

        // Cuadrícula de botones
        let grid_top = top_safe + display_h + gap * 1.4;
        let grid_h = h - grid_top - pad * 1.2;
        let rows = 5.0;
        let cols = 4.0;
        let cell_w = (display_w - gap * (cols - 1.0)) / cols;
        let cell_h = (grid_h - gap * (rows - 1.0)) / rows;

        // Entrada táctil o ratón
        let mut click_pos: Option<Vec2> = None;
        if is_mouse_button_pressed(MouseButton::Left) {
            click_pos = Some(vec2(mouse_position().0, mouse_position().1));
        }
        for touch in touches() {
            if touch.phase == TouchPhase::Started {
                click_pos = Some(touch.position);
            }
        }

        let dt = get_frame_time();

        for (i, b) in buttons.iter().enumerate() {
            let bx = pad + b.col as f32 * (cell_w + gap);
            let by = grid_top + b.row as f32 * (cell_h + gap);
            let bw = cell_w * b.col_span as f32 + gap * (b.col_span as f32 - 1.0);
            let bh = cell_h;

            if let Some(p) = click_pos {
                if p.x >= bx && p.x <= bx + bw && p.y >= by && p.y <= by + bh {
                    state.on_button(b.label);
                    state.press_anim[i] = 1.0;
                }
            }

            // Animación elástica simple al tocar
            state.press_anim[i] = (state.press_anim[i] - dt * 5.5).max(0.0);
            let anim = state.press_anim[i];
            let inset = anim * 5.0;

            let (mut color, text_color) = match b.kind {
                BtnKind::Digit => (digit_bg, text_on_dark),
                BtnKind::Action => (action_bg, text_on_dark),
                BtnKind::Operator => (operator_bg, text_on_dark),
                BtnKind::Equals => (equals_bg, text_on_primary),
            };

            if anim > 0.02 {
                color = Color::new(
                    (color.r + 0.10 * anim).min(1.0),
                    (color.g + 0.10 * anim).min(1.0),
                    (color.b + 0.10 * anim).min(1.0),
                    1.0,
                );
            }

            let rx = bx + inset;
            let ry = by + inset;
            let rw = bw - inset * 2.0;
            let rh = bh - inset * 2.0;

            // Esquinas muy redondeadas tipo Material 3 Expressive (píldora al presionar)
            let radius = (bw.min(bh) * 0.36) + anim * (bw.min(bh) * 0.14);

            // Sombra sutil de elevación (se aplana al presionar)
            let shadow_off = (1.0 - anim) * 3.5;
            if shadow_off > 0.2 {
                draw_rounded_rect(
                    rx,
                    ry + shadow_off,
                    rw,
                    rh,
                    radius,
                    Color::new(0.0, 0.0, 0.0, 0.28),
                );
            }

            // Borde luminoso sutil + cuerpo del botón
            let border_color = match b.kind {
                BtnKind::Equals => Color::new(1.0, 1.0, 1.0, 0.35),
                _ => Color::new(1.0, 1.0, 1.0, 0.08 + anim * 0.08),
            };
            draw_rounded_rect(rx, ry, rw, rh, radius, border_color);
            draw_rounded_rect(
                rx + 1.2,
                ry + 1.2,
                rw - 2.4,
                rh - 2.4,
                (radius - 1.2).max(2.0),
                color,
            );

            // Icono vectorial o texto centrado con leve escala al presionar
            let press_scale = 1.0 - anim * 0.08;
            let cx = bx + bw * 0.5;
            let cy = by + bh * 0.5;
            let icon_size = (bw.min(bh) * 0.42).clamp(24.0, 48.0) * press_scale;

            if !draw_button_icon(b.label, cx, cy, icon_size, text_color, color) {
                let label_size = (bw.min(bh) * 0.38).clamp(24.0, 46.0) * press_scale;
                let tm = measure_text(b.label, None, label_size as u16, 1.0);
                draw_text(
                    b.label,
                    cx - tm.width * 0.5,
                    cy + tm.height * 0.33,
                    label_size,
                    text_color,
                );
            }
        }

        next_frame().await;
    }
}
