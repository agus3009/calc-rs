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

#[derive(Clone, Copy, PartialEq)]
enum Theme {
    Lavanda,
    Oceano,
    Esmeralda,
}

impl Theme {
    fn next(self) -> Self {
        match self {
            Theme::Lavanda => Theme::Oceano,
            Theme::Oceano => Theme::Esmeralda,
            Theme::Esmeralda => Theme::Lavanda,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Theme::Lavanda => "Tema: Lavanda",
            Theme::Oceano => "Tema: Océano",
            Theme::Esmeralda => "Tema: Esmeralda",
        }
    }

    fn to_key(self) -> &'static str {
        match self {
            Theme::Lavanda => "lavanda",
            Theme::Oceano => "oceano",
            Theme::Esmeralda => "esmeralda",
        }
    }

    fn from_key(s: &str) -> Self {
        match s.trim() {
            "oceano" => Theme::Oceano,
            "esmeralda" => Theme::Esmeralda,
            _ => Theme::Lavanda,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum RateSource {
    Oficial,
    Euro,
    Paralelo,
    Custom,
}

impl RateSource {
    const ALL: [RateSource; 4] = [
        RateSource::Oficial,
        RateSource::Euro,
        RateSource::Paralelo,
        RateSource::Custom,
    ];

    fn name(self) -> &'static str {
        match self {
            RateSource::Oficial => "BCV Oficial",
            RateSource::Euro => "Euro",
            RateSource::Paralelo => "Paralelo (USDT)",
            RateSource::Custom => "Personalizada",
        }
    }

    fn short_label(self) -> &'static str {
        match self {
            RateSource::Oficial => "BCV",
            RateSource::Euro => "EUR",
            RateSource::Paralelo => "PAR",
            RateSource::Custom => "PERS",
        }
    }

    fn url(self) -> Option<&'static str> {
        match self {
            RateSource::Oficial | RateSource::Euro => {
                Some("https://rates.dolarvzla.com/bcv/current.json")
            }
            RateSource::Paralelo => Some("https://ve.dolarapi.com/v1/dolares/paralelo"),
            RateSource::Custom => None,
        }
    }

    fn to_key(self) -> &'static str {
        match self {
            RateSource::Oficial => "oficial",
            RateSource::Euro => "euro",
            RateSource::Paralelo => "paralelo",
            RateSource::Custom => "custom",
        }
    }

    fn from_key(s: &str) -> Self {
        match s.trim() {
            "euro" => RateSource::Euro,
            "paralelo" => RateSource::Paralelo,
            "custom" => RateSource::Custom,
            _ => RateSource::Oficial,
        }
    }

    fn cache_file(self) -> &'static str {
        match self {
            RateSource::Oficial => "rate_oficial.txt",
            RateSource::Euro => "rate_euro.txt",
            RateSource::Paralelo => "rate_paralelo.txt",
            RateSource::Custom => "rate_custom.txt",
        }
    }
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
    percent_applied: bool,
    expression_hint: String,
    press_anim: Vec<f32>,
    is_usd: bool,
    exchange_rate: f64,
    rate_date: String,
    rate_source: RateSource,
    switch_anim: f32,
    copied_msg: Option<&'static str>,
    copied_timer: f32,
    menu_open: bool,
    history_open: bool,
    rate_open: bool,
    custom_rate_open: bool,
    history: Vec<(String, String)>,
    theme: Theme,
}

