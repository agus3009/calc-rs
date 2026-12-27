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
    is_usd: bool,
    exchange_rate: f64,
    rate_date: String,
    switch_anim: f32,
    copied_msg: Option<&'static str>,
    copied_timer: f32,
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
            is_usd: true,       // true = "$", false = "Bs"
            exchange_rate: 0.0, // Sin conexión / sin caché -> ambos lados muestran 0.00
            rate_date: String::new(),
            switch_anim: 1.0,   // 0.0 = Bs, 1.0 = $
            copied_msg: None,
            copied_timer: 0.0,
        }
    }

    fn current_val(&self) -> f64 {
        self.display.parse::<f64>().unwrap_or(0.0)
    }

    fn currency_pair(&self) -> (f64, f64) {
        if self.exchange_rate <= 0.0 {
            return (0.0, 0.0);
        }
        let val = self.current_val();
        if self.is_usd {
            (val * self.exchange_rate, val)
        } else {
            (val, val / self.exchange_rate)
        }
    }

    fn copy_result(&mut self, text: &str, msg: &'static str) {
        macroquad::miniquad::window::clipboard_set(text);
        self.copied_msg = Some(msg);
        self.copied_timer = 1.2;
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

fn rate_cache_path() -> std::path::PathBuf {
    #[cfg(target_os = "android")]
    {
        std::path::PathBuf::from("/data/data/com.agustin.calcexpressive/files/rate.txt")
    }
    #[cfg(not(target_os = "android"))]
    {
        std::path::PathBuf::from("rate.txt")
    }
}

fn format_iso_date(iso: &str) -> String {
    let date_part = iso.split('T').next().unwrap_or(iso);
    let mut parts = date_part.split('-');
    if let (Some(y), Some(m), Some(d)) = (parts.next(), parts.next(), parts.next()) {
        if y.len() == 4 && m.len() == 2 && d.len() == 2 {
            return format!("{}/{}/{}", d, m, y);
        }
    }
    String::new()
}

fn load_saved_rate() -> (f64, String) {
    let Ok(content) = std::fs::read_to_string(rate_cache_path()) else {
        return (0.0, String::new());
    };
    let mut lines = content.lines();
    let rate = lines
        .next()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|&r| r > 0.0)
        .unwrap_or(0.0);
    let date = lines.next().unwrap_or("").trim().to_string();
    (rate, date)
}

fn save_rate(rate: f64, date: &str) {
    let path = rate_cache_path();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let _ = std::fs::write(path, format!("{}\n{}", rate, date));
}

fn measure_ui_text(text: &str, size: f32, font: &Font) -> TextDimensions {
    measure_text(text, Some(font), size.round().max(1.0) as u16, 1.0)
}

fn draw_ui_text(text: &str, x: f32, y: f32, size: f32, color: Color, font: &Font) {
    draw_text_ex(
        text,
        x,
        y,
        TextParams {
            font: Some(font),
            font_size: size.round().max(1.0) as u16,
            color,
            ..Default::default()
        },
    );
}

