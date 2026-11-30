use crate::*;

pub fn add_cash(g: &Game, amount: i64) -> String {
    let before = bank_money(g).map(|(m, _)| m);
    match add_money(g, amount) {
        Ok(new) => format!("BANK ${} → ${}", thousands(before.unwrap_or(0) as i64), thousands(new as i64)),
        Err(e) => format!("Cash: {}", e.to_lowercase()),
    }
}

pub fn thousands(v: i64) -> String {
    let s = v.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if v < 0 {
        format!("-{out}")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::thousands;

    #[test]
    fn thousands_are_grouped() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(999_540_539), "999,540,539");
        assert_eq!(thousands(-1_234_567), "-1,234,567");
    }
}