impl CalcState {
    fn new(btn_count: usize) -> Self {
        Self {
            display: "0".to_string(),
            accumulator: None,
            pending_op: None,
            reset_on_next_digit: false,
            percent_applied: false,
            expression_hint: String::new(),
            press_anim: vec![0.0; btn_count],
            is_usd: true,       // true = "$", false = "Bs"
            exchange_rate: 0.0, // Sin conexión / sin caché -> ambos lados muestran 0.00
            rate_date: String::new(),
            rate_source: RateSource::Oficial,
            switch_anim: 1.0,   // 0.0 = Bs, 1.0 = $
            copied_msg: None,
            copied_timer: 0.0,
            menu_open: false,
            history_open: false,
            rate_open: false,
            custom_rate_open: false,
            history: Vec::new(),
            theme: Theme::Lavanda,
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

    fn paste_from_clipboard(&mut self) {
        let Some(raw) = macroquad::miniquad::window::clipboard_get() else {
            self.copied_msg = Some("Portapapeles vacío");
            self.copied_timer = 1.2;
            return;
        };

        if let Some(val) = parse_clipboard_num(&raw) {
            self.display = Self::format_num(val);
            self.reset_on_next_digit = false;
            self.percent_applied = false;
            self.copied_msg = Some("Pegado");
        } else {
            self.copied_msg = Some("Sin número válido");
        }
        self.copied_timer = 1.2;
    }

    fn apply_custom_rate(&mut self, val: f64) {
        if val > 0.0 && val.is_finite() {
            self.rate_source = RateSource::Custom;
            self.exchange_rate = val;
            self.rate_date.clear();
            save_rate_source(RateSource::Custom);
            save_rate(RateSource::Custom, val, "");
            self.custom_rate_open = false;
            self.copied_msg = Some("Tasa guardada");
            self.copied_timer = 1.4;
        } else {
            self.copied_msg = Some("Tasa inválida");
            self.copied_timer = 1.4;
        }
    }

    fn rate_header_text(&self) -> String {
        let short = self.rate_source.short_label();
        match self.rate_source {
            RateSource::Custom => {
                if self.exchange_rate > 0.0 {
                    format!("{} {}", short, format_es(&Self::format_num(self.exchange_rate)))
                } else {
                    short.to_string()
                }
            }
            RateSource::Oficial | RateSource::Euro | RateSource::Paralelo => {
                if self.rate_date.is_empty() {
                    short.to_string()
                } else {
                    format!("{} {}", short, self.rate_date)
                }
            }
        }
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
                if b == 0.0 {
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
                self.percent_applied = false;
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
                self.percent_applied = false;
            }
            "±" => {
                let v = -self.current_val();
                self.display = Self::format_num(v);
            }
            "%" => {
                let val = self.current_val();
                let v = match (self.accumulator, self.pending_op) {
                    (Some(acc), Some(Op::Add | Op::Sub)) => acc * (val / 100.0),
                    _ => val / 100.0,
                };
                self.display = Self::format_num(v);
                self.reset_on_next_digit = true;
                self.percent_applied = true;
            }
            "." => {
                if self.reset_on_next_digit {
                    self.display = "0.".to_string();
                    self.reset_on_next_digit = false;
                } else if !self.display.contains('.') {
                    self.display.push('.');
                }
                self.percent_applied = false;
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
                    if !self.reset_on_next_digit || self.percent_applied {
                        let res = Self::apply_op(acc, val, prev_op);
                        self.display = Self::format_num(res);
                        self.accumulator = Some(res);
                    }
                } else {
                    self.accumulator = Some(val);
                }
                self.pending_op = Some(new_op);
                if let Some(acc) = self.accumulator {
                    self.expression_hint = format!(
                        "{} {}",
                        format_es(&Self::format_num(acc)),
                        Self::op_symbol(new_op)
                    );
                }
                self.reset_on_next_digit = true;
                self.percent_applied = false;
            }
            "=" => {
                if let (Some(acc), Some(op)) = (self.accumulator, self.pending_op) {
                    let b = self.current_val();
                    let res = Self::apply_op(acc, b, op);
                    self.expression_hint = format!(
                        "{} {} {} =",
                        format_es(&Self::format_num(acc)),
                        Self::op_symbol(op),
                        format_es(&Self::format_num(b))
                    );
                    let res_str = Self::format_num(res);
                    if res_str != "Error" {
                        self.history
                            .insert(0, (self.expression_hint.clone(), res_str.clone()));
                        if self.history.len() > 20 {
                            self.history.pop();
                        }
                        save_history(&self.history);
                    }
                    self.display = res_str;
                    self.accumulator = None;
                    self.pending_op = None;
                    self.reset_on_next_digit = true;
                    self.percent_applied = false;
                }
            }
            digit => {
                if self.reset_on_next_digit || self.display == "0" {
                    self.display = digit.to_string();
                    self.reset_on_next_digit = false;
                } else if self.display.len() < 12 {
                    self.display.push_str(digit);
                }
                self.percent_applied = false;
            }
        }
    }
}

fn parse_clipboard_num(raw: &str) -> Option<f64> {
    let mut token = String::new();
    let mut started = false;
    let mut is_neg = false;

    for ch in raw.chars() {
        if ch.is_ascii_digit() {
            started = true;
            token.push(ch);
        } else if ch == '-' && !started {
            is_neg = true;
        } else if (ch == '.' || ch == ',') && started {
            token.push(ch);
        } else if started {
            break;
        } else {
            is_neg = false;
        }
    }

    let token = token.trim_end_matches(|c| c == '.' || c == ',');
    if token.is_empty() {
        return None;
    }

    let normalized = match (token.rfind('.'), token.rfind(',')) {
        (Some(last_dot), Some(last_comma)) => {
            if last_comma > last_dot {
                token.replace('.', "").replace(',', ".")
            } else {
                token.replace(',', "")
            }
        }
        (None, Some(_)) => {
            if token.matches(',').count() > 1 {
                token.replace(',', "")
            } else {
                token.replace(',', ".")
            }
        }
        (Some(_), None) => {
            if token.matches('.').count() > 1 {
                token.replace('.', "")
            } else {
                token.to_string()
            }
        }
        (None, None) => token.to_string(),
    };

    let val = normalized.parse::<f64>().ok()?;
    if !val.is_finite() {
        return None;
    }
    Some(if is_neg { -val } else { val })
}

fn cache_path(filename: &str) -> std::path::PathBuf {
    #[cfg(target_os = "android")]
    {
        std::path::PathBuf::from(format!(
            "/data/data/com.agustin.calcexpressive/files/{}",
            filename
        ))
    }
    #[cfg(not(target_os = "android"))]
    {
        std::path::PathBuf::from(filename)
    }
}

fn write_cache(filename: &str, body: &str) {
    let path = cache_path(filename);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let _ = std::fs::write(path, body);
}