fn baseline_for_center(cy: f32, dim: &TextDimensions) -> f32 {
    cy + dim.offset_y - dim.height * 0.5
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
    // Fuente redondeada embebida (coloca Nunito-Bold.ttf, Fredoka-SemiBold.ttf o Rubik-SemiBold.ttf en assets/font.ttf)
    let mut font = load_ttf_font_from_bytes(include_bytes!("../assets/font.ttf"))
        .expect("No se pudo cargar assets/font.ttf");
    font.set_filter(FilterMode::Linear);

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
    let (saved_rate, saved_date) = load_saved_rate();
    state.exchange_rate = saved_rate;
    state.rate_date = saved_date;

    // Consulta en segundo plano sin bloquear el render loop
    let (tx, rx) = std::sync::mpsc::channel::<(f64, String)>();
    std::thread::spawn(move || {
        if let Ok(resp) = ureq::get("https://ve.dolarapi.com/v1/dolares/oficial").call() {
            if let Ok(json) = resp.into_json::<ureq::serde_json::Value>() {
                if let Some(rate) = json["promedio"].as_f64() {
                    let date = json["fechaActualizacion"]
                        .as_str()
                        .map(format_iso_date)
                        .unwrap_or_default();
                    let _ = tx.send((rate, date));
                }
            }
        }
    });

    loop {
        clear_background(bg_surface);

        let w = screen_width();
        let h = screen_height();
        let pad = (w * 0.045).clamp(12.0, 28.0);
        let gap = (w * 0.03).clamp(8.0, 18.0);
        let content_w = w - pad * 2.0;
        let dt = get_frame_time();

        // Actualizar y guardar la tasa y fecha cuando lleguen del hilo de red
        if let Ok((rate, date)) = rx.try_recv() {
            if rate > 0.0 {
                state.exchange_rate = rate;
                state.rate_date = date;
                save_rate(state.exchange_rate, &state.rate_date);
            }
        }

        // Temporizador del aviso de copiado
        if state.copied_timer > 0.0 {
            state.copied_timer = (state.copied_timer - dt).max(0.0);
            if state.copied_timer <= 0.0 {
                state.copied_msg = None;
            }
        }

        // Entrada táctil o ratón (capturada una sola vez para barra, pantalla y teclado)
        let mut click_pos: Option<Vec2> = None;
        if is_mouse_button_pressed(MouseButton::Left) {
            click_pos = Some(vec2(mouse_position().0, mouse_position().1));
        }
        for touch in touches() {
            if touch.phase == TouchPhase::Started {
                click_pos = Some(touch.position);
            }
        }

        // 1. Recuadro superior con switch Bs / $ centrado y equivalentes a los lados
        let top_safe = (h * 0.04).max(16.0);
        let bar_h = (h * 0.145).clamp(96.0, 180.0);
        let bar_r = (bar_h * 0.30).clamp(24.0, 36.0);

        draw_rounded_rect(pad, top_safe, content_w, bar_h, bar_r, Color::new(1.0, 1.0, 1.0, 0.06));
        draw_rounded_rect(
            pad + 1.0,
            top_safe + 1.0,
            content_w - 2.0,
            bar_h - 2.0,
            (bar_r - 1.0).max(2.0),
            display_container,
        );

        let sw_w = (content_w * 0.32).clamp(108.0, 160.0);
        let sw_h = (bar_h * 0.42).clamp(44.0, 62.0);
        let sw_x = pad + (content_w - sw_w) * 0.5;
        let sw_y = top_safe + (bar_h - sw_h) * 0.5;
        let sw_pad = 3.0;

        // Montos equivalentes calculados antes para poder copiarlos al tocar
        let (bs_val, usd_val) = state.currency_pair();
        let bs_txt = format!("{:.2}", bs_val);
        let usd_txt = format!("{:.2}", usd_val);

        // Interacción en el recuadro superior: switch, lado Bs o lado $
        if let Some(p) = click_pos {
            if p.x >= sw_x && p.x <= sw_x + sw_w && p.y >= sw_y && p.y <= sw_y + sw_h {
                state.is_usd = !state.is_usd;
            } else if p.y >= top_safe && p.y <= top_safe + bar_h {
                if p.x >= pad && p.x < sw_x {
                    state.copy_result(&bs_txt, "Bs copiado");
                } else if p.x > sw_x + sw_w && p.x <= pad + content_w {
                    state.copy_result(&usd_txt, "$ copiado");
                }
            }
        }

        // Fecha de la tasa centrada arriba del switch
        if !state.rate_date.is_empty() {
            let date_font = (bar_h * 0.145).clamp(13.0, 20.0);
            let date_dim = measure_ui_text(&state.rate_date, date_font, &font);
            draw_ui_text(
                &state.rate_date,
                sw_x + (sw_w - date_dim.width) * 0.5,
                sw_y - (bar_h * 0.08).clamp(8.0, 14.0),
                date_font,
                text_muted,
                &font,
            );
        }

        // Animación deslizante suave del switch
        let target_anim = if state.is_usd { 1.0 } else { 0.0 };
        state.switch_anim += (target_anim - state.switch_anim) * (dt * 14.0).min(1.0);

        // Borde y fondo del track del switch
        draw_rounded_rect(sw_x, sw_y, sw_w, sw_h, sw_h * 0.5, Color::new(1.0, 1.0, 1.0, 0.14));
        draw_rounded_rect(
            sw_x + 1.0,
            sw_y + 1.0,
            sw_w - 2.0,
            sw_h - 2.0,
            (sw_h * 0.5 - 1.0).max(2.0),
            digit_bg,
        );

        // Píldora activa deslizante
        let pill_w = sw_w * 0.5 - sw_pad;
        let pill_h = sw_h - sw_pad * 2.0;
        let pill_x = sw_x + sw_pad + state.switch_anim * (sw_w * 0.5 - sw_pad);
        draw_rounded_rect(pill_x, sw_y + sw_pad, pill_w, pill_h, pill_h * 0.5, equals_bg);

        // Etiquetas "Bs" y "$" centradas con métricas reales TTF
        let sw_font = (sw_h * 0.52).clamp(18.0, 28.0);
        let sw_cy = sw_y + sw_h * 0.5;
        let bs_lbl_dim = measure_ui_text("Bs", sw_font, &font);
        let usd_lbl_dim = measure_ui_text("$", sw_font, &font);

        draw_ui_text(
            "Bs",
            sw_x + sw_w * 0.25 - bs_lbl_dim.width * 0.5,
            baseline_for_center(sw_cy, &bs_lbl_dim),
            sw_font,
            if state.is_usd { text_muted } else { text_on_primary },
            &font,
        );
        draw_ui_text(
            "$",
            sw_x + sw_w * 0.75 - usd_lbl_dim.width * 0.5,
            baseline_for_center(sw_cy, &usd_lbl_dim),
            sw_font,
            if state.is_usd { text_on_primary } else { text_muted },
            &font,
        );

        // Montos equivalentes a los lados
        let side_pad = (content_w * 0.045).clamp(12.0, 22.0);
        let max_side_w = (sw_x - pad - side_pad * 1.6).max(40.0);

        let base_side_font = (bar_h * 0.25).clamp(18.0, 32.0);
        let bs_base_dim = measure_ui_text(&bs_txt, base_side_font, &font);
        let usd_base_dim = measure_ui_text(&usd_txt, base_side_font, &font);
        let widest = bs_base_dim.width.max(usd_base_dim.width);
        let side_scale = if widest > max_side_w {
            (max_side_w / widest).clamp(0.55, 1.0)
        } else {
            1.0
        };
        let side_font = base_side_font * side_scale;
        let bs_num_dim = measure_ui_text(&bs_txt, side_font, &font);
        let usd_num_dim = measure_ui_text(&usd_txt, side_font, &font);
        let bar_cy = top_safe + bar_h * 0.5;

        draw_ui_text(
            &bs_txt,
            pad + side_pad,
            baseline_for_center(bar_cy, &bs_num_dim),
            side_font,
            if state.is_usd { text_muted } else { text_on_dark },
            &font,
        );
        draw_ui_text(
            &usd_txt,
            pad + content_w - side_pad - usd_num_dim.width,
            baseline_for_center(bar_cy, &usd_num_dim),
            side_font,
            if state.is_usd { text_on_dark } else { text_muted },
            &font,
        );

        // 2. Panel de resultados (pantalla principal)
        let display_y = top_safe + bar_h + gap * 1.1;
        let display_h = (h * 0.15).max(124.0);
        draw_rounded_rect(pad, display_y, content_w, display_h, 36.0, display_container);

        // Toque en el panel principal para copiar el resultado
        if let Some(p) = click_pos {
            if p.x >= pad && p.x <= pad + content_w && p.y >= display_y && p.y <= display_y + display_h {
                let to_copy = state.display.clone();
                state.copy_result(&to_copy, "Copiado");
            }
        }

        // Aviso temporal "Copiado" arriba a la izquierda del panel
        if let Some(msg) = state.copied_msg {
            let alpha = (state.copied_timer / 0.4).clamp(0.0, 1.0);
            let toast_color = Color::new(equals_bg.r, equals_bg.g, equals_bg.b, alpha);
            let toast_size = (w * 0.048).clamp(16.0, 24.0);
            draw_ui_text(msg, pad + 24.0, display_y + display_h * 0.36, toast_size, toast_color, &font);
        }

        // Expresión previa (hint)
        if !state.expression_hint.is_empty() {
            let hint_size = (w * 0.065).clamp(20.0, 36.0);
            let m = measure_ui_text(&state.expression_hint, hint_size, &font);
            draw_ui_text(
                &state.expression_hint,
                pad + content_w - m.width - 24.0,
                display_y + display_h * 0.36,
                hint_size,
                text_muted,
                &font,
            );
        }

        // Número principal
        let base_font = (w * 0.165).clamp(44.0, 96.0);
        let scale = if state.display.len() > 8 {
            (8.0 / state.display.len() as f32).clamp(0.55, 1.0)
        } else {
            1.0
        };
        let num_size = base_font * scale;
        let m_num = measure_ui_text(&state.display, num_size, &font);
        draw_ui_text(
            &state.display,
            pad + content_w - m_num.width - 24.0,
            display_y + display_h * 0.78,
            num_size,
            text_on_dark,
            &font,
        );

        // 3. Cuadrícula de botones
        let grid_top = display_y + display_h + gap * 1.4;
        let grid_h = h - grid_top - pad * 1.2;
        let rows = 5.0;
        let cols = 4.0;
        let cell_w = (content_w - gap * (cols - 1.0)) / cols;
        let cell_h = (grid_h - gap * (rows - 1.0)) / rows;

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

            // Icono vectorial o texto centrado con métricas reales TTF
            let press_scale = 1.0 - anim * 0.08;
            let cx = bx + bw * 0.5;
            let cy = by + bh * 0.5;
            let icon_size = (bw.min(bh) * 0.42).clamp(24.0, 48.0) * press_scale;

            if !draw_button_icon(b.label, cx, cy, icon_size, text_color, color) {
                let ratio = if b.label == "AC" { 0.33 } else { 0.40 };
                let label_size = (bw.min(bh) * ratio).clamp(22.0, 48.0) * press_scale;
                let tm = measure_ui_text(b.label, label_size, &font);
                draw_ui_text(
                    b.label,
                    cx - tm.width * 0.5,
                    baseline_for_center(cy, &tm),
                    label_size,
                    text_color,
                    &font,
                );
            }
        }

        next_frame().await;
    }
}
