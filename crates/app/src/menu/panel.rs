use super::*;

impl Menu {
    pub(crate) fn panel(&self) -> Option<ui::Panel> {
        let rows = self.rows();
        let act = rows.get(self.cursor).map(|(_, a)| a.clone());
        let preview = |name: String| Some(data_dir().join("previews").join(name).to_string_lossy().into_owned());
        if let Some(Sub::Ped(_) | Sub::Peds | Sub::Animals) = self.stack.last() {
            let i = match (self.stack.last(), &act) {
                (Some(Sub::Ped(i)), _) => Some(*i),
                (_, Some(Act::Open(Sub::Ped(i)) | Act::BecomePed(i))) => Some(*i),
                _ => None,
            };
            if let Some(p) = i.and_then(|i| self.peds.get(i)) {
                let undressed = find_game().is_some_and(|g| game::is_undressed(&g, p.entity));
                return Some(ui::Panel {
                    title: format!("{} {:08X}", p.kind, p.model as u32),
                    lines: vec![
                        ("KIND".into(), p.kind.into()),
                        ("MODEL".into(), format!("{:016X}", p.model)),
                        ("DISTANCE".into(), format!("{:.1} M", p.distance)),
                        ("CLOTHES".into(), if undressed { "OFF".into() } else { "ON".into() }),
                        ("X / Y / Z".into(), format!("{:.0} {:.0} {:.0}", p.position[0], p.position[1], p.position[2])),
                        ("HANDLE".into(), format!("{:X}", p.handle.1)),
                    ],
                    image: None,
                    ..Default::default()
                });
            }
        }
        if let Some(Act::BecomeModel(i)) = act {
            if let Some(m) = self.makeable.get(i) {
                let same = self.makeable.iter().filter(|x| x.kind == m.kind).count();
                return Some(ui::Panel {
                    title: format!("{} {:08X}", m.kind, m.model as u32),
                    lines: vec![
                        ("KIND".into(), m.kind.into()),
                        ("MODEL".into(), format!("{:016X}", m.model)),
                        ("OF THIS KIND".into(), same.to_string()),
                        ("MADE".into(), "NEXT TO THE NEAREST CAR".into()),
                        ("THEN".into(), "YOU PLAY AS IT, HERE".into()),
                    ],
                    image: None,
                    ..Default::default()
                });
            }
        }
        if let Some(Act::Paint(true, i)) = act {
            let c = &paint::PRIMARY[i];
            return Some(ui::Panel {
                title: c.name.to_string(),
                lines: vec![
                    ("COLOUR".into(), format!("{} OF {}", i + 1, paint::PRIMARY.len())),
                    ("RGB".into(), format!("{:06X}", c.rgb)),
                    ("APPLIES TO".into(), "THE VEHICLE YOU ARE IN".into()),
                ],
                swatches: paint::PRIMARY.iter().map(|c| c.rgb).collect(),
                mark: Some(i),
                ..Default::default()
            });
        }
        if let Some(Act::Paint(false, i)) = act {
            return Some(ui::Panel {
                title: format!("SECONDARY COLOUR {}", i + 1),
                lines: vec![
                    ("PAINTS".into(), "STRIPES, TRIM AND THE SECOND TONE".into()),
                    ("ITEM".into(), format!("{:08X}", paint::SECONDARY[i])),
                    ("APPLIES TO".into(), "THE VEHICLE YOU ARE IN".into()),
                ],
                ..Default::default()
            });
        }
        match act {
            Some(Act::Spawn(i)) => {
                let m = &vehicles::MODELS[i];
                Some(ui::Panel {
                    title: m.name.to_string(),
                    lines: vec![
                        ("CLASS".into(), vehicles::KINDS[m.kind as usize].trim_end_matches('S').to_string()),
                        ("MODEL".into(), format!("{:08X}", m.hash)),
                    ],
                    image: preview(format!("{:016x}.jpg", m.id)),
                    ..Default::default()
                })
            }
            Some(Act::GiveWeapon(i)) => {
                let w = &weapons::WEAPONS[i];
                Some(ui::Panel {
                    title: w.name.to_string(),
                    lines: vec![
                        ("PARTS".into(), w.parts.len().to_string()),
                        ("ITEM".into(), format!("{:08X}", w.label)),
                    ],
                    image: preview(format!("weapon_{:08x}.jpg", w.label)),
                    ..Default::default()
                })
            }
            _ => Some(ui::Panel {
                title: "PLAYER INFO".into(),
                lines: self.info.clone(),
                image: None,
                active: active_options(),
                show_active: true,
                ..Default::default()
            }),
        }
    }
}