fn load_saved_rate(src: RateSource) -> (f64, String) {
    let Ok(content) = std::fs::read_to_string(cache_path(src.cache_file())) else {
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

fn save_rate(src: RateSource, rate: f64, date: &str) {
    write_cache(src.cache_file(), &format!("{}\n{}", rate, date));
}

fn load_saved_rate_source() -> RateSource {
    std::fs::read_to_string(cache_path("rate_source.txt"))
        .map(|s| RateSource::from_key(&s))
        .unwrap_or(RateSource::Oficial)
}

fn save_rate_source(src: RateSource) {
    write_cache("rate_source.txt", src.to_key());
}

fn load_saved_theme() -> Theme {
    std::fs::read_to_string(cache_path("theme.txt"))
        .map(|s| Theme::from_key(&s))
        .unwrap_or(Theme::Lavanda)
}

fn save_theme(theme: Theme) {
    write_cache("theme.txt", theme.to_key());
}

fn load_saved_history() -> Vec<(String, String)> {
    let Ok(content) = std::fs::read_to_string(cache_path("history.txt")) else {
        return Vec::new();
    };
    content
        .lines()
        .filter_map(|line| {
            let (expr, res) = line.split_once('\t')?;
            Some((expr.to_string(), res.to_string()))
        })
        .take(20)
        .collect()
}

fn save_history(history: &[(String, String)]) {
    let body = history
        .iter()
        .take(20)
        .map(|(expr, res)| format!("{}\t{}", expr, res))
        .collect::<Vec<_>>()
        .join("\n");
    write_cache("history.txt", &body);
}

fn format_iso_date(iso: &str) -> String {
    let date_part = iso.split('T').next().unwrap_or(iso);
    let mut parts = date_part.split('-');
    if let (Some(y), Some(m), Some(d)) = (parts.next(), parts.next(), parts.next()) {
        if y.len() == 4 && m.len() == 2 && d.len() == 2 {
            let yy = y.get(2..).unwrap_or(y);
            return format!("{}/{}/{}", d, m, yy);
        }
    }
    String::new()
}

fn format_es(raw: &str) -> String {
    if raw == "Error" || raw.contains('e') || raw.contains('E') {
        return raw.replace('.', ",");
    }

    let (sign, rest) = if let Some(stripped) = raw.strip_prefix('-') {
        ("-", stripped)
    } else {
        ("", raw)
    };

    let (int_part, dec_part) = match rest.split_once('.') {
        Some((i, d)) => (i, Some(d)),
        None => (rest, None),
    };

    let mut int_fmt = String::with_capacity(int_part.len() + int_part.len() / 3);
    for (idx, ch) in int_part.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            int_fmt.push('.');
        }
        int_fmt.push(ch);
    }
    let int_fmt: String = int_fmt.chars().rev().collect();

    match dec_part {
        Some(d) => format!("{}{},{}", sign, int_fmt, d),
        None => format!("{}{}", sign, int_fmt),
    }
}

fn fetch_rate_async(
    tx: std::sync::mpsc::Sender<Result<(RateSource, f64, String), ()>>,
    source: RateSource,
) {
    let Some(url) = source.url() else {
        return;
    };
    std::thread::spawn(move || {
        let agent = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(8))
            .build();
        let res = agent
            .get(url)
            .call()
            .ok()
            .and_then(|resp| resp.into_json::<ureq::serde_json::Value>().ok())
            .and_then(|json| match source {
                RateSource::Oficial => {
                    let rate = json["current"]["usd"].as_f64().filter(|&r| r > 0.0)?;
                    let date = json["current"]["date"]
                        .as_str()
                        .map(format_iso_date)
                        .unwrap_or_default();
                    Some((source, rate, date))
                }
                RateSource::Euro => {
                    let rate = json["current"]["eur"].as_f64().filter(|&r| r > 0.0)?;
                    let date = json["current"]["date"]
                        .as_str()
                        .map(format_iso_date)
                        .unwrap_or_default();
                    Some((source, rate, date))
                }
                RateSource::Paralelo => {
                    let rate = json["promedio"].as_f64().filter(|&r| r > 0.0)?;
                    let date = json["fechaActualizacion"]
                        .as_str()
                        .map(format_iso_date)
                        .unwrap_or_default();
                    Some((source, rate, date))
                }
                RateSource::Custom => None,
            });
        let _ = tx.send(res.ok_or(()));
    });
}

fn draw_styled_text(text: &str, x: f32, y: f32, size: f32, color: Color, font: Option<&Font>) {
    draw_text_ex(
        text,
        x,
        y,
        TextParams {
            font,
            font_size: size as u16,
            color,
            ..Default::default()
        },
    );
}

// Tabla precalculada de (cos, sin) para un cuarto de círculo (11 puntos, 0°..=90°)
const QUARTER: [(f32, f32); 11] = [
    (1.000000, 0.000000),
    (0.987688, 0.156434),
    (0.951057, 0.309017),
    (0.891007, 0.453990),
    (0.809017, 0.587785),
    (0.707107, 0.707107),
    (0.587785, 0.809017),
    (0.453990, 0.891007),
    (0.309017, 0.951057),
    (0.156434, 0.987688),
    (0.000000, 1.000000),
];

fn draw_rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    if w <= 0.0 || h <= 0.0 || color.a <= 0.0 {
        return;
    }
    let r = r.max(0.0).min(w * 0.5).min(h * 0.5);
    if r <= 0.5 {
        draw_rectangle(x, y, w, h, color);
        return;
    }

    let mut pts = [Vec2::ZERO; 44];
    let tr = (x + w - r, y + r);
    let br = (x + w - r, y + h - r);
    let bl = (x + r, y + h - r);
    let tl = (x + r, y + r);

    for (s, &(c, sn)) in QUARTER.iter().enumerate() {
        pts[s] = vec2(tr.0 + sn * r, tr.1 - c * r);
        pts[11 + s] = vec2(br.0 + c * r, br.1 + sn * r);
        pts[22 + s] = vec2(bl.0 - sn * r, bl.1 + c * r);
        pts[33 + s] = vec2(tl.0 - c * r, tl.1 - sn * r);
    }

    let center = vec2(x + w * 0.5, y + h * 0.5);
    for i in 0..44 {
        draw_triangle(center, pts[i], pts[(i + 1) % 44], color);
    }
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

