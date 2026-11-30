use crate::*;

pub(crate) struct Place {
    pub(crate) name: String,
    pub(crate) group: String,
    pub(crate) at: [f32; 3],
}

pub(crate) fn group_name(code: &str) -> &str {
    match code {
        "STP" => "Strip clubs",
        "CLB" => "Clubs",
        "BNK" => "Banks",
        "GUN" => "Gun shops",
        "HOT" => "Hotels",
        "MOT" => "Motels",
        "JWL" => "Jewellers",
        "PNS" => "Pawn shops",
        "GAS" => "Gas stations",
        "FFD" => "Fast food",
        "SHP" | "SHO" | "STR" => "Shops and stores",
        "APT" | "APH" => "Apartments",
        "HSE" => "Houses",
        "MAN" => "Mansions",
        "GRG" => "Garages",
        "WHS" => "Warehouses",
        "OFF" => "Offices",
        "PRN" => "Prisons",
        "BCT" => "Bridge controls",
        "MOD" => "Mod shops",
        "TRL" => "Trailers",
        "DRG" => "Drug places",
        "BAR" => "Bars",
        "TOI" => "Toilets",
        "POT" => "Police",
        _ => "Other",
    }
}

pub(crate) fn places() -> Vec<Place> {
    parse_places(&std::fs::read_to_string(data_dir().join("interiors.txt")).unwrap_or_default())
}

pub(crate) fn parse_places(text: &str) -> Vec<Place> {
    let mut out: Vec<Place> = Vec::new();
    for line in text.lines() {
        let c: Vec<&str> = line.split_whitespace().collect();
        if c.len() < 4 {
            continue;
        }
        let n = c.len();
        let (Ok(x), Ok(y), Ok(z)) = (c[n - 3].parse::<f32>(), c[n - 2].parse::<f32>(), c[n - 1].parse::<f32>()) else {
            continue;
        };
        let key = c[0];
        let label = if n > 4 { c[1..n - 3].join(" ") } else { String::new() };
        let label = label.trim_start_matches("LOCATION_").trim_end_matches("_NAME").replace('_', " ");
        let code = key
            .split('_')
            .find(|p| p.len() == 3 && *p != "INT" && p.chars().all(|ch| ch.is_ascii_uppercase()))
            .unwrap_or("");
        let name = if label.is_empty() || label == "INVALID" {
            let rest: Vec<&str> = key.split('_').filter(|p| *p != "INT" && *p != code).collect();
            let kind = group_name(code).trim_end_matches('s').to_string();
            let kind = if kind == "Other" || code.is_empty() { "Interior".to_string() } else { kind };
            title_case(&format!("{kind} {}", rest.join(" ")).to_lowercase())
        } else {
            title_case(&label)
        };
        if out.iter().any(|p| p.name == name && (p.at[0] - x).abs() < 1.0 && (p.at[1] - y).abs() < 1.0) {
            continue;
        }
        out.push(Place { name, group: group_name(code).to_string(), at: [x, y, z] });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    let mut i = 0;
    while i < out.len() {
        let j = (i..out.len()).take_while(|&k| out[k].name == out[i].name).count();
        if j > 1 {
            for (n, p) in out[i..i + j].iter_mut().enumerate() {
                p.name = format!("{} #{}", p.name, n + 1);
            }
        }
        i += j;
    }
    out
}

pub(crate) fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn marks() -> Vec<(String, [f32; 3])> {
    parse_marks(&std::fs::read_to_string(data_dir().join("marks.txt")).unwrap_or_default())
}

pub(crate) fn parse_marks(text: &str) -> Vec<(String, [f32; 3])> {
    let mut out: Vec<(String, [f32; 3])> = Vec::new();
    for line in text.lines() {
        let c: Vec<&str> = line.split_whitespace().collect();
        if c.len() == 4 {
            if let (Ok(x), Ok(y), Ok(z)) = (c[1].parse(), c[2].parse(), c[3].parse()) {
                out.retain(|(n, _)| n != c[0]);
                out.push((c[0].to_string(), [x, y, z]));
            }
        }
    }
    out
}

pub(crate) fn delete_mark(name: &str) -> String {
    let path = data_dir().join("marks.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let kept: Vec<&str> = text.lines().filter(|l| l.split_whitespace().next() != Some(name)).collect();
    let mut out = kept.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    match std::fs::write(&path, out) {
        Ok(()) => format!("DELETED {}", name.to_uppercase()),
        Err(_) => "CANNOT WRITE MARKS.TXT".into(),
    }
}

pub(crate) fn save_mark(g: &Game) -> String {
    let Some(b) = body(g) else {
        return "NO PLAYER YET".into();
    };
    let Some(p) = position(g, &b) else {
        return "Cannot read the player".into();
    };
    let taken = marks();
    let name = (1..).map(|n| format!("point{n}")).find(|n| !taken.iter().any(|(t, _)| t == n)).unwrap_or_default();
    let path = data_dir().join("marks.txt");
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    text.push_str(&format!("{name} {} {} {}\n", p[0], p[1], p[2]));
    match std::fs::write(&path, text) {
        Ok(()) => format!("Saved {name}"),
        Err(_) => "Cannot write marks.txt".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_take_the_label_and_group_by_kind() {
        let text = "KY27B_BAR_1_GFA_BESPOKE    LOCATION_RUSTY_ANCHOR_NAME    -2246.22   -5274.10     4.10\n\
                    TOO SHORT\n\
                    AB_GUN_1_GF    LOCATION_INVALID_NAME    10.0  20.0  1.5\n";
        let p = parse_places(text);
        assert_eq!(p.len(), 2);
        let bar = p.iter().find(|p| p.group == "Bars").unwrap();
        assert_eq!(bar.name, "Rusty Anchor");
        assert_eq!(bar.at, [-2246.22, -5274.10, 4.10]);
        let gun = p.iter().find(|p| p.group == "Gun shops").unwrap();
        assert_eq!(gun.name, "Gun Shop Ab 1 Gf");
    }

    #[test]
    fn places_with_one_name_get_numbers_and_repeats_go() {
        let text = "A_HOT_1    LOCATION_SEA_VIEW_NAME    1 1 1\n\
                    B_HOT_1    LOCATION_SEA_VIEW_NAME    500 500 1\n\
                    C_HOT_1    LOCATION_SEA_VIEW_NAME    1.2 1.3 1\n";
        let names: Vec<String> = parse_places(text).into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["Sea View #1", "Sea View #2"]);
    }

    #[test]
    fn marks_keep_the_last_point_of_a_name() {
        let m = parse_marks("home 1 2 3\nbad line\nhome 4 5 6\nshop 7 8 9\n");
        assert_eq!(m, vec![("home".to_string(), [4.0, 5.0, 6.0]), ("shop".to_string(), [7.0, 8.0, 9.0])]);
    }

    #[test]
    fn title_case_lowers_the_rest() {
        assert_eq!(title_case("RUSTY ANCHOR"), "Rusty Anchor");
        assert_eq!(group_name("GUN"), "Gun shops");
        assert_eq!(group_name("???"), "Other");
    }
}
