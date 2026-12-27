use std::io::{self, BufRead};

fn eval(a: f64, op: &str, b: f64) -> Result<f64, &'static str> {
    match op {
        "+" => Ok(a + b),
        "-" => Ok(a - b),
        "*" => Ok(a * b),
        "/" => {
            if b == 0.0 {
                Err("division by zero")
            } else {
                Ok(a / b)
            }
        }
        _ => Err("unsupported operator"),
    }
}

fn main() {
    let stdin = io::stdin();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() != 3 {
            continue;
        }
        let Ok(a) = parts[0].parse::<f64>() else {
            eprintln!("invalid number: {}", parts[0]);
            continue;
        };
        let Ok(b) = parts[2].parse::<f64>() else {
            eprintln!("invalid number: {}", parts[2]);
            continue;
        };
        match eval(a, parts[1], b) {
            Ok(res) => println!("{res}"),
            Err(err) => eprintln!("{err}"),
        }
    }
}