#[macroquad::main("Calc$")]
async fn main() {
    let custom_font = load_ttf_font_from_bytes(include_bytes!("../assets/font.ttf")).ok();

    let text_on_dark = Color::from_rgba(238, 234, 250, 255);
    let text_muted = Color::from_rgba(176, 168, 200, 255);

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
    state.rate_source = load_saved_rate_source();
    let (saved_rate, saved_date) = load_saved_rate(state.rate_source);
    state.exchange_rate = saved_rate;
    state.rate_date = saved_date;
    state.theme = load_saved_theme();
    state.history = load_saved_history();

    let mut display_press_active = false;
    let mut display_press_time: f32 = 0.0;
    let mut display_long_fired = false;

    // Consulta en segundo plano sin bloquear el render loop (solo si no es personalizada)
    let (tx, rx) = std::sync::mpsc::channel::<Result<(RateSource, f64, String), ()>>();
    if state.rate_source.url().is_some() {
        fetch_rate_async(tx.clone(), state.rate_source);
    }

    loop {
        let (bg_surface, display_container, digit_bg, action_bg, operator_bg, equals_bg, text_on_primary) =
            match state.theme {
                Theme::Lavanda => (
                    Color::from_rgba(18, 17, 24, 255),
                    Color::from_rgba(29, 27, 38, 255),
                    Color::from_rgba(39, 36, 52, 255),
                    Color::from_rgba(74, 62, 108, 255),
                    Color::from_rgba(116, 86, 178, 255),
                    Color::from_rgba(208, 188, 255, 255),
                    Color::from_rgba(33, 21, 61, 255),
                ),
                Theme::Oceano => (
                    Color::from_rgba(12, 18, 26, 255),
                    Color::from_rgba(20, 30, 42, 255),
                    Color::from_rgba(28, 41, 56, 255),
                    Color::from_rgba(40, 68, 96, 255),
                    Color::from_rgba(32, 118, 188, 255),
                    Color::from_rgba(130, 212, 255, 255),
                    Color::from_rgba(10, 32, 48, 255),
                ),
                Theme::Esmeralda => (
                    Color::from_rgba(14, 22, 19, 255),
                    Color::from_rgba(22, 34, 29, 255),
                    Color::from_rgba(31, 46, 40, 255),
                    Color::from_rgba(46, 78, 64, 255),
                    Color::from_rgba(52, 140, 102, 255),
                    Color::from_rgba(166, 240, 200, 255),
                    Color::from_rgba(12, 42, 28, 255),
                ),
            };

        clear_background(bg_surface);

        let w = screen_width();
        let h = screen_height();
        let pad = (w * 0.045).clamp(12.0, 28.0);
        let gap = (w * 0.03).clamp(8.0, 18.0);
        let content_w = w - pad * 2.0;
        let dt = get_frame_time();
        let font = custom_font.as_ref();

        // Actualizar y guardar la tasa y fecha cuando lleguen del hilo de red
        if let Ok(result) = rx.try_recv() {
            match result {
                Ok((src, rate, date)) => {
                    save_rate(src, rate, &date);
                    if src == state.rate_source {
                        state.exchange_rate = rate;
                        state.rate_date = date;
                        state.copied_msg = Some("Tasa actualizada");
                        state.copied_timer = 1.4;
                    }
                }
                Err(()) => {
                    state.copied_msg = Some("Sin conexión");
                    state.copied_timer = 1.6;
                }
            }
        }

        // Temporizador del aviso temporal
        if state.copied_timer > 0.0 {
            state.copied_timer = (state.copied_timer - dt).max(0.0);
            if state.copied_timer <= 0.0 {
                state.copied_msg = None;
            }
        }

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

        let overlay_open =
            state.menu_open || state.history_open || state.rate_open || state.custom_rate_open;

        // 1. Recuadro superior con switch Bs / $ centrado y equivalentes a los lados
        let top_safe = (h * 0.04).max(16.0);
        let bar_h = (h * 0.145).clamp(96.0, 180.0);
        let bar_r = (bar_h * 0.30).clamp(24.0, 36.0);

        draw_rounded_rect(pad, top_safe, content_w, bar_h, bar_r, display_container);

        let sw_w = (content_w * 0.32).clamp(108.0, 160.0);
        let sw_h = (bar_h * 0.42).clamp(44.0, 62.0);
        let sw_x = pad + (content_w - sw_w) * 0.5;
        let sw_y = top_safe + (bar_h - sw_h) * 0.5;
        let sw_pad = 3.0;

        let (bs_val, usd_val) = state.currency_pair();
        let bs_txt = format_es(&format!("{:.2}", bs_val));
        let usd_txt = format_es(&format!("{:.2}", usd_val));

        if !overlay_open {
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
        }

        // Etiqueta superior: ej. "BCV 04/01/27", "EUR 04/01/27", "PAR 04/01/27", "PERS 45,50"
        let header_label = state.rate_header_text();
        let base_date_font = (bar_h * 0.145).clamp(12.0, 20.0);
        let base_date_dim = measure_text(&header_label, font, base_date_font as u16, 1.0);
        let max_date_w = sw_w + 24.0;
        let date_font = if base_date_dim.width > max_date_w {
            (base_date_font * (max_date_w / base_date_dim.width)).clamp(10.0, base_date_font)
        } else {
            base_date_font
        };
        let date_dim = measure_text(&header_label, font, date_font as u16, 1.0);
        draw_styled_text(
            &header_label,
            sw_x + (sw_w - date_dim.width) * 0.5,
            sw_y - (bar_h * 0.08).clamp(8.0, 14.0),
            date_font,
            text_muted,
            font,
        );

        let target_anim = if state.is_usd { 1.0 } else { 0.0 };
        state.switch_anim += (target_anim - state.switch_anim) * (dt * 14.0).min(1.0);

        draw_rounded_rect(sw_x, sw_y, sw_w, sw_h, sw_h * 0.5, digit_bg);

        let pill_w = sw_w * 0.5 - sw_pad;
        let pill_h = sw_h - sw_pad * 2.0;
        let pill_x = sw_x + sw_pad + state.switch_anim * (sw_w * 0.5 - sw_pad);
        draw_rounded_rect(pill_x, sw_y + sw_pad, pill_w, pill_h, pill_h * 0.5, equals_bg);

        let sw_font = (sw_h * 0.50).clamp(18.0, 28.0);
        let bs_lbl_dim = measure_text("Bs", font, sw_font as u16, 1.0);
        let usd_lbl_dim = measure_text("$", font, sw_font as u16, 1.0);

        draw_styled_text(
            "Bs",
            sw_x + sw_w * 0.25 - bs_lbl_dim.width * 0.5,
            sw_y + (sw_h + bs_lbl_dim.height) * 0.5 - 1.5,
            sw_font,
            if state.is_usd { text_muted } else { text_on_primary },
            font,
        );
        draw_styled_text(
            "$",
            sw_x + sw_w * 0.75 - usd_lbl_dim.width * 0.5,
            sw_y + (sw_h + usd_lbl_dim.height) * 0.5 - 1.5,
            sw_font,
            if state.is_usd { text_on_primary } else { text_muted },
            font,
        );

        let side_pad = (content_w * 0.045).clamp(12.0, 22.0);
        let max_side_w = (sw_x - pad - side_pad * 1.6).max(40.0);

        let base_side_font = (bar_h * 0.24).clamp(18.0, 30.0);
        let bs_base_dim = measure_text(&bs_txt, font, base_side_font as u16, 1.0);
        let usd_base_dim = measure_text(&usd_txt, font, base_side_font as u16, 1.0);
        let widest = bs_base_dim.width.max(usd_base_dim.width);
        let side_scale = if widest > max_side_w {
            (max_side_w / widest).clamp(0.55, 1.0)
        } else {
            1.0
        };
        let side_font = base_side_font * side_scale;
        let bs_num_dim = measure_text(&bs_txt, font, side_font as u16, 1.0);
        let usd_num_dim = measure_text(&usd_txt, font, side_font as u16, 1.0);

        draw_styled_text(
            &bs_txt,
            pad + side_pad,
            top_safe + (bar_h + bs_num_dim.height) * 0.5 - 1.5,
            side_font,
            if state.is_usd { text_muted } else { text_on_dark },
            font,
        );
        draw_styled_text(
            &usd_txt,
            pad + content_w - side_pad - usd_num_dim.width,
            top_safe + (bar_h + usd_num_dim.height) * 0.5 - 1.5,
            side_font,
            if state.is_usd { text_on_dark } else { text_muted },
            font,
        );

        // 2. Panel de resultados (pantalla principal)
        let display_y = top_safe + bar_h + gap * 1.1;
        let display_h = (h * 0.15).max(124.0);
        draw_rounded_rect(pad, display_y, content_w, display_h, 36.0, display_container);

        let display_fmt = format_es(&state.display);

        // Botón de 3 puntos (⋮) en la esquina superior izquierda (doble de tamaño)
        let menu_r = 36.0;
        let menu_cx = pad + 48.0;
        let menu_cy = display_y + 48.0;
        draw_circle(menu_cx, menu_cy, menu_r, Color::new(1.0, 1.0, 1.0, 0.08));
        for dy in [-12.0_f32, 0.0, 12.0] {
            draw_circle(menu_cx, menu_cy + dy, 4.6, text_muted);
        }

        let mut menu_toggled = false;
        if let Some(p) = click_pos {
            let dx = p.x - menu_cx;
            let dy = p.y - menu_cy;
            if dx * dx + dy * dy <= (menu_r + 8.0).powi(2) {
                state.menu_open = !state.menu_open;
                state.history_open = false;
                state.rate_open = false;
                state.custom_rate_open = false;
                menu_toggled = true;
            }
        }

        // Toque corto en el panel principal = copiar / mantener 0.40 s = pegar
        if overlay_open || menu_toggled {
            display_press_active = false;
            display_press_time = 0.0;
            display_long_fired = false;
        } else {
            if let Some(p) = click_pos {
                if p.x >= pad && p.x <= pad + content_w && p.y >= display_y && p.y <= display_y + display_h {
                    display_press_active = true;
                    display_press_time = 0.0;
                    display_long_fired = false;
                }
            }

            if display_press_active {
                let pointer_down = is_mouse_button_down(MouseButton::Left)
                    || touches().iter().any(|t| {
                        matches!(
                            t.phase,
                            TouchPhase::Started | TouchPhase::Stationary | TouchPhase::Moved
                        )
                    });

                if pointer_down {
                    display_press_time += dt;
                    if !display_long_fired && display_press_time >= 0.40 {
                        state.paste_from_clipboard();
                        display_long_fired = true;
                    }
                } else {
                    if !display_long_fired {
                        state.copy_result(&display_fmt, "Copiado");
                    }
                    display_press_active = false;
                    display_press_time = 0.0;
                    display_long_fired = false;
                }
            }
        }

        // Aviso temporal junto al botón de menú
        if let Some(msg) = state.copied_msg {
            let alpha = (state.copied_timer / 0.4).clamp(0.0, 1.0);
            let toast_color = Color::new(equals_bg.r, equals_bg.g, equals_bg.b, alpha);
            let toast_size = (w * 0.045).clamp(15.0, 22.0);
            draw_styled_text(
                msg,
                menu_cx + menu_r + 14.0,
                menu_cy + toast_size * 0.35,
                toast_size,
                toast_color,
                font,
            );
        }

        // Expresión previa (hint)
        if !state.expression_hint.is_empty() {
            let hint_size = (w * 0.065).clamp(20.0, 36.0);
            let m = measure_text(&state.expression_hint, font, hint_size as u16, 1.0);
            draw_styled_text(
                &state.expression_hint,
                pad + content_w - m.width - 24.0,
                display_y + display_h * 0.36,
                hint_size,
                text_muted,
                font,
            );
        }

        // Número principal formateado
        let base_font = (w * 0.16).clamp(42.0, 92.0);
        let scale = if display_fmt.len() > 8 {
            (8.0 / display_fmt.len() as f32).clamp(0.50, 1.0)
        } else {
            1.0
        };
        let num_size = base_font * scale;
        let m_num = measure_text(&display_fmt, font, num_size as u16, 1.0);
        draw_styled_text(
            &display_fmt,
            pad + content_w - m_num.width - 24.0,
            display_y + display_h * 0.78,
            num_size,
            text_on_dark,
            font,
        );

        // 3. Cuadrícula de botones planos (Material 3 Expressive)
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

            if !menu_toggled && !overlay_open {
                if let Some(p) = click_pos {
                    if p.x >= bx && p.x <= bx + bw && p.y >= by && p.y <= by + bh {
                        state.on_button(b.label);
                        state.press_anim[i] = 1.0;
                    }
                }
            }

            state.press_anim[i] = (state.press_anim[i] - dt * 6.0).max(0.0);
            let anim = state.press_anim[i];
            let ease = 1.0 - (1.0 - anim).powi(3);
            let inset = ease * 4.5;

            let (mut color, text_color) = match b.kind {
                BtnKind::Digit => (digit_bg, text_on_dark),
                BtnKind::Action => (action_bg, text_on_dark),
                BtnKind::Operator => (operator_bg, text_on_dark),
                BtnKind::Equals => (equals_bg, text_on_primary),
            };

            if ease > 0.01 {
                let boost = match b.kind {
                    BtnKind::Equals => 0.14,
                    _ => 0.11,
                } * ease;
                color = Color::new(
                    (color.r + boost).min(1.0),
                    (color.g + boost).min(1.0),
                    (color.b + boost).min(1.0),
                    1.0,
                );
            }

            let rx = bx + inset;
            let ry = by + inset;
            let rw = bw - inset * 2.0;
            let rh = bh - inset * 2.0;
            let min_side = rw.min(rh);
            let radius = (min_side * 0.44) + ease * (min_side * 0.06);

            draw_rounded_rect(rx, ry, rw, rh, radius, color);

            // Contenido centrado (ícono vectorial o texto con tu fuente .ttf)
            let press_scale = 1.0 - ease * 0.07;
            let cx = bx + bw * 0.5;
            let cy = by + bh * 0.5;
            let icon_size = (bw.min(bh) * 0.42).clamp(24.0, 48.0) * press_scale;

            if !draw_button_icon(b.label, cx, cy, icon_size, text_color, color) {
                let label_size = (bw.min(bh) * 0.38).clamp(24.0, 46.0) * press_scale;
                let tm = measure_text(b.label, font, label_size as u16, 1.0);
                draw_styled_text(
                    b.label,
                    cx - tm.width * 0.5,
                    cy + tm.height * 0.34,
                    label_size,
                    text_color,
                    font,
                );
            }
        }

        // 4. Menú desplegable flotante (texto +75 %)
        if state.menu_open {
            let menu_x = pad + 12.0;
            let menu_y = menu_cy + menu_r + 10.0;
            let item_font = 35.0;
            let item_h = 88.0;
            let items = [
                "Actualizar tasa",
                "Cambiar tasa",
                "Historial",
                state.theme.name(),
            ];
            let max_label_w = items
                .iter()
                .map(|lbl| measure_text(lbl, font, item_font as u16, 1.0).width)
                .fold(0.0_f32, f32::max);
            let menu_w = (max_label_w + 48.0).min(content_w - 24.0).max(260.0);
            let menu_h = item_h * items.len() as f32 + 16.0;

            draw_rounded_rect(menu_x, menu_y, menu_w, menu_h, 24.0, Color::new(1.0, 1.0, 1.0, 0.14));
            draw_rounded_rect(
                menu_x + 1.0,
                menu_y + 1.0,
                menu_w - 2.0,
                menu_h - 2.0,
                23.0,
                display_container,
            );

            for (idx, label) in items.iter().enumerate() {
                let iy = menu_y + 8.0 + idx as f32 * item_h;
                draw_styled_text(label, menu_x + 24.0, iy + item_h * 0.64, item_font, text_on_dark, font);

                if let Some(p) = click_pos {
                    if !menu_toggled
                        && p.x >= menu_x && p.x <= menu_x + menu_w
                        && p.y >= iy && p.y <= iy + item_h
                    {
                        state.menu_open = false;
                        click_pos = None;
                        match idx {
                            0 => {
                                if state.rate_source.url().is_some() {
                                    state.copied_msg = Some("Actualizando...");
                                    state.copied_timer = 1.5;
                                    fetch_rate_async(tx.clone(), state.rate_source);
                                } else {
                                    state.copied_msg = Some("Tasa personalizada");
                                    state.copied_timer = 1.4;
                                }
                            }
                            1 => state.rate_open = true,
                            2 => state.history_open = true,
                            3 => {
                                state.theme = state.theme.next();
                                save_theme(state.theme);
                            }
                            _ => {}
                        }
                        break;
                    }
                }
            }

            if let Some(p) = click_pos {
                if !menu_toggled
                    && (p.x < menu_x || p.x > menu_x + menu_w || p.y < menu_y || p.y > menu_y + menu_h)
                {
                    state.menu_open = false;
                }
            }
        }

        // 5. Panel de Historial (texto +75 %)
        if state.history_open {
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.55));
            let hw = content_w * 0.94;
            let hh = (h * 0.68).clamp(380.0, 720.0);
            let hx = (w - hw) * 0.5;
            let hy = (h - hh) * 0.5;

            let title_size = 46.0;
            let btn_size = 32.0;
            let header_h = 74.0;
            let footer_h = 68.0;
            let row_step = 90.0;
            let footer_y = hy + hh - 24.0;

            draw_rounded_rect(hx, hy, hw, hh, 30.0, display_container);
            draw_styled_text("Historial", hx + 24.0, hy + 54.0, title_size, text_on_dark, font);

            let close_dim = measure_text("Cerrar", font, btn_size as u16, 1.0);
            let close_x = hx + hw - close_dim.width - 24.0;
            draw_styled_text("Cerrar", close_x, footer_y, btn_size, equals_bg, font);

            let clear_dim = measure_text("Limpiar", font, btn_size as u16, 1.0);
            let clear_x = hx + 24.0;
            if !state.history.is_empty() {
                draw_styled_text("Limpiar", clear_x, footer_y, btn_size, text_muted, font);
            }

            if let Some(p) = click_pos {
                let on_clear = !state.history.is_empty()
                    && p.x >= clear_x - 10.0 && p.x <= clear_x + clear_dim.width + 10.0
                    && p.y >= hy + hh - footer_h && p.y <= hy + hh;
                if on_clear {
                    state.history.clear();
                    save_history(&state.history);
                    click_pos = None;
                }
            }

            if state.history.is_empty() {
                draw_styled_text("Sin operaciones aún", hx + 24.0, hy + header_h + 48.0, 35.0, text_muted, font);
            } else {
                let max_rows = (((hh - header_h - footer_h) / row_step).floor() as usize).max(1);
                for (i, (expr, res)) in state.history.iter().take(max_rows).enumerate() {
                    let iy = hy + header_h + i as f32 * row_step;
                    let res_fmt = format_es(res);
                    draw_styled_text(expr, hx + 24.0, iy + 30.0, 28.0, text_muted, font);
                    draw_styled_text(&res_fmt, hx + 24.0, iy + 70.0, 39.0, text_on_dark, font);

                    if let Some(p) = click_pos {
                        if p.x >= hx && p.x <= hx + hw && p.y >= iy && p.y <= iy + row_step - 4.0 {
                            state.display = res.clone();
                            state.reset_on_next_digit = true;
                            state.percent_applied = false;
                            if state.pending_op.is_none() {
                                state.expression_hint.clear();
                            }
                            state.history_open = false;
                            click_pos = None;
                            break;
                        }
                    }
                }
            }

            if let Some(p) = click_pos {
                let on_close = p.x >= close_x - 10.0 && p.x <= hx + hw
                    && p.y >= hy + hh - footer_h && p.y <= hy + hh;
                let outside = p.x < hx || p.x > hx + hw || p.y < hy || p.y > hy + hh;
                if on_close || outside {
                    state.history_open = false;
                }
            }
        }

        // 6. Panel de Cambiar tasa (texto +75 %)
        if state.rate_open {
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.55));
            let rw = content_w * 0.94;
            let row_h = 96.0;
            let header_h = 78.0;
            let footer_h = 68.0;
            let rh = (header_h + footer_h + RateSource::ALL.len() as f32 * row_h).clamp(240.0, 620.0);
            let rx = (w - rw) * 0.5;
            let ry = (h - rh) * 0.5;

            let title_size = 46.0;
            let btn_size = 32.0;
            let name_size = 37.0;
            let badge_size = 28.0;
            let footer_y = ry + rh - 24.0;

            draw_rounded_rect(rx, ry, rw, rh, 30.0, display_container);
            draw_styled_text("Cambiar tasa", rx + 24.0, ry + 54.0, title_size, text_on_dark, font);

            let close_dim = measure_text("Cerrar", font, btn_size as u16, 1.0);
            let close_x = rx + rw - close_dim.width - 24.0;
            draw_styled_text("Cerrar", close_x, footer_y, btn_size, equals_bg, font);

            let badge_dim = measure_text("Activa", font, badge_size as u16, 1.0);

            for (i, &src) in RateSource::ALL.iter().enumerate() {
                let iy = ry + header_h + i as f32 * row_h;
                let selected = src == state.rate_source;

                if selected {
                    draw_rounded_rect(rx + 16.0, iy, rw - 32.0, row_h - 10.0, 20.0, digit_bg);
                }

                draw_styled_text(
                    src.name(),
                    rx + 28.0,
                    iy + (row_h - 10.0) * 0.64,
                    name_size,
                    if selected { equals_bg } else { text_on_dark },
                    font,
                );

                if selected {
                    draw_styled_text(
                        "Activa",
                        rx + rw - badge_dim.width - 28.0,
                        iy + (row_h - 10.0) * 0.62,
                        badge_size,
                        text_muted,
                        font,
                    );
                }

                if let Some(p) = click_pos {
                    if p.x >= rx + 16.0 && p.x <= rx + rw - 16.0
                        && p.y >= iy && p.y <= iy + row_h - 10.0
                    {
                        if src == RateSource::Custom {
                            state.rate_open = false;
                            state.custom_rate_open = true;
                        } else {
                            state.rate_source = src;
                            save_rate_source(src);
                            let (cached_rate, cached_date) = load_saved_rate(src);
                            state.exchange_rate = cached_rate;
                            state.rate_date = cached_date;
                            state.rate_open = false;
                            state.copied_msg = Some("Actualizando...");
                            state.copied_timer = 1.5;
                            fetch_rate_async(tx.clone(), src);
                        }
                        click_pos = None;
                        break;
                    }
                }
            }

            if let Some(p) = click_pos {
                let on_close = p.x >= close_x - 10.0 && p.x <= rx + rw
                    && p.y >= ry + rh - footer_h && p.y <= ry + rh;
                let outside = p.x < rx || p.x > rx + rw || p.y < ry || p.y > ry + rh;
                if on_close || outside {
                    state.rate_open = false;
                }
            }
        }

        // 7. Panel de Tasa personalizada (texto +75 %)
        if state.custom_rate_open {
            draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.55));
            let cw = content_w * 0.94;
            let row_h = 96.0;
            let header_h = 78.0;
            let footer_h = 68.0;
            let ch = header_h + footer_h + row_h * 2.0;
            let cx = (w - cw) * 0.5;
            let cy = (h - ch) * 0.5;

            let title_size = 44.0;
            let btn_size = 32.0;
            let item_size = 34.0;
            let footer_y = cy + ch - 24.0;

            draw_rounded_rect(cx, cy, cw, ch, 30.0, display_container);
            draw_styled_text("Tasa personalizada", cx + 24.0, cy + 54.0, title_size, text_on_dark, font);

            let close_dim = measure_text("Cerrar", font, btn_size as u16, 1.0);
            let close_x = cx + cw - close_dim.width - 24.0;
            draw_styled_text("Cerrar", close_x, footer_y, btn_size, equals_bg, font);

            let screen_val = state.current_val();
            let row1_y = cy + header_h;
            let row1_label = if screen_val > 0.0 {
                format!("Usar pantalla ({})", format_es(&CalcState::format_num(screen_val)))
            } else {
                "Usar pantalla (escribe un número)".to_string()
            };
            draw_rounded_rect(cx + 16.0, row1_y, cw - 32.0, row_h - 10.0, 20.0, digit_bg);
            draw_styled_text(
                &row1_label,
                cx + 28.0,
                row1_y + (row_h - 10.0) * 0.64,
                item_size,
                if screen_val > 0.0 { text_on_dark } else { text_muted },
                font,
            );

            let row2_y = row1_y + row_h;
            draw_rounded_rect(cx + 16.0, row2_y, cw - 32.0, row_h - 10.0, 20.0, digit_bg);
            draw_styled_text(
                "Pegar del portapapeles",
                cx + 28.0,
                row2_y + (row_h - 10.0) * 0.64,
                item_size,
                text_on_dark,
                font,
            );

            if let Some(p) = click_pos {
                let on_row1 = p.x >= cx + 16.0 && p.x <= cx + cw - 16.0
                    && p.y >= row1_y && p.y <= row1_y + row_h - 10.0;
                let on_row2 = p.x >= cx + 16.0 && p.x <= cx + cw - 16.0
                    && p.y >= row2_y && p.y <= row2_y + row_h - 10.0;
                let on_close = p.x >= close_x - 10.0 && p.x <= cx + cw
                    && p.y >= cy + ch - footer_h && p.y <= cy + ch;
                let outside = p.x < cx || p.x > cx + cw || p.y < cy || p.y > cy + ch;

                if on_row1 {
                    state.apply_custom_rate(screen_val);
                } else if on_row2 {
                    let parsed = macroquad::miniquad::window::clipboard_get()
                        .and_then(|raw| parse_clipboard_num(&raw));
                    if let Some(val) = parsed {
                        state.apply_custom_rate(val);
                    } else {
                        state.copied_msg = Some("Sin número válido");
                        state.copied_timer = 1.4;
                    }
                } else if on_close || outside {
                    state.custom_rate_open = false;
                }
            }
        }

        next_frame().await;
    }
}
